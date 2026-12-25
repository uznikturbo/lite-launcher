use windows_sys::Win32::UI::Input::KeyboardAndMouse::{
    MOD_ALT, MOD_CONTROL, MOD_NOREPEAT, MOD_SHIFT, MOD_WIN,
    VK_ESCAPE, VK_F1, VK_RETURN, VK_SPACE, VK_TAB,
};

pub fn parse_hotkey(spec: &str) -> Option<(u32, u32)> {
    let mut mods = MOD_NOREPEAT;
    let mut vk: Option<u32> = None;

    for part in spec.split('+').map(|s| s.trim().to_ascii_lowercase()) {
        match part.as_str() {
            "" => continue,
            "ctrl" | "control" => mods |= MOD_CONTROL,
            "alt" => mods |= MOD_ALT,
            "shift" => mods |= MOD_SHIFT,
            "win" | "super" => mods |= MOD_WIN,
            "space" => vk = Some(VK_SPACE as u32),
            "tab" => vk = Some(VK_TAB as u32),
            "enter" => vk = Some(VK_RETURN as u32),
            "esc" | "escape" => vk = Some(VK_ESCAPE as u32),
            s if s.len() == 1 => {
                let b = s.as_bytes()[0];
                if b.is_ascii_alphanumeric() {
                    vk = Some(b.to_ascii_uppercase() as u32);
                } else {
                    return None;
                }
            }
            s if s.starts_with('f') => {
                let n: u32 = s[1..].parse().ok()?;
                if (1..=12).contains(&n) {
                    vk = Some(VK_F1 as u32 + (n - 1));
                } else {
                    return None;
                }
            }
            _ => return None,
        }
    }

    Some((mods, vk?))
}
