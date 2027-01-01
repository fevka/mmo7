//! Arayuz metinleri (6 dil). Her dilin metinleri src/i18n/<kod>.rs'de. Secim %APPDATA%\MMO7\ui.json'da
//! saklanir; ilk acilista Windows'un arayuz dili.

use serde::{Deserialize, Serialize};

mod de;
mod en;
mod es;
mod ja;
mod tr;
mod zh;

#[derive(Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Debug)]
#[serde(rename_all = "lowercase")]
pub enum Lang {
    Tr,
    En,
    De,
    Es,
    Zh,
    Ja,
}

pub struct T {
    pub window_title: &'static str,
    pub on_enter: &'static str,
    pub live: &'static str,
    pub driver_off: &'static str,
    pub start_driver: &'static str,
    pub move_mouse: &'static str,
    pub press_button: &'static str,
    pub pressed: &'static str,
    pub open_pr0: &'static str,
    pub import: &'static str,
    pub export: &'static str,
    pub edit_pos: &'static str,
    pub save_pos: &'static str,
    pub save: &'static str,
    pub empty: &'static str,
    pub normal_middle: &'static str,
    pub normal_back: &'static str,
    pub normal_forward: &'static str,
    pub spot_hint: &'static str,
    pub drag_hint: &'static str,
    pub current_mode: &'static str,
    pub assign_key: &'static str,
    pub press_combo: &'static str,
    pub current: &'static str,
    pub cancel: &'static str,
    pub clear: &'static str,
    pub on_mode_switch: &'static str,
    pub saved_running: &'static str,
    pub saved_stopped: &'static str,
    pub save_failed: &'static str,
    pub unreadable: &'static str,
    pub exported: &'static str,
    pub export_failed: &'static str,
    pub pos_saved: &'static str,
    pub pos_failed: &'static str,
    pub capture_failed: &'static str,
    pub unsupported_key: &'static str,
    pub settings_bad: &'static str,
    pub unsaved: &'static str,
    pub driver_running: &'static str,
    pub driver_stopped: &'static str,
    pub quit_title: &'static str,
    pub quit_question: &'static str,
    pub save_quit: &'static str,
    pub quit_nosave: &'static str,
    pub maximize: &'static str,
    pub close: &'static str,
    pub tray_settings: &'static str,
    pub tray_autostart: &'static str,
    pub tray_exit: &'static str,
    pub profile_filter: &'static str,
    pub config_filter: &'static str,
    pub help: &'static str,
    pub setup_needed: &'static str,
    pub setup_missing: &'static str,
    pub auto_install: &'static str,
    pub installing: &'static str,
    pub install_ok: &'static str,
    pub install_fail: &'static str,
    pub settings: &'static str,
    pub sec_general: &'static str,
    pub language: &'static str,
    pub start_with_windows: &'static str,
    pub start_hint: &'static str,
    pub sec_mouse: &'static str,
    pub speed: &'static str,
    pub speed_hint: &'static str,
    pub precision: &'static str,
    pub precision_hint: &'static str,
    pub normal_precision: &'static str,
    pub sec_macros: &'static str,
    pub macros_hint: &'static str,
    pub macro_word: &'static str,
    pub macro_new: &'static str,
    pub macro_delete: &'static str,
    pub macro_name: &'static str,
    pub macro_none: &'static str,
    pub macro_repeat: &'static str,
    pub repeat_once: &'static str,
    pub repeat_held: &'static str,
    pub repeat_toggle: &'static str,
    pub step_tap: &'static str,
    pub step_down: &'static str,
    pub step_up: &'static str,
    pub step_wait: &'static str,
    pub step_remove: &'static str,
    pub add_key: &'static str,
    pub add_wait: &'static str,
    pub macro_times: &'static str,
    pub macro_gap: &'static str,
    pub stage_press: &'static str,
    pub stage_hold: &'static str,
    pub stage_release: &'static str,
    pub step_text: &'static str,
    pub add_click: &'static str,
    pub add_text: &'static str,
    pub macro_record: &'static str,
    pub rec_title: &'static str,
    pub rec_hint: &'static str,
    pub rec_timed: &'static str,
    pub rec_done: &'static str,
    pub step_up_tip: &'static str,
    pub step_down_tip: &'static str,
    pub sec_unit: &'static str,
    pub mouse: [&'static str; 7],
    pub reset: &'static str,
    pub sec_profile: &'static str,
    pub sec_this_profile: &'static str,
    pub profile_hint: &'static str,
    pub sec_driver: &'static str,
    pub drv_ready: &'static str,
    pub drv_needs: &'static str,
    pub drv_missing: &'static str,
    pub reinstall: &'static str,
    pub sec_about: &'static str,
    pub about_text: &'static str,
    pub to_tray: &'static str,
    pub dpi_level: &'static str,
    pub dpi_hint: &'static str,
    pub dpi_unsynced: &'static str,
    pub tray_profiles: &'static str,
    pub tray_load_profile: &'static str,
    pub new_profile: &'static str,
    pub save_as: &'static str,
    pub delete: &'static str,
    pub profile_name: &'static str,
    pub ok: &'static str,
    pub profile_switched: &'static str,
    pub profile_added: &'static str,
    pub profile_deleted: &'static str,
    pub remove_winusb: &'static str,
    pub removing: &'static str,
    pub remove_ok: &'static str,
    pub remove_fail: &'static str,
    /// "{}" yerine profil adi yazilir
    pub delete_question: &'static str,
    pub tray_auto: &'static str,
    pub sec_auto: &'static str,
    pub auto_enable: &'static str,
    pub auto_hint: &'static str,
    pub auto_other: &'static str,
    pub auto_other_hint: &'static str,
    pub auto_keep: &'static str,
    pub auto_add: &'static str,
    pub add_presets: &'static str,
    pub presets_hint: &'static str,
    pub game_action: &'static str,
    pub pick_action: &'static str,
    pub name_btn: &'static str,
    pub button_name: &'static str,
    pub name_hint: &'static str,
    pub auto_empty: &'static str,
    pub mouse_mode: &'static str,
    pub mode_word: &'static str,
    pub exe_filter: &'static str,
    pub open_folder: &'static str,
    pub special_key: &'static str,
    pub normal_scroll: &'static str,
    pub hotkey: &'static str,
    pub hotkey_hint: &'static str,
    pub hotkey_none: &'static str,
    pub hotkey_bad: &'static str,
    pub set_key: &'static str,
    pub profile_dpi: &'static str,
    pub profile_dpi_hint: &'static str,
    pub dpi_keep: &'static str,
    pub preset_kept: &'static str,
    pub favorite: &'static str,
    pub favorite_hint: &'static str,
    pub side_button: &'static str,
    pub side_button_hint: &'static str,
    pub side_picker: &'static str,
    pub side_favorites: &'static str,
    pub side_next: &'static str,
    pub picker_title: &'static str,
    /// Fare tuslarinin adlari, BUTTON_NUMBERS sirasiyla
    pub buttons: [&'static str; 18],
    /// Hazir profillerdeki eylem adlari: (Ingilizce ad, bu dildeki ad). Ingilizcede bos.
    pub actions: &'static [(&'static str, &'static str)],
}

/// T::buttons'taki adlarin sirasi (fare tus numaralari)
const BUTTON_NUMBERS: [u32; 18] = [3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 21, 22, 23, 24, 19];

impl Lang {
    /// Secim listesindeki sira
    pub const ALL: [Lang; 6] = [Lang::Tr, Lang::En, Lang::De, Lang::Es, Lang::Zh, Lang::Ja];

    pub fn t(self) -> &'static T {
        match self {
            Lang::Tr => &tr::TR,
            Lang::En => &en::EN,
            Lang::De => &de::DE,
            Lang::Es => &es::ES,
            Lang::Zh => &zh::ZH,
            Lang::Ja => &ja::JA,
        }
    }

    /// ISO kodu (yardim sayfasinda da kullanilir)
    pub fn code(self) -> &'static str {
        match self {
            Lang::Tr => "tr",
            Lang::En => "en",
            Lang::De => "de",
            Lang::Es => "es",
            Lang::Zh => "zh",
            Lang::Ja => "ja",
        }
    }

