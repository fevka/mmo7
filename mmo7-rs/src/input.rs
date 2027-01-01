//! Windows'a fare ve klavye girdisi gonderir (SendInput).

use windows_sys::Win32::UI::Input::KeyboardAndMouse::*;

fn send(i: INPUT) {
    sent(1, unsafe { SendInput(1, &i, std::mem::size_of::<INPUT>() as i32) });
}

/// SendInput gonderemediyse bir kez loga yazar (her raporda tekrarlamasin); yeniden basarili olunca sifirlanir.
fn sent(want: u32, got: u32) {
    use std::sync::atomic::{AtomicBool, Ordering};
    static FAILED: AtomicBool = AtomicBool::new(false);
    if got == want {
        FAILED.store(false, Ordering::Relaxed);
    } else if !FAILED.swap(true, Ordering::Relaxed) {
        crate::driver::log(&format!("SendInput {want} girdiden {got} tanesini gonderdi (hata {})", unsafe { windows_sys::Win32::Foundation::GetLastError() }));
    }
}

/// Makroda fare eylemleri tus gibi tasinir: bu sayi + macros::MOUSE sirasi (gercek tarama kodlariyla cakismaz)
pub const MOUSE_SCAN: u16 = 0xF000;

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
pub fn numpad_vk(scan: u16) -> Option<VIRTUAL_KEY> {
    Some(match scan {
        0x52 => VK_NUMPAD0, 0x4F => VK_NUMPAD1, 0x50 => VK_NUMPAD2, 0x51 => VK_NUMPAD3, 0x4B => VK_NUMPAD4,
        0x4C => VK_NUMPAD5, 0x4D => VK_NUMPAD6, 0x47 => VK_NUMPAD7, 0x48 => VK_NUMPAD8, 0x49 => VK_NUMPAD9,
        0x53 => VK_DECIMAL,
        _ => return None,
    })
}

/// Fiziksel tarama koduyla tus (oyunlar bunu okur); 0xE0xx genisletilmis tus.
fn key_input(scan: u16, up: bool) -> INPUT {
    if scan & 0xFF00 == MOUSE_SCAN {
        // makrodaki fare eylemi: 1-5 tus, 6-7 tekerlek (birakilisi yok: bos olay)
        let (flags, data) = match (scan & 0xFF, up) {
            (6, false) => (MOUSEEVENTF_WHEEL, 120),
            (7, false) => (MOUSEEVENTF_WHEEL, -120),
            (n, _) => mouse_button(n as u32).map_or((0, 0), |(d, u, data)| (if up { u } else { d }, data)),
        };
        return INPUT {
            r#type: INPUT_MOUSE,
            Anonymous: INPUT_0 { mi: MOUSEINPUT { dx: 0, dy: 0, mouseData: data as u32, dwFlags: flags, time: 0, dwExtraInfo: 0 } },
        };
    }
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

    #[test]
    fn macro_mouse_events() {
        let mi = |n, up| unsafe { key_input(MOUSE_SCAN + n, up).Anonymous.mi };
        assert_eq!((mi(1, false).dwFlags, mi(1, true).dwFlags), (MOUSEEVENTF_LEFTDOWN, MOUSEEVENTF_LEFTUP));
        assert_eq!((mi(5, false).dwFlags, mi(5, false).mouseData), (MOUSEEVENTF_XDOWN, 2));
        assert_eq!((mi(7, false).dwFlags, mi(7, false).mouseData as i32), (MOUSEEVENTF_WHEEL, -120));
        assert_eq!(mi(7, true).dwFlags, 0);
    }

    #[test]
    fn shared_modifier_stays_down() {
        let (ctrl, one, two) = (0x1D, 0x02, 0x03);
        let mut d = std::collections::BTreeMap::new();
        assert_eq!(count_down(&mut d, &[ctrl, one]), vec![ctrl, one]);
        assert_eq!(count_down(&mut d, &[ctrl, two]), vec![two]); // Ctrl zaten basili
        assert_eq!(count_up(&mut d, &[ctrl, two]), vec![two]); // Ctrl+1 hala basili: Ctrl kalkmaz
        assert_eq!(count_up(&mut d, &[ctrl, one]), vec![one, ctrl]);
        assert!(d.is_empty());
        assert_eq!(count_up(&mut d, &[one]), vec![one]); // sayilmamis tus yine de kalkar
    }
}

/// Tuslari tek SendInput ile yollar: araya baska girdi giremez, tek sistem cagrisi.
fn send_keys(it: impl Iterator<Item = INPUT>) {
    let v: Vec<INPUT> = it.collect();
    if !v.is_empty() {
        sent(v.len() as u32, unsafe { SendInput(v.len() as u32, v.as_ptr(), std::mem::size_of::<INPUT>() as i32) });
    }
}

/// Kisayollarin bastigi tuslar kac kez basili: ayni Ctrl'i kullanan iki kisayoldan biri birakilinca digerinin
/// Ctrl'i kalkmasin. Tus ilk basista iner, son birakista kalkar.
static DOWN: std::sync::Mutex<std::collections::BTreeMap<u16, u32>> = std::sync::Mutex::new(std::collections::BTreeMap::new());

/// Sayaci arttirir; yeni inmesi gereken tuslar.
fn count_down(d: &mut std::collections::BTreeMap<u16, u32>, scans: &[u16]) -> Vec<u16> {
    scans.iter().copied().filter(|s| {
        let c = d.entry(*s).or_insert(0);
        *c += 1;
        *c == 1
    }).collect()
}

/// Sayaci azaltir; kalkmasi gereken tuslar (ters sirada). Sayilmamis tus da kalkar (eski davranis).
fn count_up(d: &mut std::collections::BTreeMap<u16, u32>, scans: &[u16]) -> Vec<u16> {
    scans.iter().rev().copied().filter(|s| {
        let c = d.get(s).copied().unwrap_or(0);
        if c > 1 {
            d.insert(*s, c - 1);
            false
        } else {
            d.remove(s);
            true
        }
    }).collect()
}

/// Yaziyi klavye duzeninden bagimsiz yollar
pub fn text(s: &str) {
    let key = |c: u16, up: u32| INPUT {
        r#type: INPUT_KEYBOARD,
        Anonymous: INPUT_0 { ki: KEYBDINPUT { wVk: 0, wScan: c, dwFlags: KEYEVENTF_UNICODE | up, time: 0, dwExtraInfo: 0 } },
    };
    send_keys(s.encode_utf16().flat_map(|c| [key(c, 0), key(c, KEYEVENTF_KEYUP)]));
}

// Kilit gonderme bitene kadar tutulur: makro ile fare tusu ayni Ctrl'i kullanirken olaylar ters sirayla gitmesin.
pub fn press(scans: &[u16]) {
    let mut d = DOWN.lock().unwrap();
    let down = count_down(&mut d, scans);
    send_keys(down.into_iter().map(|s| key_input(s, false)));
}

pub fn release(scans: &[u16]) {
    let mut d = DOWN.lock().unwrap();
    let up = count_up(&mut d, scans);
    send_keys(up.into_iter().map(|s| key_input(s, true)));
}

pub fn tap(scans: &[u16]) {
    press(scans);
    release(scans);
}
