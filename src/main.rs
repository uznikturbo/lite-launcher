#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod apps;
mod calc;
mod config;
mod hotkey;
mod ui;

use std::ffi::OsStr;
use std::os::windows::ffi::OsStrExt;
use std::path::{Path, PathBuf};
use std::ptr::{null, null_mut};
use std::sync::Mutex;

use windows_sys::Win32::Foundation::{HWND, LPARAM, LRESULT, WPARAM};
use windows_sys::Win32::Graphics::Gdi::{
    CreateSolidBrush, InvalidateRect, SetTextColor, FW_BOLD, FW_NORMAL, HBRUSH, HDC, HFONT,
};
use windows_sys::Win32::System::DataExchange::{
    CloseClipboard, EmptyClipboard, OpenClipboard, SetClipboardData,
};
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::System::Memory::{GlobalAlloc, GlobalLock, GlobalUnlock, GMEM_MOVEABLE};
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{
    RegisterHotKey, SetFocus, UnregisterHotKey,
    VK_DOWN, VK_ESCAPE, VK_RETURN, VK_UP
};
use windows_sys::Win32::UI::Shell::ShellExecuteW;
use windows_sys::Win32::UI::WindowsAndMessaging::{
    CallWindowProcW, CreateWindowExW, DefWindowProcW, DispatchMessageW, 
    GetMessageW, GetSystemMetrics, GetWindowTextLengthW, GetWindowTextW, RegisterClassW,
    SendMessageW, SetForegroundWindow, SetWindowLongPtrW, 
    SetWindowTextW, ShowWindow, TranslateMessage, CW_USEDEFAULT, ES_AUTOHSCROLL, GWLP_WNDPROC,
    MSG, SM_CXSCREEN, SM_CYSCREEN, SW_HIDE, SW_SHOW, WM_ACTIVATE, WM_CHAR, WM_COMMAND, WM_CTLCOLOREDIT, WM_DESTROY, WM_HOTKEY, WM_KEYDOWN, WM_PAINT, WM_SETFONT, WNDCLASSW,
    WM_CREATE, WNDPROC, WS_BORDER, WS_CHILD, WS_EX_TOOLWINDOW, WS_EX_TOPMOST, WS_POPUP, WS_VISIBLE, WM_MOUSEWHEEL,
    WM_APP
};

use apps::{fuzzy_score, scan_start_menu, spawn_menu_watcher, AppEntry};
use ui::{make_font, paint_window, COL_BG, COL_INPUT_BG, COL_TEXT, WIN_H, WIN_W};

const HOTKEY_ID: i32 = 1;
const EDIT_ID: isize = 101;
const INPUT_H: i32 = 44;
const ROW_H: i32 = 36;
const MAX_VISIBLE: usize = 8;

const CF_UNICODETEXT: u32 = 13;
const EN_CHANGE: u32 = 0x0300;
const WA_INACTIVE: usize = 0;

const WM_APPS_UPDATED: u32 = WM_APP + 1;

#[derive(Clone)]
enum SearchItem {
    CalcResult(f64),
    SetHotKey(String, u32, u32),
    SetAlias(String, String),
    App(AppEntry),
}

struct State {
    hwnd_main: HWND,
    hwnd_edit: HWND,
    old_edit_proc: WNDPROC,
    font_input: HFONT,
    font_list: HFONT,
    font_bold: HFONT,
    brush_bg: HBRUSH,
    brush_input: HBRUSH,
    apps: Vec<AppEntry>,
    items: Vec<SearchItem>,
    aliases: Vec<AppEntry>,
    hotkey: (u32, u32),
    selected: usize,
    scroll_offset: usize,
}

unsafe impl Send for State {}

static STATE: Mutex<Option<State>> = Mutex::new(None);

fn load_alias_entries() -> Vec<AppEntry> {
    config::load_aliases()
        .into_iter()
        .map(|(name, target)| AppEntry {
            name_lower: name.to_lowercase(),
            name,
            path: PathBuf::from(target),
        })
        .collect()
}

