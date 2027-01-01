//! Surucu modu: sistem tepsisi simgesi + arka planda fare surucusu.
//! Sag tik menusu: Profiller (etkin olan isaretli, tiklayinca gecilir), Profil yukle, Otomatik profil,
//! Ayarlar, acilista baslat, Cikis. Otomatik profil acikken ondeki programa gore profil/mod secilir.

use crate::profiles::Profiles;
use crate::{config, driver, sys};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use tray_icon::menu::{CheckMenuItem, Menu, MenuEvent, MenuItem, PredefinedMenuItem, Submenu};
use tray_icon::{Icon, TrayIconBuilder, TrayIconEvent};
use windows_sys::Win32::System::Threading::GetCurrentThreadId;
use windows_sys::Win32::UI::WindowsAndMessaging::*;

/// Profiller alt menusu. Profiller ayar penceresinden de degisebilir: zamanlayici ile yenilenir.
struct ProfileMenu {
    sub: Submenu,
    items: Vec<(CheckMenuItem, String)>,
    shown: (Vec<String>, String), // menude gorunen liste ve etkin profil
}

impl ProfileMenu {
    fn refresh(&mut self, p: &Profiles) {
        let now = (p.list(), p.active());
        if now == self.shown {
            return;
        }
        for (item, _) in self.items.drain(..) {
            let _ = self.sub.remove(&item);
        }
        // klasor ogesi listenin sonunda kalsin: profilleri onun onune ekle
        for (i, name) in now.0.iter().enumerate() {
            let item = CheckMenuItem::new(crate::i18n::load().profile_label(name), true, name.eq_ignore_ascii_case(&now.1), None);
            let _ = self.sub.insert(&item, i);
            self.items.push((item, name.clone()));
        }
        self.shown = now;
    }

    /// Tiklanan oge bir profilse adi.
    fn clicked(&self, id: &tray_icon::menu::MenuId) -> Option<String> {
        self.items.iter().find(|(i, _)| i.id() == id).map(|(_, n)| n.clone())
    }
}

/// Ondeki program degisince kurallara gore profil (ve mod) secer.
struct AutoSwitch {
    rules: crate::auto::AutoProfiles,
    last_exe: String,
    /// son gecis profil acilamadigi icin basarisiz oldu: bir sure sonra ayni program icin yeniden dene
    failed: Option<std::time::Instant>,
    /// loga yazilmis son acilamayan profil: her denemede tekrar yazilmasin
    warned: String,
}

impl AutoSwitch {
    fn tick(&mut self, p: &Profiles) {
        let rules = crate::auto::AutoProfiles::load();
        if rules != self.rules {
            self.rules = rules;
            self.last_exe.clear(); // kurallar degisti: ondeki program icin yeniden karar ver
        }
        let Some(exe) = crate::auto::foreground_exe() else { return };
        // ayar penceresi one gelince profil degismesin (o programin profili duzenleniyor olabilir)
        let retry = self.failed.is_some_and(|t| t.elapsed() >= std::time::Duration::from_secs(5));
        if (exe.eq_ignore_ascii_case(&self.last_exe) && !retry) || exe.eq_ignore_ascii_case("mmo7.exe") {
            return;
        }
        self.last_exe = exe.clone();
        self.failed = None;
        let Some((profile, mode)) = self.rules.target(&exe) else { return };
        if !profile.eq_ignore_ascii_case(&p.active()) {
            match p.activate(&profile) {
                Ok(_) => {
                    self.warned.clear();
                    driver::log(&format!("otomatik profil: {exe} -> {profile}"));
                    driver::switch_profile(mode); // surucu yeni profili ve modu ayni raporda uygular
                    return;
                }
                Err(e) => {
                    // eski profilde mod zorlanmasin; 5 sn sonra yeniden denenir
                    if !self.warned.eq_ignore_ascii_case(&profile) {
                        driver::log(&format!("otomatik profil {profile} acilamadi: {e}"));
                        self.warned = profile.clone();
                    }
                    self.failed = Some(std::time::Instant::now());
                    return;
                }
            }
        }
        driver::force_mode(mode);
    }
}

