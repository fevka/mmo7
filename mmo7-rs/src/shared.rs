//! Surucu <-> ayar penceresi, paylasilan bellek: o an basili fare tuslari, mod ve DPI kademesi.
//! DPI kademesi ayrica %APPDATA%\MMO7\state.json'a yazilir; program yeniden acilinca kaldigi yerden devam eder.

use std::sync::atomic::{AtomicU32, Ordering};
use windows_sys::Win32::Foundation::*;
use windows_sys::Win32::System::Memory::*;

const NAME: &str = "Local\\MMO7State2";
const SIZE: u32 = 12;

/// Farenin hiz (DPI) tusu 4 kademe arasinda doner.
pub const DPI_LEVELS: u32 = 4;
/// Hiz tusunun HID numarasi
pub const DPI_BUTTON: u32 = 20;

pub fn next_level(level: u32) -> u32 {
    (level + 1) % DPI_LEVELS
}

pub struct Shared {
    view: *const AtomicU32, // [0] basili tus bitleri, [1] mod + 1, [2] DPI kademesi + 1 (0 = bilinmiyor)
    handle: HANDLE,
}

unsafe impl Send for Shared {}

impl Shared {
    /// Surucu tarafi: olusturur; DPI kademesini kayitli durumdan baslatir.
    pub fn create() -> Option<Shared> {
        let s = unsafe {
            let sa = crate::sys::shared_security();
            let h = CreateFileMappingW(INVALID_HANDLE_VALUE, &sa, PAGE_READWRITE, 0, SIZE, crate::sys::wide(NAME).as_ptr());
            Self::map(h)
        }?;
        let st = load_state();
        s.slot(2).store(st.dpi_level % DPI_LEVELS + 1 | if st.synced { SYNCED } else { 0 }, Ordering::Relaxed);
        Some(s)
    }

    /// Ayar penceresi tarafi: surucu calisiyorsa acar (DPI kademesini duzeltebilsin diye yazilabilir).
    pub fn open() -> Option<Shared> {
        unsafe { Self::map(OpenFileMappingW(FILE_MAP_ALL_ACCESS, 0, crate::sys::wide(NAME).as_ptr())) }
    }

    unsafe fn map(h: HANDLE) -> Option<Shared> {
        if h.is_null() {
            return None;
        }
        let v = MapViewOfFile(h, FILE_MAP_ALL_ACCESS, 0, 0, SIZE as usize);
        if v.Value.is_null() {
            CloseHandle(h);
            return None;
        }
        Some(Shared { view: v.Value as *const AtomicU32, handle: h })
    }

    fn slot(&self, i: usize) -> &AtomicU32 {
        unsafe { &*self.view.add(i) }
    }

    pub fn set(&self, buttons: u32, mode: Option<usize>) {
        self.slot(0).store(buttons, Ordering::Relaxed);
        self.slot(1).store(mode.map_or(0, |m| m as u32 + 1), Ordering::Relaxed);
    }

    pub fn get(&self) -> (u32, Option<usize>) {
        let m = self.slot(1).load(Ordering::Relaxed);
        (self.slot(0).load(Ordering::Relaxed), m.checked_sub(1).map(|m| m as usize))
    }

    /// 0 tabanli DPI kademesi ve dogrulanmis mi (fareden okundu ya da kullanici esitledi).
    /// Yuva: dusuk bayt = kademe + 1 (0 = bilinmiyor), SYNCED biti = dogrulandi.
    pub fn dpi(&self) -> Option<(u32, bool)> {
        let v = self.slot(2).load(Ordering::Relaxed);
        (v & 0xFF).checked_sub(1).map(|l| (l, v & SYNCED != 0))
    }

    fn store_dpi(&self, level: u32, synced: bool) {
        let level = level % DPI_LEVELS;
        self.slot(2).store(level + 1 | if synced { SYNCED } else { 0 }, Ordering::Relaxed);
        save_state(State { dpi_level: level, synced });
    }

    /// Surucu: kademe fareden okunamadi, basis sayildi. "Dogrulandi" bilgisi korunur.
    pub fn set_dpi(&self, level: u32) {
        let synced = self.dpi().is_some_and(|(_, s)| s);
        self.store_dpi(level, synced);
    }

    /// Kademe kesin: fareden okundu (surucu) ya da kullanici elle esitledi (ayar penceresi).
    pub fn sync_dpi(&self, level: u32) {
        self.store_dpi(level, true);
    }
}

const SYNCED: u32 = 0x100;

// Fare kademeyi hareket raporunda bildirmez (dolgu bitleri hep 0) ama 0x74 yazmacindan okunur (driver.rs).
// Okuma basarisiz olursa basislar sayilir; o durumda kullanici gostergeyi elle esitler.

impl Drop for Shared {
    fn drop(&mut self) {
        unsafe {
            UnmapViewOfFile(MEMORY_MAPPED_VIEW_ADDRESS { Value: self.view as *mut _ });
            CloseHandle(self.handle);
        }
    }
}

#[derive(serde::Serialize, serde::Deserialize, Default)]
struct State {
    dpi_level: u32,
    /// kullanici gostergeyi farenin gercek kademesine bir kez esitledi mi
    #[serde(default)]
    synced: bool,
}

fn state_path() -> std::path::PathBuf {
    crate::config::data_dir().join("state.json")
}

fn load_state() -> State {
    std::fs::read_to_string(state_path()).ok().and_then(|t| serde_json::from_str::<State>(&t).ok()).unwrap_or_default()
}

fn save_state(s: State) {
    if let Ok(t) = serde_json::to_string(&s) {
        let _ = std::fs::write(state_path(), t);
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn dpi_cycles_through_four_levels() {
        let seq: Vec<u32> = std::iter::successors(Some(0), |&l| Some(super::next_level(l))).take(6).collect();
        assert_eq!(seq, vec![0, 1, 2, 3, 0, 1]);
    }
}