fn to_wide(s: &str) -> Vec<u16> {
    OsStr::new(s).encode_wide().chain(std::iter::once(0)).collect()
}

fn ensure_visible(st: &mut State) {
    if st.selected < st.scroll_offset {
        st.scroll_offset = st.selected;
    } else if st.selected >= st.scroll_offset + MAX_VISIBLE {
        st.scroll_offset = st.selected + 1 - MAX_VISIBLE;
    }
}

fn scroll_by(st: &mut State, delta: i32) {
    if st.items.len() <= MAX_VISIBLE {
        st.scroll_offset = 0;
        return;
    }
    let max_offset = st.items.len() - MAX_VISIBLE;
    let next = (st.scroll_offset as i32 + delta).clamp(0, max_offset as i32);
    st.scroll_offset = next as usize;

    let visible_end = (st.scroll_offset + MAX_VISIBLE).saturating_sub(1);
    if st.selected < st.scroll_offset {
        st.selected = st.scroll_offset;
    } else if st.selected > visible_end {
        st.selected = visible_end;
    }
}

fn rebuild_items(st: &mut State, query: &str) {
    let q = query.trim();
    st.items.clear();

    if !q.is_empty() {
        if let Some(val) = calc::eval(q) {
            st.items.push(SearchItem::CalcResult(val));
        }
    }

    if let Some(rest) = q.strip_prefix(":bind ") {
        let spec = rest.trim();
        if let Some((mods, vk)) = hotkey::parse_hotkey(spec) {
            st.items.push(SearchItem::SetHotKey(spec.to_string(), mods, vk));
        }
        st.selected = 0;
        st.scroll_offset = 0;
        return;
    }

    if let Some(res) = q.strip_prefix(":alias ") {
        if let Some((name, target)) = res.split_once('=') {
            let name = name.trim();
            let target = target.trim();
            if !name.is_empty() && !target.is_empty() {
                st.items.push(SearchItem::SetAlias(name.to_string(), target.to_string()));
            }
            st.selected = 0;
            st.scroll_offset = 0;
            return;
        }
    }

    let q_lower = q.to_lowercase();
    let mut matches: Vec<(i32, &AppEntry)> = st
        .aliases
        .iter()
        .chain(st.apps.iter())
        .filter_map(|app| fuzzy_score(&q_lower, &app.name_lower).map(|score| (score, app)))
        .collect();
    
    matches.sort_by(|a, b| b.0.cmp(&a.0).then_with(|| a.1.name_lower.cmp(&b.1.name_lower)));

    for (_, app) in matches {
        st.items.push(SearchItem::App(app.clone()));
    }

    st.selected = 0;
    st.scroll_offset = 0;
}

unsafe fn get_edit_text(hwnd_edit: HWND) -> String {
    let len = GetWindowTextLengthW(hwnd_edit);
    if len <= 0 {
        return String::new();
    }

    let mut buf = vec![0u16; (len + 1) as usize];
    let copied = GetWindowTextW(hwnd_edit, buf.as_mut_ptr(), buf.len() as i32);
    String::from_utf16_lossy(&buf[..copied as usize])
}

unsafe fn copy_to_clipboard(hwnd: HWND, text: &str) {
    if OpenClipboard(hwnd) == 0 {
        return;
    }
    EmptyClipboard();

    let wide = to_wide(text);
    let bytes = wide.len() * 2;
    let hmem = GlobalAlloc(GMEM_MOVEABLE, bytes);
    if !hmem.is_null() {
        let ptr = GlobalLock(hmem) as *mut u16;
        if !ptr.is_null() {
            std::ptr::copy_nonoverlapping(wide.as_ptr(), ptr, wide.len());
            GlobalUnlock(hmem);
            SetClipboardData(CF_UNICODETEXT, hmem);
        }
    }
    CloseClipboard();
}

