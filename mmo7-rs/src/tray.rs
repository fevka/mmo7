//! Surucu modu: sistem tepsisi simgesi + arka planda fare surucusu.

use crate::{config, driver, sys};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use tray_icon::menu::{CheckMenuItem, Menu, MenuEvent, MenuItem, PredefinedMenuItem};
use tray_icon::{Icon, TrayIconBuilder, TrayIconEvent};
use windows_sys::Win32::System::Threading::GetCurrentThreadId;
use windows_sys::Win32::UI::WindowsAndMessaging::*;

pub fn run() -> Result<(), String> {
    let stop = Arc::new(AtomicBool::new(false));
    let tooltip = Arc::new(Mutex::new(String::from("MMO 7: baslatiliyor")));
    let main_thread = unsafe { GetCurrentThreadId() };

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
    let settings = MenuItem::new(t.tray_settings, true, None);
    let autostart = CheckMenuItem::new(t.tray_autostart, true, sys::autostart_enabled(), None);
    let quit = MenuItem::new(t.tray_exit, true, None);
    let menu = Menu::new();
    menu.append_items(&[&settings, &autostart, &PredefinedMenuItem::separator(), &quit]).map_err(|e| e.to_string())?;
    let (rgba, w, h) = sys::icon_rgba();
    let tray = TrayIconBuilder::new()
        .with_menu(Box::new(menu))
        .with_tooltip("MMO 7")
        .with_icon(Icon::from_rgba(rgba, w, h).map_err(|e| e.to_string())?)
        .build()
        .map_err(|e| e.to_string())?;

    unsafe {
        let mut msg: MSG = std::mem::zeroed();
        while GetMessageW(&mut msg, std::ptr::null_mut(), 0, 0) > 0 {
            TranslateMessage(&msg);
            DispatchMessageW(&msg);
            if msg.hwnd.is_null() && msg.message == WM_APP {
                let _ = tray.set_tooltip(Some(tooltip.lock().unwrap().clone()));
            }
            while let Ok(e) = MenuEvent::receiver().try_recv() {
                if e.id == settings.id() {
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
