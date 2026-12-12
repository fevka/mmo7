//! Windows'a fare ve klavye girdisi gonderir (SendInput).

use windows_sys::Win32::UI::Input::KeyboardAndMouse::*;

fn send(i: INPUT) {
    unsafe {
        SendInput(1, &i, std::mem::size_of::<INPUT>() as i32);
    }
}

pub fn mouse(dx: i32, dy: i32, data: i32, flags: u32) {
    send(INPUT {
        r#type: INPUT_MOUSE,
        Anonymous: INPUT_0 {
            mi: MOUSEINPUT { dx, dy, mouseData: data as u32, dwFlags: flags, time: 0, dwExtraInfo: 0 },
        },
    });
}

pub fn move_by(dx: i32, dy: i32) {
    mouse(dx, dy, 0, MOUSEEVENTF_MOVE);
}

pub fn wheel(steps: i32) {
    mouse(0, 0, steps * 120, MOUSEEVENTF_WHEEL);
}

/// HID fare tusu 1-5 -> (basma bayragi, birakma bayragi, mouseData)
pub fn mouse_button(n: u32) -> Option<(u32, u32, i32)> {
    Some(match n {
        1 => (MOUSEEVENTF_LEFTDOWN, MOUSEEVENTF_LEFTUP, 0),
        2 => (MOUSEEVENTF_RIGHTDOWN, MOUSEEVENTF_RIGHTUP, 0),
        3 => (MOUSEEVENTF_MIDDLEDOWN, MOUSEEVENTF_MIDDLEUP, 0),
        4 => (MOUSEEVENTF_XDOWN, MOUSEEVENTF_XUP, 1),
        5 => (MOUSEEVENTF_XDOWN, MOUSEEVENTF_XUP, 2),
        _ => return None,
    })
}

pub fn button(n: u32, down: bool) {
    if let Some((d, u, data)) = mouse_button(n) {
        mouse(0, 0, data, if down { d } else { u });
    }
}

/// NumLock'a bagli numpad tarama kodu -> sabit sanal tus. Yalniz tarama koduyla gonderilince Windows
/// bunlari NumLock kapaliyken End/Home/oklar yapiyordu (num1 -> End); VK verilince NumLock'tan bagimsiz.
fn numpad_vk(scan: u16) -> Option<VIRTUAL_KEY> {
    Some(match scan {
        0x52 => VK_NUMPAD0, 0x4F => VK_NUMPAD1, 0x50 => VK_NUMPAD2, 0x51 => VK_NUMPAD3, 0x4B => VK_NUMPAD4,
        0x4C => VK_NUMPAD5, 0x4D => VK_NUMPAD6, 0x47 => VK_NUMPAD7, 0x48 => VK_NUMPAD8, 0x49 => VK_NUMPAD9,
        0x53 => VK_DECIMAL,
        _ => return None,
    })
}

/// Fiziksel tarama koduyla tus (oyunlar bunu okur); 0xE0xx genisletilmis tus.
fn key_input(scan: u16, up: bool) -> INPUT {
    let vk = numpad_vk(scan);
    let mut flags = if vk.is_some() { 0 } else { KEYEVENTF_SCANCODE };
    if up {
        flags |= KEYEVENTF_KEYUP;
    }
    if scan >> 8 == 0xE0 {
        flags |= KEYEVENTF_EXTENDEDKEY;
    }
    INPUT {
        r#type: INPUT_KEYBOARD,
        Anonymous: INPUT_0 {
            ki: KEYBDINPUT { wVk: vk.unwrap_or(0), wScan: scan & 0xFF, dwFlags: flags, time: 0, dwExtraInfo: 0 },
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn numpad_keys_get_fixed_vk() {
        let ki = |s| unsafe { key_input(s, false).Anonymous.ki };
        assert_eq!(ki(0x4F).wVk, VK_NUMPAD1); // num1, NumLock'tan bagimsiz
        assert_eq!(ki(0x4F).dwFlags & KEYEVENTF_SCANCODE, 0);
        assert_eq!(ki(0xE04F).wVk, 0); // gercek End tusu: tarama kodu + genisletilmis
        assert_ne!(ki(0xE04F).dwFlags & KEYEVENTF_EXTENDEDKEY, 0);
        assert_eq!(ki(0x24).wVk, 0); // J: degismedi
    }
}

/// Tuslari tek SendInput ile yollar: araya baska girdi giremez, tek sistem cagrisi.
fn send_keys(it: impl Iterator<Item = INPUT>) {
    let v: Vec<INPUT> = it.collect();
    if !v.is_empty() {
        unsafe {
            SendInput(v.len() as u32, v.as_ptr(), std::mem::size_of::<INPUT>() as i32);
        }
    }
}

pub fn press(scans: &[u16]) {
    send_keys(scans.iter().map(|&s| key_input(s, false)));
}

pub fn release(scans: &[u16]) {
    send_keys(scans.iter().rev().map(|&s| key_input(s, true)));
}

pub fn tap(scans: &[u16]) {
    press(scans);
    release(scans);
}