unsafe fn launch_path(path: &Path) {
    let verb = to_wide("open");
    let target = to_wide(&path.to_string_lossy());
    ShellExecuteW(null_mut(), verb.as_ptr(), target.as_ptr(), null(), null(), 1);
}

unsafe fn hide_window(hwnd: HWND, hwnd_edit: HWND) {
    ShowWindow(hwnd, SW_HIDE);
    let empty = to_wide("");
    SetWindowTextW(hwnd_edit, empty.as_ptr());
}

unsafe fn toggle_window() {
    let (hwnd, hwnd_edit) = {
        let mut guard = STATE.lock().unwrap();
        let Some(st) = guard.as_mut() else { return };
        (st.hwnd_main, st.hwnd_edit)
    };

    let visible = windows_sys::Win32::UI::WindowsAndMessaging::IsWindowVisible(hwnd) != 0;
    if visible {
        hide_window(hwnd, hwnd_edit);
    } else {
        ShowWindow(hwnd, SW_SHOW);
        SetForegroundWindow(hwnd);
        SetFocus(hwnd_edit);
        InvalidateRect(hwnd, null(), 0);
    }
}

unsafe fn activate_selected() {
    let (hwnd, hwnd_edit, selected_item) = {
        let guard = STATE.lock().unwrap();
        let Some(st) = guard.as_ref() else { return };
        (
            st.hwnd_main,
            st.hwnd_edit,
            st.items.get(st.selected).cloned(),
        )
    };

    if let Some(item) = selected_item {
        match item {
            SearchItem::CalcResult(val) => {
                copy_to_clipboard(hwnd, &calc::format_num(val));
            }
            SearchItem::App(app) => {
                launch_path(&app.path);
            }
            SearchItem::SetHotKey(spec, new_mods, new_vk) => {
                let old = {
                    let guard = STATE.lock().unwrap();
                    guard.as_ref().map(|s| s.hotkey)
                };
                UnregisterHotKey(hwnd, HOTKEY_ID);
                if RegisterHotKey(hwnd, HOTKEY_ID, new_mods, new_vk) != 0 {
                    config::save_hotkey(&spec);
                    if let Some(st) = STATE.lock().unwrap().as_mut() {
                        st.hotkey = (new_mods, new_vk);
                    }
                } else if let Some((old_mods, old_vk)) = old {
                    RegisterHotKey(hwnd, HOTKEY_ID, old_mods, old_vk);
                }
            }
            SearchItem::SetAlias(name, target) => {
                config::save_alias(&name, &target);
                if let Some(st) = STATE.lock().unwrap().as_mut() {
                    st.aliases = load_alias_entries();
                }
            }

        }
        hide_window(hwnd, hwnd_edit);
    }
}

