use std::path::{Path, PathBuf};
use std::time::Duration;

use windows_sys::Win32::Foundation::{HWND, INVALID_HANDLE_VALUE, WAIT_OBJECT_0};
use windows_sys::Win32::Storage::FileSystem::{
    FindFirstChangeNotificationW, FindNextChangeNotification, FILE_NOTIFY_CHANGE_DIR_NAME,
    FILE_NOTIFY_CHANGE_FILE_NAME,
};
use windows_sys::Win32::System::Threading::{WaitForMultipleObjects, INFINITE};
use windows_sys::Win32::UI::WindowsAndMessaging::PostMessageW;

use crate::{to_wide, STATE, WM_APPS_UPDATED};

#[derive(Clone)]
pub struct AppEntry {
    pub name: String,
    pub name_lower: String,
    pub path: PathBuf,
}

fn start_menu_dirs() -> Vec<PathBuf> {
    let mut dirs = Vec::new();
    for var in ["ProgramData", "APPDATA"] {
        if let Ok(base) = std::env::var(var) {
            let dir = PathBuf::from(base).join(r"Microsoft\Windows\Start Menu\Programs");
            if dir.exists() {
                dirs.push(dir);
            }
        }
    }
    dirs
}

pub fn spawn_menu_watcher(hwnd: HWND) {
    let hwnd_addr = hwnd as usize;
    std::thread::spawn(move || unsafe {
        let dirs = start_menu_dirs();
        let mut handles = Vec::new();

        for dir in &dirs {
            let wide = to_wide(&dir.to_string_lossy());
            let h = FindFirstChangeNotificationW(
                wide.as_ptr(),
                1,
                FILE_NOTIFY_CHANGE_FILE_NAME | FILE_NOTIFY_CHANGE_DIR_NAME,
            );
            if h != INVALID_HANDLE_VALUE && !h.is_null() {
                handles.push(h);
            }
        }

        if handles.is_empty() {
            return;
        }

        loop {
            let res = WaitForMultipleObjects(handles.len() as u32, handles.as_ptr(), 0, INFINITE);
            if res >= WAIT_OBJECT_0 && res < WAIT_OBJECT_0 + handles.len() as u32 {
                let idx = (res - WAIT_OBJECT_0) as usize;
                FindNextChangeNotification(handles[idx]);

                std::thread::sleep(Duration::from_millis(300));
                let new_apps = scan_start_menu();

                {
                    let mut guard = STATE.lock().unwrap();
                    if let Some(st) = guard.as_mut() {
                        st.apps = new_apps;
                    }
                }

                PostMessageW(hwnd_addr as HWND, WM_APPS_UPDATED, 0, 0);
            } else {
                break;
            }
        }
    });
}

pub fn scan_start_menu() -> Vec<AppEntry> {
    let mut apps = Vec::new();
    for var in ["ProgramData", "APPDATA"] {
        if let Ok(base) = std::env::var(var) {
            let dir = PathBuf::from(base).join(r"Microsoft\Windows\Start Menu\Programs");
            scan_dir(&dir, &mut apps);
        }
    }
    apps.sort_by(|a, b| a.name_lower.cmp(&b.name_lower));
    apps.dedup_by(|a, b| a.name_lower == b.name_lower);
    apps
}

fn scan_dir(dir: &Path, out: &mut Vec<AppEntry>) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            scan_dir(&path, out);
        } else {
            let ext = path.extension().and_then(|s| s.to_str()).unwrap_or("");
            if ext.eq_ignore_ascii_case("lnk") || ext.eq_ignore_ascii_case("exe") {
                if let Some(stem) = path.file_stem().and_then(|s| s.to_str()) {
                    out.push(AppEntry {
                        name: stem.to_string(),
                        name_lower: stem.to_lowercase(),
                        path,
                    });
                }
            }
        }
    }
}

pub fn fuzzy_score(query: &str, text_lower: &str) -> Option<i32> {
    if query.is_empty() {
        return Some(0);
    }

    let q_chars: Vec<char> = query.chars().collect();
    let t_chars: Vec<char> = text_lower.chars().collect();

    let mut score: i32 = 0;
    let mut qi = 0;
    let mut prev_match_idx: Option<usize> = None;

    for (ti, &tc) in t_chars.iter().enumerate() {
        if qi < q_chars.len() && tc == q_chars[qi] {
            score += 10;

            if ti == 0 || is_separator(t_chars[ti - 1]) {
                score += 20;
            }

            if let Some(prev) = prev_match_idx {
                if ti == prev + 1 {
                    score += 15;
                } else {
                    score -= (ti - prev - 1) as i32;
                }
            }

            prev_match_idx = Some(ti);
            qi += 1;
        }
    }

    if qi != q_chars.len() {
        return None;
    }

    if text_lower.starts_with(query) {
        score += 40;
    } else if text_lower.contains(query) {
        score += 20;
    }

    score -= (t_chars.len() as i32).min(40);

    Some(score)
}


fn is_separator(c: char) -> bool {
    matches!(c, ' ' | '-' | '_' | '.' | '/' | '\\')
}