    /// Dilin kendi dilindeki adi (secim listesi)
    pub fn native(self) -> &'static str {
        match self {
            Lang::Tr => "Türkçe",
            Lang::En => "English",
            Lang::De => "Deutsch",
            Lang::Es => "Español",
            Lang::Zh => "简体中文",
            Lang::Ja => "日本語",
        }
    }

    /// Ilk profilin adi (yeni kurulumda)
    pub fn default_profile(self) -> &'static str {
        match self {
            Lang::Tr => "Varsayılan",
            Lang::En => "Default",
            Lang::De => "Standard",
            Lang::Es => "Predeterminado",
            Lang::Zh => "默认",
            Lang::Ja => "デフォルト",
        }
    }

    /// Ekranda gosterilecek profil adi: ilk profilin herhangi bir dildeki adi ("Varsayılan", "Default"...)
    /// secili dilde gosterilir. Dosya adi ve kurallar degismez; yalniz gorunen ad.
    pub fn profile_label(self, name: &str) -> &str {
        if Lang::ALL.iter().any(|l| l.default_profile() == name) {
            self.default_profile()
        } else if name == "Tarayıcı" {
            // hazir tarayici profilinin dosya adi Turkce kaldi (kurallar bu ada bagli); gorunen ad cevrilir
            match self {
                Lang::Tr => "Tarayıcı",
                Lang::En | Lang::De => "Browser",
                Lang::Es => "Navegador",
                Lang::Zh => "浏览器",
                Lang::Ja => "ブラウザー",
            }
        } else {
            name
        }
    }

    /// Fare tusu adi
    pub fn button(self, n: u32) -> &'static str {
        BUTTON_NUMBERS.iter().position(|&b| b == n).map_or("?", |i| self.t().buttons[i])
    }

    /// Hazir profil eyleminin bu dildeki adi (Ingilizce addan)
    pub fn action(self, en: &'static str) -> &'static str {
        self.t().actions.iter().find(|a| a.0 == en).map_or(en, |a| a.1)
    }
}

