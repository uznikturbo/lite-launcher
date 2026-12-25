use windows_sys::Win32::Foundation::{COLORREF, HWND, RECT};
use windows_sys::Win32::Graphics::Gdi::{
    BeginPaint, BitBlt, CreateCompatibleBitmap, CreateCompatibleDC, CreateFontW, CreateSolidBrush,
    DeleteDC, DeleteObject, DrawTextW, EndPaint, FillRect, SelectObject, SetBkMode, SetTextColor,
    DT_LEFT, DT_RIGHT, DT_SINGLELINE, DT_VCENTER, HFONT, PAINTSTRUCT, SRCCOPY, TRANSPARENT,
};
use windows_sys::Win32::UI::WindowsAndMessaging::GetClientRect;

use crate::{calc, to_wide, SearchItem, INPUT_H, MAX_VISIBLE, ROW_H, STATE};

const fn rgb(r: u8, g: u8, b: u8) -> COLORREF {
    (r as u32) | ((g as u32) << 8) | ((b as u32) << 16)
}

pub const WIN_W: i32 = 600;
pub const WIN_H: i32 = 380;

pub const COL_BG: COLORREF = rgb(10, 10, 12);
pub const COL_INPUT_BG: COLORREF = rgb(18, 18, 22);
pub const COL_SEL_BG: COLORREF = rgb(36, 36, 48);
pub const COL_TEXT: COLORREF = rgb(230, 230, 235);
pub const COL_MUTED: COLORREF = rgb(135, 135, 150);
pub const COL_ACCENT: COLORREF = rgb(130, 92, 246);

pub unsafe fn paint_window(hwnd: HWND) {
    let mut ps: PAINTSTRUCT = std::mem::zeroed();
    let hdc = BeginPaint(hwnd, &mut ps);

    let mut rc: RECT = std::mem::zeroed();
    GetClientRect(hwnd, &mut rc);
    let w = rc.right - rc.left;
    let h = rc.bottom - rc.top;

    let mem_dc = CreateCompatibleDC(hdc);
    let mem_bmp = CreateCompatibleBitmap(hdc, w, h);
    let old_bmp = SelectObject(mem_dc, mem_bmp);

    let guard = STATE.lock().unwrap();
    if let Some(st) = guard.as_ref() {
        FillRect(mem_dc, &rc, st.brush_bg);
        SetBkMode(mem_dc, TRANSPARENT as i32);

        let start_y = 12 + INPUT_H + 8;
        for (row, item) in st
            .items
            .iter()
            .skip(st.scroll_offset)
            .take(MAX_VISIBLE)
            .enumerate()
        {
            let actual_idx = st.scroll_offset + row;
            let y = start_y + (row as i32) * ROW_H;
            let mut row_rc = RECT {
                left: 12,
                top: y,
                right: w - 12,
                bottom: y + ROW_H,
            };

            if actual_idx == st.selected {
                let sel_brush = CreateSolidBrush(COL_SEL_BG);
                FillRect(mem_dc, &row_rc, sel_brush);
                DeleteObject(sel_brush);
            }

            match item {
                SearchItem::CalcResult(val) => {
                    SelectObject(mem_dc, st.font_bold);
                    SetTextColor(mem_dc, COL_ACCENT);
                    let mut q = to_wide("=");
                    DrawTextW(
                        mem_dc,
                        q.as_mut_ptr(),
                        -1,
                        &mut row_rc,
                        DT_LEFT | DT_VCENTER | DT_SINGLELINE
                    );

                    let mut res_rc = row_rc;
                    res_rc.left += 22;
                    SetTextColor(mem_dc, COL_TEXT);
                    let mut txt = to_wide(&calc::format_num(*val));
                    DrawTextW(
                        mem_dc,
                        txt.as_mut_ptr(),
                        -1,
                        &mut res_rc,
                        DT_LEFT | DT_VCENTER | DT_SINGLELINE,
                    );

                    SelectObject(mem_dc, st.font_list);
                    SetTextColor(mem_dc, COL_MUTED);
                    let mut hint = to_wide("Enter - Copy");
                    DrawTextW(
                        mem_dc,
                        hint.as_mut_ptr(),
                        -1,
                        &mut row_rc,
                        DT_RIGHT | DT_VCENTER | DT_SINGLELINE
                    );
                }
                SearchItem::SetHotKey(spec, _, _) => {
                    SelectObject(mem_dc, st.font_list);
                    SetTextColor(mem_dc, COL_ACCENT);
                    let mut txt = to_wide(&format!("Apply bind: {spec} (Enter)"));
                    DrawTextW(
                        mem_dc,
                        txt.as_mut_ptr(),
                        -1,
                        &mut row_rc,
                        DT_LEFT | DT_VCENTER | DT_SINGLELINE,
                    );
                }
                SearchItem::SetAlias(name, target) => {
                    SelectObject(mem_dc, st.font_list);
                    SetTextColor(mem_dc, COL_ACCENT);
                    let mut txt = to_wide(&format!("Alias: {name} -> {target} (Enter)"));
                    DrawTextW(
                        mem_dc,
                        txt.as_mut_ptr(),
                        -1,
                        &mut row_rc,
                        DT_LEFT | DT_VCENTER | DT_SINGLELINE,
                    );
                }
                SearchItem::App(app) => {
                    SelectObject(mem_dc, st.font_list);
                    SetTextColor(mem_dc, COL_TEXT);
                    let mut txt = to_wide(&app.name);
                    DrawTextW(
                        mem_dc,
                        txt.as_mut_ptr(),
                        -1,
                        &mut row_rc,
                        DT_LEFT | DT_VCENTER | DT_SINGLELINE
                    );
                }
            }
        }
    }
    drop(guard);

    BitBlt(hdc, 0, 0, w, h, mem_dc, 0, 0, SRCCOPY);
    SelectObject(mem_dc, old_bmp);
    DeleteObject(mem_bmp);
    DeleteDC(mem_dc);
    EndPaint(hwnd, &mut ps);
}

pub unsafe fn make_font(height: i32, weight: i32) -> HFONT {
    let face = to_wide("Segoe UI");
    CreateFontW(
        height,
        0,
        0,
        0,
        weight,
        0,
        0,
        0,
        1,
        0,
        0,
        0,
        0,
        face.as_ptr(),
    )
}
