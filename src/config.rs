use std::path::PathBuf;

use windows_sys::Win32::UI::Input::KeyboardAndMouse::{MOD_CONTROL, MOD_NOREPEAT, VK_SPACE};

use crate::hotkey::parse_hotkey;

fn config_path() -> PathBuf {
    let base = std::env::var_os("APPDATA")
        .map(PathBuf::from)
        .unwrap_or_else(|| {
            std::env::current_exe()
                .ok()
                .and_then(|p| p.parent().map(PathBuf::from))
                .unwrap_or_else(|| PathBuf::from("."))
        });
    let dir = base.join("lite-launcher");
    let _ = std::fs::create_dir_all(&dir);
    dir.join("config.ini")
}

fn ini_get<'a>(content: &'a str, section: &str, key: &str) -> Option<&'a str> {
    let mut in_section = false;
    for raw in content.lines() {
        let line = raw.trim();
        if line.is_empty() || line.starts_with('#') || line.starts_with(';') {
            continue;
        }
        if line.starts_with('[') && line.ends_with(']') {
            in_section = line[1..line.len() - 1].trim().eq_ignore_ascii_case(section);
            continue;
        }
        if in_section {
            if let Some((k, v)) = line.split_once('=') {
                if k.trim().eq_ignore_ascii_case(key) {
                    return Some(v.trim());
                }
            }
        }
    }
    None
}

fn ini_set(content: &str, section: &str, key: &str, value: &str) -> String {
    let mut out = Vec::new();
    let mut in_section = false;
    let mut section_found = false;
    let mut key_written = false;

    for raw in content.lines() {
        let line = raw.trim();
        if line.starts_with('[') && line.ends_with(']') {
            if in_section && !key_written {
                out.push(format!("{key}={value}"));
                key_written = true;
            }
            in_section = line[1..line.len() - 1].trim().eq_ignore_ascii_case(section);
            if in_section {
                section_found = true;
            }
            out.push(raw.to_string());
            continue;
        }

        if in_section {
            if let Some((k, _)) = line.split_once('=') {
                if k.trim().eq_ignore_ascii_case(key) {
                    out.push(format!("{key}={value}"));
                    key_written = true;
                    continue;
                }
            }
        }

        out.push(raw.to_string());
    }

    if !section_found {
        if !out.is_empty() {
            out.push(String::new());
        }
        out.push(format!("[{section}]"));
        out.push(format!("{key}={value}"));
    } else if !key_written {
        out.push(format!("{key}={value}"));
    }

    out.join("\n") + "\n"
}

pub fn load_hotkey() -> (u32, u32, String) {
    let path = config_path();
    if let Ok(content) = std::fs::read_to_string(&path) {
        if let Some(spec) = ini_get(&content, "general", "hotkey") {
            if let Some((mods, vk)) = parse_hotkey(spec) {
                return (mods, vk, spec.to_string());
            }
        }
    }
    (MOD_CONTROL | MOD_NOREPEAT, VK_SPACE as u32, "Ctrl+Space".to_string())
}

pub fn save_hotkey(spec: &str) {
    let path = config_path();
    let existing = std::fs::read_to_string(&path).unwrap_or_default();
    let updated = ini_set(&existing, "general", "hotkey", spec.trim());
    if let Err(e) = std::fs::write(&path, updated) {
        eprintln!("Unable to save config.ini in {}: {e}", path.display());
    }
}

pub fn load_aliases() -> Vec<(String, String)> {
    let path = config_path();
    let Ok(content) = std::fs::read_to_string(path) else {
        return Vec::new();
    };

    let mut out = Vec::new();
    let mut in_section = false;

    for raw in content.lines() {
        let line = raw.trim();
        if line.is_empty() || line.starts_with('#') || line.starts_with(';') {
            continue;
        }
        if line.starts_with('[') && line.ends_with(']') {
            in_section = line[1..line.len() - 1]
                .trim()
                .eq_ignore_ascii_case("aliases");
            continue;
        }
        if in_section {
            if let Some((k, v)) = line.split_once('=') {
                let name = k.trim();
                let target = v.trim();
                if !name.is_empty() && !target.is_empty() {
                    out.push((name.to_string(), target.to_string()));
                }
            }
        }
    }

    out
}

pub fn save_alias(name: &str, target: &str) {
    let path = config_path();
    let existing = std::fs::read_to_string(&path).unwrap_or_default();
    let updated = ini_set(&existing, "aliases", name.trim(), target.trim());
    if let Err(e) = std::fs::write(&path, updated) {
        eprintln!("Unable to save alias in {}: {e}", path.display());
    }
}