#[derive(Serialize, Deserialize, Default)]
struct UiSettings {
    lang: Option<Lang>,
}

fn path() -> std::path::PathBuf {
    crate::config::data_dir().join("ui.json")
}

/// Kayitli dil; yoksa Windows'un arayuz dili (desteklenmiyorsa Ingilizce).
pub fn load() -> Lang {
    let saved = std::fs::read_to_string(path()).ok().and_then(|t| serde_json::from_str::<UiSettings>(&t).ok()).and_then(|s| s.lang);
    saved.unwrap_or_else(|| {
        let lang_id = unsafe { windows_sys::Win32::Globalization::GetUserDefaultUILanguage() };
        match lang_id & 0x3FF {
            0x1F => Lang::Tr,
            0x07 => Lang::De,
            0x0A => Lang::Es,
            0x04 => Lang::Zh,
            0x11 => Lang::Ja,
            _ => Lang::En,
        }
    })
}

pub fn save(lang: Lang) {
    if let Ok(t) = serde_json::to_string(&UiSettings { lang: Some(lang) }) {
        let _ = std::fs::write(path(), t);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_profile_shown_in_ui_language() {
        assert_eq!(Lang::En.profile_label("Varsayılan"), "Default");
        assert_eq!(Lang::Tr.profile_label("Default"), "Varsayılan");
        assert_eq!(Lang::En.profile_label("Oyun"), "Oyun");
        assert_eq!(Lang::En.profile_label("Tarayıcı"), "Browser");
    }

    #[test]
    fn every_language_is_complete() {
        for l in Lang::ALL {
            let t = l.t();
            for n in BUTTON_NUMBERS {
                assert!(!l.button(n).is_empty() && l.button(n) != "?", "{l:?}: tus {n}");
            }
            assert_eq!(t.delete_question.matches("{}").count(), 1, "{l:?}: delete_question");
            assert!(!t.window_title.is_empty());
            let json = serde_json::to_string(&l).unwrap();
            assert_eq!(json, format!("\"{}\"", l.code()));
        }
        assert_ne!(Lang::Tr.button(6), Lang::En.button(6));
    }
}
