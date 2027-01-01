//! Otomatik profil: hangi program ondeyken hangi profil (ve istenirse hangi mod) kullanilsin.
//! Kurallar %APPDATA%\MMO7\auto_profiles.json'da; ayar penceresi yazar, tepsideki surucu okur.

use serde::{Deserialize, Serialize};
use std::path::PathBuf;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Rule {
    /// Program dosyasinin adi, ornegin "Wow.exe" (buyuk/kucuk harf farketmez)
    pub exe: String,
    pub profile: String,
    /// Some(i): bu program one gelince i. mod (0 tabanli); faredeki mod tusuna basilinca biter
    #[serde(default)]
    pub mode: Option<usize>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct AutoProfiles {
    #[serde(default = "yes")]
    pub enabled: bool,
    /// Kurali olmayan bir program ondeyken kullanilan profil; bos: profil degistirilmez
    #[serde(default)]
    pub default_profile: String,
    #[serde(default)]
    pub rules: Vec<Rule>,
    /// Profil adi -> genel kisayol ("ctrl+alt+1"); tepsi RegisterHotKey ile kaydeder
    #[serde(default, skip_serializing_if = "std::collections::BTreeMap::is_empty")]
    pub hotkeys: std::collections::BTreeMap<String, String>,
    /// Favori profiller (sag yan tus favoriler arasinda gezer; secme penceresinde ustte)
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub favorites: Vec<String>,
    #[serde(default)]
    pub side_button: SideAction,
}

/// Sag yan tus (19) kisayolsuzken ne yapar.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub enum SideAction {
    /// imlecin yaninda kucuk profil secme penceresi
    #[default]
    Picker,
    /// yalniz favori profiller arasinda sirayla (favori yoksa hepsi)
    Favorites,
    /// tum profiller arasinda sirayla
    Next,
}

fn yes() -> bool {
    true
}

impl Default for AutoProfiles {
    fn default() -> Self {
        AutoProfiles { enabled: true, default_profile: String::new(), rules: vec![], hotkeys: Default::default(), favorites: vec![], side_button: SideAction::default() }
    }
}

impl AutoProfiles {
    fn path() -> PathBuf {
        crate::config::data_dir().join("auto_profiles.json")
    }

    pub fn load() -> AutoProfiles {
        std::fs::read_to_string(Self::path()).ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default()
    }

    pub fn save(&self) -> Result<(), String> {
        let text = serde_json::to_string_pretty(self).map_err(|e| e.to_string())?;
        // gecici dosya + yerine koyma: yarim yazilmis dosya okunup bos kural olarak geri kaydedilmesin
        let path = Self::path();
        let tmp = path.with_extension(format!("json.{}.tmp", std::process::id()));
        std::fs::write(&tmp, text).map_err(|e| e.to_string())?;
        std::fs::rename(&tmp, &path).map_err(|e| {
            let _ = std::fs::remove_file(&tmp);
            e.to_string()
        })
    }

    /// Silinen profile bagli kurallar, kisayol ve "diger programlarda" secimi kaldirilir. Bir sey degistiyse true.
    pub fn forget_profile(&mut self, name: &str) -> bool {
        let before = self.clone();
        self.rules.retain(|r| !r.profile.eq_ignore_ascii_case(name));
        self.hotkeys.retain(|p, _| !p.eq_ignore_ascii_case(name));
        self.favorites.retain(|p| !p.eq_ignore_ascii_case(name));
        if self.default_profile.eq_ignore_ascii_case(name) {
            self.default_profile.clear();
        }
        *self != before
    }

    /// Ondeki programa gore hedef (profil, mod). None: hicbir sey degismesin.
    pub fn target(&self, exe: &str) -> Option<(String, Option<usize>)> {
        if !self.enabled {
            return None;
        }
        if let Some(r) = self.rules.iter().find(|r| r.exe.eq_ignore_ascii_case(exe)) {
            return Some((r.profile.clone(), r.mode));
        }
        (!self.default_profile.is_empty()).then(|| (self.default_profile.clone(), None))
    }
}

/// "ctrl+alt+1" -> (RegisterHotKey degistiricileri, sanal tus). Tek bir ana tus olmali; F13-F24 disinda
/// en az bir Ctrl/Alt/Shift gerekir (yoksa tus her yerde yazilamaz olur).
pub fn hotkey_parts(combo: &str) -> Option<(u32, u32)> {
    use windows_sys::Win32::UI::Input::KeyboardAndMouse::*;
    let (mut mods, mut key) = (0u32, None);
    for p in combo.split('+').map(|p| p.trim().to_lowercase()) {
        match p.as_str() {
            "ctrl" | "rctrl" => mods |= MOD_CONTROL,
            "alt" | "ralt" => mods |= MOD_ALT,
            "shift" | "rshift" => mods |= MOD_SHIFT,
            _ if key.is_some() => return None,
            _ => key = Some(p),
        }
    }
    let key = key?;
    let bare_ok = key.strip_prefix('f').and_then(|n| n.parse::<u32>().ok()).is_some_and(|n| (13..=24).contains(&n));
    if mods == 0 && !bare_ok {
        return None;
    }
    let scan = crate::config::scan_of(&key)?;
    // numpad: Windows'un cevirisi NumLock kapaliymis gibi End/Home/ok verir
    let vk = crate::input::numpad_vk(scan).map_or_else(|| unsafe { MapVirtualKeyW(scan as u32, MAPVK_VSC_TO_VK_EX) }, u32::from);
    (vk != 0).then_some((mods | MOD_NOREPEAT, vk))
}