unsafe extern "system" fn edit_subclass_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM
) -> LRESULT {
    match msg {
        WM_KEYDOWN => {
            let vk = wparam as u16;
            if vk == VK_ESCAPE {
                let (main_h, edit_h) = {
                    let guard = STATE.lock().unwrap();
                    let st = guard.as_ref().unwrap();
                    (st.hwnd_main, st.hwnd_edit)
                };
                hide_window(main_h, edit_h);
                return 0;
            } else if vk == VK_RETURN {
                activate_selected();
                return 0;
            } else if vk == VK_DOWN {
                let main_h = {
                    let mut guard = STATE.lock().unwrap();
                    if let Some(st) = guard.as_mut() {
                        if !st.items.is_empty() {
                            st.selected = (st.selected + 1) % st.items.len();
                            ensure_visible(st);
                        }
                        Some(st.hwnd_main)
                    } else {
                        None
                    }
                };
                if let Some(h) = main_h {
                    InvalidateRect(h, null(), 0);
                }
                return 0;
            } else if vk == VK_UP {
                let main_h = {
                    let mut guard = STATE.lock().unwrap();
                    if let Some(st) = guard.as_mut() {
                        if !st.items.is_empty() {
                            st.selected = (st.selected + st.items.len() - 1) % st.items.len();
                            ensure_visible(st);
                        }
                        Some(st.hwnd_main)
                    } else {
                        None
                    }
                };
                if let Some(h) = main_h {
                    InvalidateRect(h, null(), 0);
                }
                return 0;
            }
        }
        WM_CHAR => {
            if wparam == VK_RETURN as usize || wparam == VK_ESCAPE as usize {
                return 0;
            }
        }
        WM_MOUSEWHEEL => {
            let main_h = {
                let guard = STATE.lock().unwrap();
                guard.as_ref().map(|s| s.hwnd_main)
            };
            if let Some(h) = main_h {
                SendMessageW(h, WM_MOUSEWHEEL, wparam, lparam);
            }
            return 0;
        }

        _ => {}
    }

    let old_proc = {
        let guard = STATE.lock().unwrap();
        guard.as_ref().and_then(|s| s.old_edit_proc)
    };
    CallWindowProcW(old_proc, hwnd, msg, wparam, lparam)
}

unsafe extern "system" fn wnd_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    match msg {
        WM_CREATE => {
            let hinst = GetModuleHandleW(null());
            let edit_cls = to_wide("EDIT");
            let empty = to_wide("");

            let input_w = WIN_W - 80;
            let input_x = (WIN_W - input_w) / 2;
            let input_y = 12;
            let edit_h = 26;
            let edit_y = input_y + (INPUT_H - edit_h) / 2;

            let hwnd_edit = CreateWindowExW(
                0,
                edit_cls.as_ptr(),
                empty.as_ptr(),
                WS_CHILD | WS_VISIBLE | ES_AUTOHSCROLL as u32,
                input_x,
                edit_y,
                input_w,
                edit_h,
                hwnd,
                EDIT_ID as _,
                hinst,
                null(),
            );

            let font_input = make_font(-20, FW_NORMAL as i32);
            let font_list = make_font(-15, FW_NORMAL as i32);
            let font_bold = make_font(-18, FW_BOLD as i32);

            SendMessageW(hwnd_edit, WM_SETFONT, font_input as usize, 1);

            let old_proc_ptr = SetWindowLongPtrW(
                hwnd_edit,
                GWLP_WNDPROC,
                edit_subclass_proc as usize as isize,
            );
            let old_edit_proc: WNDPROC = std::mem::transmute(old_proc_ptr);

            let brush_bg = CreateSolidBrush(COL_BG);
            let brush_input = CreateSolidBrush(COL_INPUT_BG);
            let (mods, vk, spec) = config::load_hotkey();
            let mut st = State {
                hwnd_main: hwnd,
                hwnd_edit,
                old_edit_proc,
                font_input,
                font_list,
                font_bold,
                brush_bg,
                brush_input,
                apps: scan_start_menu(),
                aliases: load_alias_entries(),
                hotkey: (mods, vk),
                items: Vec::new(),
                selected: 0,
                scroll_offset: 0,
            };
            rebuild_items(&mut st, "");
            *STATE.lock().unwrap() = Some(st);
            spawn_menu_watcher(hwnd);
            let ok = RegisterHotKey(hwnd, HOTKEY_ID, mods, vk);
            println!("Loaded hotkey: {spec} (mods={mods:#x}, vk={vk:#x}), RegisterHotKey={ok}");
            SetFocus(hwnd_edit);
            0
        }
        WM_APPS_UPDATED => {
            let hwnd_edit = {
                let guard = STATE.lock().unwrap();
                guard.as_ref().map(|s| s.hwnd_edit)
            };
            if let Some(eh) = hwnd_edit {
                let q = get_edit_text(eh);
                let mut guard = STATE.lock().unwrap();
                if let Some(st) = guard.as_mut() {
                    rebuild_items(st, &q);
                }
                drop(guard);
                InvalidateRect(hwnd, null(), 0);
            }
            0
        }
        WM_CTLCOLOREDIT => {
            let hdc = wparam as HDC;
            SetTextColor(hdc, COL_TEXT);
            windows_sys::Win32::Graphics::Gdi::SetBkColor(hdc, COL_INPUT_BG);
            let guard = STATE.lock().unwrap();
            guard.as_ref().map(|s| s.brush_input as LRESULT).unwrap_or(0)
        }
        WM_COMMAND => {
            let id = (wparam & 0xFFFF) as isize;
            let code = ((wparam >> 16) & 0xFFFF) as u32;
            if id == EDIT_ID && code == EN_CHANGE {
                let hwnd_edit = {
                    let guard = STATE.lock().unwrap();
                    guard.as_ref().map(|s| s.hwnd_edit)
                };
                if let Some(eh) = hwnd_edit {
                    let q = get_edit_text(eh);
                    let mut guard = STATE.lock().unwrap();
                    if let Some(st) = guard.as_mut() {
                        rebuild_items(st, &q);
                    }
                    drop(guard);
                    InvalidateRect(hwnd, null(), 0);
                }
            }
            0
        }
        WM_MOUSEWHEEL => {
            let wheel_delta = ((wparam >> 16) as u16) as i16;
            let step = if wheel_delta > 0 { -1 } else { 1 };
            let mut guard = STATE.lock().unwrap();
            if let Some(st) = guard.as_mut() {
                scroll_by(st, step);
            }
            drop(guard);
            InvalidateRect(hwnd, null(), 0);
            0
        }
        WM_HOTKEY => {
            if wparam as i32 == HOTKEY_ID {
                toggle_window();
            }
            0
        }
        WM_ACTIVATE => {
            if (wparam & 0xFFFF) == WA_INACTIVE {
                let hwnd_edit = {
                    let guard = STATE.lock().unwrap();
                    guard.as_ref().map(|s| s.hwnd_edit)
                };
                if let Some(eh) = hwnd_edit {
                    hide_window(hwnd, eh);
                }
            }
            0
        }
        WM_PAINT => {
            paint_window(hwnd);
            0
        }
        WM_DESTROY => {
            windows_sys::Win32::UI::WindowsAndMessaging::PostQuitMessage(0);
            0
        }

        _ => DefWindowProcW(hwnd, msg, wparam, lparam),
    }
}

