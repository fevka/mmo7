//! MMO 7: Mad Catz M.M.O.7 icin surucusuz tus yonetimi.
//!
//! mmo7.exe          -> surucu (sistem tepsisinde calisir); zaten calisiyorsa ayar penceresini acar
//! mmo7.exe --ayar   -> ayar penceresi
#![cfg_attr(not(test), windows_subsystem = "windows")]

mod auto;
mod config;
mod driver;
mod gui;
mod i18n;
mod input;
mod macros;
mod installer;
mod pr0;
mod presets;
mod profiles;
mod shared;
mod sys;
mod tray;
mod usb;

fn main() {
    let _ = std::fs::create_dir_all(config::data_dir());
    let args: Vec<String> = std::env::args().collect();
    if args.get(1).map(String::as_str) == Some("--kur") {
        // yonetici olarak ayar penceresinden cagrilir: WinUSB kurulumu
        let r = installer::install();
        driver::log(&format!("kurulum: {r:?}"));
        std::process::exit(if r.is_ok() { 0 } else { 2 });
    }
    if args.get(1).map(String::as_str) == Some("--kaldir-surucu") {
        // yonetici olarak ayarlardan ya da kaldir.exe'den: fare Windows'un normal fare surucusune doner
        let r = installer::uninstall();
        driver::log(&format!("WinUSB kaldirma: {r:?}"));
        std::process::exit(if r.is_ok() { 0 } else { 2 });
    }
    if let Some(user) = args.get(1).and_then(|a| match a.as_str() {
        "--baslangic-ac" => args.get(2).map(|u| Some(u.as_str())),
        "--baslangic-kapat" => Some(None),
        _ => None,
    }) {
        // yonetici olarak ayarlardan cagrilir: acilista baslatma gorevi (user: gorevin kurulacagi DOMAIN\kullanici)
        let r = sys::write_autostart_task(user);
        driver::log(&format!("acilista baslatma ({user:?}): {r:?}"));
        std::process::exit(if r.is_ok() { 0 } else { 2 });
    }
    if args.iter().any(|a| a == "--profil-sec") {
        // sag yan tus: kucuk profil secme penceresi
        if let Err(e) = gui::run_picker() {
            driver::log(&format!("profil secme penceresi: {e}"));
        }
        return;
    }
    let result = if args.iter().any(|a| a == "--tepsi") {
        // acilis gorevi ve kurulum: yalniz surucu + tepsi simgesi
        match sys::take_driver_lock() {
            Some(_lock) => tray::run(),
            None => Ok(()), // zaten calisiyor
        }
    } else {
        // cift tik, kisayol ya da tepsideki Ayarlar: surucu calismiyorsa arka planda baslat, ayarlari ac
        if !sys::driver_running() {
            sys::start_driver();
        }
        gui::run()
    };
    if let Err(e) = result {
        driver::log(&format!("hata: {e}"));
    }
}