/// On plandaki pencerenin programinin dosya adi (ornegin "Wow.exe").
pub fn foreground_exe() -> Option<String> {
    use windows_sys::Win32::Foundation::CloseHandle;
    use windows_sys::Win32::System::Threading::{OpenProcess, QueryFullProcessImageNameW, PROCESS_QUERY_LIMITED_INFORMATION};
    use windows_sys::Win32::UI::WindowsAndMessaging::{GetForegroundWindow, GetWindowThreadProcessId};
    unsafe {
        let hwnd = GetForegroundWindow();
        if hwnd.is_null() {
            return None;
        }
        let mut pid = 0u32;
        GetWindowThreadProcessId(hwnd, &mut pid);
        let h = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
        if h.is_null() {
            return None;
        }
        let mut buf = [0u16; 1024];
        let mut n = buf.len() as u32;
        let ok = QueryFullProcessImageNameW(h, 0, buf.as_mut_ptr(), &mut n);
        CloseHandle(h);
        if ok == 0 {
            return None;
        }
        let path = PathBuf::from(String::from_utf16_lossy(&buf[..n as usize]));
        path.file_name().map(|f| f.to_string_lossy().into_owned())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn picks_rule_then_default() {
        let mut a = AutoProfiles {
            enabled: true,
            default_profile: "Varsayılan".into(),
            rules: vec![Rule { exe: "Wow.exe".into(), profile: "WoW".into(), mode: Some(1) }],
            ..Default::default()
        };
        assert_eq!(a.target("WOW.EXE"), Some(("WoW".into(), Some(1))));
        assert_eq!(a.target("chrome.exe"), Some(("Varsayılan".into(), None)));
        a.default_profile.clear();
        assert_eq!(a.target("chrome.exe"), None); // varsayilan yok: profil degismez
        a.enabled = false;
        assert_eq!(a.target("Wow.exe"), None);
    }

    #[test]
    fn deleted_profile_leaves_nothing_behind() {
        let mut a = AutoProfiles { default_profile: "WoW".into(), ..Default::default() };
        a.rules.push(Rule { exe: "Wow.exe".into(), profile: "wow".into(), mode: None });
        a.rules.push(Rule { exe: "Code.exe".into(), profile: "Kod".into(), mode: None });
        a.hotkeys.insert("WoW".into(), "ctrl+alt+1".into());
        a.favorites.push("wow".into());
        assert!(a.forget_profile("WoW"));
        assert_eq!(a.rules.len(), 1);
        assert!(a.hotkeys.is_empty() && a.default_profile.is_empty() && a.favorites.is_empty());
        assert!(!a.forget_profile("WoW"));
    }

    #[test]
    fn hotkeys_need_a_modifier() {
        use windows_sys::Win32::UI::Input::KeyboardAndMouse::*;
        assert_eq!(hotkey_parts("ctrl+alt+f13"), Some((MOD_CONTROL | MOD_ALT | MOD_NOREPEAT, VK_F13 as u32)));
        assert_eq!(hotkey_parts("f24"), Some((MOD_NOREPEAT, VK_F24 as u32)));
        assert!(hotkey_parts("ctrl+alt+1").is_some());
        assert_eq!(hotkey_parts("ctrl+num1"), Some((MOD_CONTROL | MOD_NOREPEAT, VK_NUMPAD1 as u32)));
        assert_eq!(hotkey_parts("ctrl+end"), Some((MOD_CONTROL | MOD_NOREPEAT, VK_END as u32)));
        assert_eq!(hotkey_parts("g"), None); // tek harf her yerde yazilamaz olurdu
        assert_eq!(hotkey_parts("ctrl+alt"), None);
        assert_eq!(hotkey_parts("ctrl+1+2"), None);
    }

    #[test]
    fn old_or_missing_fields_load() {
        let a: AutoProfiles = serde_json::from_str(r#"{"rules":[{"exe":"a.exe","profile":"P"}]}"#).unwrap();
        assert!(a.enabled && a.rules[0].mode.is_none());
    }

    #[test]
    fn foreground_is_readable() {
        // test penceresiz calisabilir: yalniz cokmedigini ve bir dosya adi verdiginde .exe oldugunu dene
        if let Some(e) = foreground_exe() {
            assert!(e.to_lowercase().ends_with(".exe"), "{e}");
        }
    }
}