fn main() {
    unsafe {
        let hinst = GetModuleHandleW(null());
        let cls_name = to_wide("WinLaunchClass");

        let wc = WNDCLASSW {
            lpfnWndProc: Some(wnd_proc),
            hInstance: hinst,
            lpszClassName: cls_name.as_ptr(),
            hbrBackground: CreateSolidBrush(COL_BG),
            ..std::mem::zeroed()
        };
        RegisterClassW(&wc);

        let screen_w = GetSystemMetrics(SM_CXSCREEN);
        let screen_h = GetSystemMetrics(SM_CYSCREEN);
        let x = (screen_w - WIN_W) / 2;
        let y = (screen_h - WIN_H) / 3;

        let title = to_wide("lite-launcher");
        let hwnd = CreateWindowExW(
            WS_EX_TOPMOST | WS_EX_TOOLWINDOW,
            cls_name.as_ptr(),
            title.as_ptr(),
            WS_POPUP | WS_BORDER | WS_VISIBLE,
            if x > 0 { x } else { CW_USEDEFAULT },
            if y > 0 { y } else { CW_USEDEFAULT },
            WIN_W,
            WIN_H,
            null_mut(),
            null_mut(),
            hinst,
            null()
        );

        SetForegroundWindow(hwnd);

        let mut msg: MSG = std::mem::zeroed();
        while GetMessageW(&mut msg, null_mut(), 0, 0) > 0 {
            TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
    }
}