/// Profil kisayollarini kaydeder (RegisterHotKey, bu is parcacigina WM_HOTKEY gelir). Donus: kimlik-1 -> profil.
fn register_hotkeys(map: &std::collections::BTreeMap<String, String>, old: &[String]) -> Vec<String> {
    let mut ids = vec![];
    unsafe {
        use windows_sys::Win32::UI::Input::KeyboardAndMouse::{RegisterHotKey, UnregisterHotKey};
        for i in 0..old.len() {
            UnregisterHotKey(std::ptr::null_mut(), i as i32 + 1);
        }
        for (profile, combo) in map {
            match crate::auto::hotkey_parts(combo) {
                Some((mods, vk)) if RegisterHotKey(std::ptr::null_mut(), ids.len() as i32 + 1, mods, vk) != 0 => ids.push(profile.clone()),
                _ => driver::log(&format!("profil kisayolu kaydedilemedi ({profile}: {combo}); baska program kullaniyor olabilir")),
            }
        }
    }
    ids
}

pub fn run() -> Result<(), String> {
    let stop = Arc::new(AtomicBool::new(false));
    let tooltip = Arc::new(Mutex::new(String::from("MMO 7: baslatiliyor")));
    let main_thread = unsafe { GetCurrentThreadId() };
    let profiles = Profiles::standard();
    crate::presets::seed(&profiles);
    profiles.list(); // ilk calismada mevcut ayardan "Varsayilan" profili olussun

    let worker = {
        let (stop, tooltip) = (stop.clone(), tooltip.clone());
        std::thread::spawn(move || {
            driver::run(config::config_path(), stop, |s| {
                *tooltip.lock().unwrap() = match s {
                    driver::Status::Running { name, .. } => format!("MMO 7: {name}"),
                    driver::Status::Waiting(e) => format!("MMO 7: {e}"),
                };
                // ana is parcacigina "ipucunu guncelle" mesaji
                unsafe { PostThreadMessageW(main_thread, WM_APP, 0, 0) };
            })
        })
    };

    let t = crate::i18n::load().t();
    let mut pm = ProfileMenu { sub: Submenu::new(t.tray_profiles, true), items: vec![], shown: (vec![], String::new()) };
    let folder = MenuItem::new(format!("{}…", t.open_folder), true, None);
    pm.sub.append_items(&[&PredefinedMenuItem::separator(), &folder]).map_err(|e| e.to_string())?;
    pm.refresh(&profiles);
    let load = MenuItem::new(t.tray_load_profile, true, None);
    let mut auto = AutoSwitch { rules: crate::auto::AutoProfiles::load(), last_exe: String::new(), failed: None, warned: String::new() };
    let auto_item = CheckMenuItem::new(t.tray_auto, true, auto.rules.enabled, None);
    let mut hotkeys = (auto.rules.hotkeys.clone(), register_hotkeys(&auto.rules.hotkeys, &[]));
    let settings = MenuItem::new(t.tray_settings, true, None);
    let autostart = CheckMenuItem::new(t.tray_autostart, true, sys::autostart_enabled(), None);
    let quit = MenuItem::new(t.tray_exit, true, None);
    let menu = Menu::new();
    menu.append_items(&[&pm.sub, &load, &auto_item, &PredefinedMenuItem::separator(), &settings, &autostart, &PredefinedMenuItem::separator(), &quit])
        .map_err(|e| e.to_string())?;
    let (rgba, w, h) = sys::icon_rgba();
    let icon = Icon::from_rgba(rgba, w, h).map_err(|e| e.to_string())?;
    // oturum acilirken gorev cubugu henuz olmayabilir: simge eklenemezse surucu durmasin, zamanlayici yine dener
    let add_icon = || {
        if unsafe { FindWindowW(crate::sys::wide("Shell_TrayWnd").as_ptr(), std::ptr::null()) }.is_null() {
            return None;
        }
        TrayIconBuilder::new()
            .with_menu(Box::new(menu.clone()))
            .with_tooltip(tooltip.lock().unwrap().as_str())
            .with_icon(icon.clone())
            .build()
            .map_err(|e| driver::log(&format!("tepsi simgesi eklenemedi, yeniden denenecek: {e}")))
            .ok()
    };

    unsafe {
        let mut tray = add_icon();
        SetTimer(std::ptr::null_mut(), 0, 500, None); // otomatik profil ve profil menusu
        let mut msg: MSG = std::mem::zeroed();
        while GetMessageW(&mut msg, std::ptr::null_mut(), 0, 0) > 0 {
            TranslateMessage(&msg);
            DispatchMessageW(&msg);
            if msg.hwnd.is_null() && msg.message == WM_APP {
                if let Some(tray) = &tray {
                    let _ = tray.set_tooltip(Some(tooltip.lock().unwrap().clone()));
                }
            }
            if msg.hwnd.is_null() && msg.message == WM_TIMER {
                if tray.is_none() {
                    tray = add_icon();
                }
                auto.tick(&profiles);
                auto_item.set_checked(auto.rules.enabled);
                pm.refresh(&profiles);
                if auto.rules.hotkeys != hotkeys.0 {
                    hotkeys = (auto.rules.hotkeys.clone(), register_hotkeys(&auto.rules.hotkeys, &hotkeys.1));
                }
            }
            if msg.hwnd.is_null() && msg.message == WM_HOTKEY {
                if let Some(name) = (msg.wParam as usize).checked_sub(1).and_then(|i| hotkeys.1.get(i)) {
                    match profiles.activate(name) {
                        Ok(_) => {
                            driver::log(&format!("kisayolla profil: {name}"));
                            driver::reload_config();
                        }
                        Err(err) => driver::log(&format!("profil degistirilemedi ({name}): {err}")),
                    }
                    pm.shown.1.clear();
                    pm.refresh(&profiles);
                }
            }
            while let Ok(e) = MenuEvent::receiver().try_recv() {
                if let Some(name) = pm.clicked(&e.id) {
                    match profiles.activate(&name) {
                        Ok(_) => driver::reload_config(),
                        Err(err) => driver::log(&format!("profil degistirilemedi ({name}): {err}")),
                    }
                    pm.shown.1.clear(); // tiklama isareti kendiliginden degisti: menuyu yeniden kur
                    pm.refresh(&profiles);
                } else if e.id == load.id() {
                    let file = rfd::FileDialog::new().add_filter(t.tray_profiles, &["pr0", "json"]).pick_file();
                    if let Some(file) = file {
                        match profiles.import(&file).and_then(|n| profiles.activate(&n).map(|_| n)) {
                            Ok(n) => {
                                driver::log(&format!("profil yuklendi: {n}"));
                                driver::reload_config();
                            }
                            Err(err) => driver::log(&format!("profil yuklenemedi ({}): {err}", file.display())),
                        }
                        pm.refresh(&profiles);
                    }
                } else if e.id == folder.id() {
                    sys::open(&profiles.dir());
                } else if e.id == auto_item.id() {
                    let mut rules = crate::auto::AutoProfiles::load();
                    rules.enabled = auto_item.is_checked();
                    if let Err(err) = rules.save() {
                        driver::log(&format!("otomatik profil ayari yazilamadi: {err}"));
                    }
                    if !rules.enabled {
                        driver::force_mode(None);
                    }
                } else if e.id == settings.id() {
                    sys::spawn_self(Some("--ayar"));
                } else if e.id == autostart.id() {
                    if let Err(err) = sys::set_autostart(autostart.is_checked()) {
                        driver::log(&err);
                    }
                    autostart.set_checked(sys::autostart_enabled());
                } else if e.id == quit.id() {
                    PostQuitMessage(0);
                }
            }
            while let Ok(e) = TrayIconEvent::receiver().try_recv() {
                if matches!(e, TrayIconEvent::DoubleClick { .. }) {
                    sys::spawn_self(Some("--ayar"));
                }
            }
        }
    }
    stop.store(true, Ordering::Relaxed);
    let _ = worker.join(); // basili tuslari birakip fareyi kapatsin
    Ok(())
}
