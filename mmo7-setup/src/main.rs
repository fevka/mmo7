//! MMO 7 kurulumu: mmo7.exe'yi Program Files\MMO7'ye kurar, Baslat menusu kisayolu ekler, masaustu kisayolunu
//! ve Windows acilisinda baslatmayi sorar, Uygulamalar listesine kaldirma kaydi yazar.
//! Program Files\MMO7\kaldir.exe (ya da `--kaldir`) kaldirir. Manifest yonetici izni ister.
//! Pencere programin kendi gorunumunde (koyu tema, camgobegi vurgu) egui ile cizilir.
#![windows_subsystem = "windows"]

use eframe::egui::{self, pos2, vec2, Align, Align2, Color32, CursorIcon, FontFamily, FontId, Id, Layout, Rect, Response, Rounding, Sense, Stroke, Ui};
mod lang;

use lang::t;
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use windows_sys::Win32::System::Registry::*;
use windows_sys::Win32::UI::WindowsAndMessaging::*;

const APP: &[u8] = include_bytes!("../../mmo7-rs/target/release/mmo7.exe");
const LOGO: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/logo_128.png"));
const TITLE: &str = "MMO 7 Kurulum";
const UNINSTALL_KEY: &str = r"Software\Microsoft\Windows\CurrentVersion\Uninstall\MMO7";
const TASK_NAME: &str = "MMO7";
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

// programin renkleri (mmo7-rs/src/gui.rs)
const BG: Color32 = Color32::from_rgb(0x12, 0x12, 0x12);
const BAR: Color32 = Color32::from_rgb(0x0d, 0x0d, 0x0d);
const CARD: Color32 = Color32::from_rgb(0x22, 0x22, 0x22);
const CARD_HOVER: Color32 = Color32::from_rgb(0x2a, 0x2a, 0x2a);
const BORDER: Color32 = Color32::from_rgb(0x33, 0x33, 0x33);
const TEXT: Color32 = Color32::from_rgb(0xe0, 0xe0, 0xe0);
const MUTED: Color32 = Color32::from_rgb(0x99, 0x99, 0x99);
const PRIMARY: Color32 = Color32::from_rgb(0x00, 0xd2, 0xff);
const ACCENT: Color32 = Color32::from_rgb(0x00, 0xb8, 0xe6);
const DANGER: Color32 = Color32::from_rgb(0xff, 0x44, 0x44);

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

/// Pencere acilamazsa (ornegin OpenGL yok) hata yine gosterilsin.
fn message(text: &str, flags: u32) -> i32 {
    unsafe { MessageBoxW(std::ptr::null_mut(), wide(text).as_ptr(), wide(t().window_title).as_ptr(), flags) }
}

/// Yonetici olarak calistirilan araclar ortam degiskeninden degil, Windows'tan alinan System32 yolundan.
fn system_dir() -> PathBuf {
    use windows_sys::Win32::System::SystemInformation::GetSystemDirectoryW;
    let mut buf = [0u16; 260];
    let n = unsafe { GetSystemDirectoryW(buf.as_mut_ptr(), buf.len() as u32) } as usize;
    PathBuf::from(String::from_utf16_lossy(&buf[..n.min(buf.len())]))
}

fn system32(exe: &str) -> PathBuf {
    system_dir().join(exe)
}

/// Program Files (Windows'un bilinen klasoru; ortam degiskeni degil) + MMO7.
fn install_dir() -> Result<PathBuf, String> {
    use windows_sys::Win32::System::Com::CoTaskMemFree;
    use windows_sys::Win32::UI::Shell::{FOLDERID_ProgramFiles, SHGetKnownFolderPath};
    unsafe {
        let mut p = std::ptr::null_mut();
        if SHGetKnownFolderPath(&FOLDERID_ProgramFiles, 0, std::ptr::null_mut(), &mut p) != 0 {
            return Err(t().e_no_pf.into());
        }
        let len = (0..).take_while(|&i| *p.add(i) != 0).count();
        let s = String::from_utf16_lossy(std::slice::from_raw_parts(p, len));
        CoTaskMemFree(p as *const _);
        Ok(PathBuf::from(s).join("MMO7"))
    }
}

/// PowerShell tek tirnakli dizgesi: ' ve PowerShell'in tek tirnak saydigi U+2018..U+201B iki kez yazilir.
fn ps_quote(s: &str) -> String {
    let mut out = String::from("'");
    for c in s.chars() {
        if matches!(c, '\'' | '\u{2018}'..='\u{201B}') {
            out.push(c);
        }
        out.push(c);
    }
    out + "'"
}

fn powershell(script: &str) -> bool {
    Command::new(system32(r"WindowsPowerShell\v1.0\powershell.exe"))
        .args(["-NoProfile", "-NonInteractive", "-ExecutionPolicy", "Bypass", "-Command", script])
        .current_dir(system_dir())
        .creation_flags(CREATE_NO_WINDOW)
        .status()
        .map(|s| s.success())
        .unwrap_or(false)
}

/// Kisayollar tum kullanicilar icin: Baslat menusu ve ortak masaustu (kurulum makine geneli).
fn shortcut_script(action: &str, target: &Path, desktop: bool) -> String {
    let folders = if desktop { "@('CommonPrograms','CommonDesktopDirectory')" } else { "@('CommonPrograms')" };
    let body = match action {
        "create" => format!(
            "$s=(New-Object -ComObject WScript.Shell).CreateShortcut($p); $s.TargetPath={t}; $s.WorkingDirectory={d}; $s.Save()",
            t = ps_quote(&target.display().to_string()),
            d = ps_quote(&target.parent().unwrap_or(target).display().to_string())
        ),
        _ => "Remove-Item -LiteralPath $p -ErrorAction SilentlyContinue".into(),
    };
    format!("$ErrorActionPreference='Stop'; foreach($f in {folders}){{ $p=Join-Path ([Environment]::GetFolderPath($f)) 'MMO 7.lnk'; {body} }}")
}

fn quiet(exe: PathBuf, args: &[&str]) -> bool {
    Command::new(exe).args(args).current_dir(system_dir()).creation_flags(CREATE_NO_WINDOW).status().map(|s| s.success()).unwrap_or(false)
}

/// Calisan surucu dosyayi kilitler: kurulum ve kaldirmadan once kapatilir.
fn stop_app() {
    quiet(system32("taskkill.exe"), &["/F", "/IM", "mmo7.exe"]);
    std::thread::sleep(std::time::Duration::from_millis(500));
}

fn run_app(exe: &Path, args: &[&str]) -> bool {
    Command::new(exe).args(args).current_dir(system_dir()).creation_flags(CREATE_NO_WINDOW).status().map(|s| s.success()).unwrap_or(false)
}

fn write_uninstall_entry(dir: &Path) -> Result<(), String> {
    let set = |key: HKEY, name: &str, value: &str| {
        let v = wide(value);
        unsafe { RegSetValueExW(key, wide(name).as_ptr(), 0, REG_SZ, v.as_ptr() as *const u8, (v.len() * 2) as u32) == 0 }
    };
    let set_dword = |key: HKEY, name: &str, value: u32| unsafe {
        RegSetValueExW(key, wide(name).as_ptr(), 0, REG_DWORD, &value as *const u32 as *const u8, 4) == 0
    };
    unsafe {
        let mut key: HKEY = std::ptr::null_mut();
        let r = RegCreateKeyExW(HKEY_LOCAL_MACHINE, wide(UNINSTALL_KEY).as_ptr(), 0, std::ptr::null(), 0, KEY_SET_VALUE, std::ptr::null(), &mut key, std::ptr::null_mut());
        if r != 0 {
            return Err(format!("{} ({r})", t().e_reg));
        }
        let ok = set(key, "DisplayName", "MMO 7")
            & set(key, "DisplayVersion", env!("CARGO_PKG_VERSION"))
            & set(key, "DisplayIcon", &dir.join("mmo7.exe").display().to_string())
            & set(key, "InstallLocation", &dir.display().to_string())
            & set(key, "UninstallString", &format!("\"{}\"", dir.join("kaldir.exe").display()))
            & set(key, "Publisher", "MMO 7")
            & set_dword(key, "EstimatedSize", (APP.len() as u32 * 2) / 1024)
            & set_dword(key, "NoModify", 1)
            & set_dword(key, "NoRepair", 1);
        RegCloseKey(key);
        if !ok {
            return Err(t().e_reg_partial.into());
        }
    }
    Ok(())
}

fn same_path(a: &Path, b: &Path) -> bool {
    a.display().to_string().eq_ignore_ascii_case(&b.display().to_string())
}

/// Kurulum/kaldirma yarida kalirsa: imleci program oynatir, kapali kalmasin.
fn start_driver(exe: &Path) {
    let _ = Command::new(exe).arg("--tepsi").current_dir(system_dir()).spawn();
}

/// kaldir.exe (bu exe'nin kopyasi) ve Uygulamalar listesi kaydi.
fn write_uninstaller(dir: &Path) -> Result<(), String> {
    let me = std::env::current_exe().map_err(|e| e.to_string())?;
    let uninstaller = dir.join("kaldir.exe");
    if !same_path(&me, &uninstaller) {
        std::fs::copy(&me, &uninstaller).map_err(|e| format!("{}: {e}", t().e_write_uninst))?;
    }
    write_uninstall_entry(dir)
}

/// Kurulum (arka plan isparcaciginda). Donus: bitis ekraninda gosterilecek notlar.
/// `step(oran, yazi)`: ilerleme cubugu icin, adimin basinda cagrilir.
fn install(dir: &Path, desktop: bool, autostart: bool, driver: bool, step: &dyn Fn(f32, &str)) -> Result<Vec<String>, String> {
    step(0.05, t().s_folder);
    std::fs::create_dir_all(dir).map_err(|e| format!("{}: {e}", t().e_mkdir))?;
    let exe = dir.join("mmo7.exe");
    // once yanina yaz: yazma basarisiz olursa calisan surucu kapatilmamis ve eski exe bozulmamis olur
    let new = dir.join("mmo7.exe.new");
    step(0.15, t().s_copy);
    std::fs::write(&new, APP).map_err(|e| format!("{}: {e}", t().e_write_app))?;
    let had_old = exe.exists();
    step(0.35, t().s_stop);
    stop_app();
    if let Err(e) = std::fs::rename(&new, &exe) {
        let _ = std::fs::remove_file(&new);
        if had_old {
            start_driver(&exe);
        }
        return Err(format!("{}: {e}", t().e_replace_app));
    }
    step(0.5, t().s_uninstaller);
    if let Err(e) = write_uninstaller(dir) {
        start_driver(&exe);
        return Err(e);
    }

    let mut notes = vec![];
    step(0.62, t().s_shortcuts);
    powershell(&shortcut_script("remove", &exe, true)); // onceki kurulumdan kalan masaustu kisayolu
    if !powershell(&shortcut_script("create", &exe, desktop)) {
        notes.push(t().n_shortcut.to_string());
    }
    // gorev her zaman yeni yola yazilir ya da silinir: eski (ornegin Masaustu'ndeki) exe'yi baslatmasin
    // shortcut: kullanici adi yonetici surecinden okunur; UAC'ye baska bir yonetici hesabi girilirse gorev o hesaba kurulur
    let user = format!("{}\\{}", std::env::var("USERDOMAIN").unwrap_or_default(), std::env::var("USERNAME").unwrap_or_default());
    step(0.8, t().s_autostart);
    if autostart {
        if !run_app(&exe, &["--baslangic-ac", &user]) {
            notes.push(t().n_autostart.to_string());
        }
    } else {
        quiet(system32("schtasks.exe"), &["/Delete", "/TN", TASK_NAME, "/F"]); // gorev yoksa hata verir, onemsiz
    }

    if driver {
        step(0.86, t().s_driver);
        if !run_app(&exe, &["--kur"]) {
            notes.push(t().n_driver.to_string());
        }
    }

    step(0.94, t().s_launch);
    if Command::new(&exe).arg("--tepsi").current_dir(dir).spawn().is_ok() {
        notes.insert(0, t().n_started.to_string());
    } else {
        notes.insert(0, t().n_not_started.to_string());
    }
    Ok(notes)
}

/// Kaldirma (arka planda). Klasor bu surec kapandiktan sonra silinir: bkz. remove_dir_after_exit.
fn uninstall(dir: &Path, step: &dyn Fn(f32, &str)) -> Result<Vec<String>, String> {
    let exe = dir.join("mmo7.exe");
    step(0.1, t().s_stop);
    stop_app();
    let notes = vec![t().n_kept.to_string()];
    // program olmadan WinUSB'deki fare hareket etmez: once Windows'un normal fare surucusune dondur
    step(0.25, t().s_mouse_back);
    if !exe.exists() {
        // ornegin antivirus sildi: fareyi geri dondurecek program bu exe'nin icinde
        std::fs::create_dir_all(dir).and_then(|_| std::fs::write(&exe, APP)).map_err(|e| format!("{}: {e}", t().e_write_app))?;
    }
    if !run_app(&exe, &["--kaldir-surucu"]) {
        // fare WinUSB'de kaldi: program silinirse imlec hic hareket etmez. Kaldirmayi durdur, programi geri baslat.
        start_driver(&exe);
        return Err(t().e_mouse_stuck.to_string());
    }
    step(0.45, t().s_task);
    quiet(system32("schtasks.exe"), &["/Delete", "/TN", TASK_NAME, "/F"]);
    step(0.6, t().s_del_shortcuts);
    powershell(&shortcut_script("remove", &exe, true));
    step(0.85, t().s_files);
    let _ = std::fs::remove_file(&exe);
    let _ = std::fs::remove_file(dir.join("mmo7.exe.new"));
    unsafe { RegDeleteKeyW(HKEY_LOCAL_MACHINE, wide(UNINSTALL_KEY).as_ptr()) };
    Ok(notes)
}

/// kaldir.exe calisirken silinemez: bu surec kapandiktan sonra klasoru cmd siler (son adim).
fn remove_dir_after_exit(dir: &Path) {
    let _ = Command::new(system32("cmd.exe"))
        .raw_arg(format!("/c \"\"{}\" -n 3 127.0.0.1 >nul & rmdir /s /q \"{}\"\"", system32("PING.EXE").display(), dir.display()))
        .current_dir(system_dir())
        .creation_flags(CREATE_NO_WINDOW)
        .spawn();
}

// ---------- pencere ----------

/// Arka plandaki isin durumu: ilerleme orani, o anki adim, bitince sonuc.
#[derive(Default)]
struct Progress {
    frac: f32,
    step: String,
    result: Option<Result<Vec<String>, String>>,
}

type Job = Arc<Mutex<Progress>>;

enum Page {
    Ask,
    Working(Job),
    Done(Vec<String>),
    Failed(String),
}

struct Setup {
    removing: bool,
    dir: PathBuf,
    desktop: bool,
    autostart: bool,
    driver: bool,
    page: Page,
    logo: Option<egui::TextureHandle>,
    removed: Arc<AtomicBool>, // kaldirma bitti: pencere kapaninca klasor silinsin
    shown: f32,               // cubugun ekrandaki dolulugu: gercek orana yumusakca yetisir
}

fn load_fonts(ctx: &egui::Context) {
    let mut fonts = egui::FontDefinitions::default();
    let dir = system_dir().parent().map(|w| w.join("Fonts")).unwrap_or_default();
    let mut add = |name: &str, file: &str, fam: FontFamily| {
        if let Ok(bytes) = std::fs::read(dir.join(file)) {
            fonts.font_data.insert(name.into(), egui::FontData::from_owned(bytes));
            fonts.families.entry(fam).or_default().insert(0, name.into());
        }
    };
    add("segoe", "segoeui.ttf", FontFamily::Proportional);
    add("consolas", "consola.ttf", FontFamily::Monospace);
    add("segoe-sb", "seguisb.ttf", FontFamily::Name("bold".into()));
    // Cince/Japonca harfler Segoe'de yok: Windows'un yazi tipi sona yedek olarak eklenir (programdaki gibi)
    if let Some(cjk) = t().cjk {
        let (name, file, dy) = if cjk == lang::Cjk::Ja { ("yugothic", "YuGothM.ttc", 0.2) } else { ("yahei", "msyh.ttc", 0.0) };
        if let Ok(bytes) = std::fs::read(dir.join(file)) {
            fonts.font_data.insert(name.into(), egui::FontData::from_owned(bytes).tweak(egui::FontTweak { y_offset_factor: dy, ..Default::default() }));
            for fam in [FontFamily::Proportional, FontFamily::Monospace] {
                fonts.families.entry(fam).or_default().push(name.into());
            }
        }
    }
    let fallback = fonts.families[&FontFamily::Proportional].clone();
    fonts.families.entry(FontFamily::Name("bold".into())).or_default().extend(fallback);
    ctx.set_fonts(fonts);
}

fn bold(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name("bold".into()))
}

fn glow() -> Color32 {
    Color32::from_rgba_unmultiplied(0, 210, 255, 50)
}

/// programin .btn / .btn.primary dugmesi
fn button(ui: &mut Ui, text: &str, primary: bool) -> Response {
    let font = FontId::proportional(14.0);
    let w = ui.painter().layout_no_wrap(text.to_string(), font.clone(), TEXT).size().x;
    let (rect, resp) = ui.allocate_exact_size(vec2((w + 36.0).max(96.0), 36.0), Sense::click());
    let hov = resp.hovered();
    let (fill, fg) = if primary {
        (if hov { ACCENT } else { PRIMARY }, Color32::BLACK)
    } else {
        (if hov { Color32::from_rgb(0x44, 0x44, 0x44) } else { BORDER }, Color32::WHITE)
    };
    if hov && primary {
        ui.painter().add(egui::epaint::Shadow { offset: vec2(0.0, 0.0), blur: 14.0, spread: 0.0, color: glow() }.as_shape(rect, Rounding::same(4.0)));
    }
    ui.painter().rect_filled(rect, 4.0, fill);
    ui.painter().text(rect.center(), Align2::CENTER_CENTER, text, font, fg);
    resp.on_hover_cursor(CursorIcon::PointingHand)
}

/// Tum satir tiklanir: baslik, aciklama, sagda programin .toggle-switch'i.
fn option_row(ui: &mut Ui, title: &str, desc: &str, on: &mut bool) {
    // aciklama bazi dillerde iki satir: kart yuksekligi metne gore
    let w = ui.available_width();
    let g = ui.painter().layout(desc.to_string(), FontId::proportional(12.5), MUTED, w - 110.0);
    let (r, resp) = ui.allocate_exact_size(vec2(w, (48.0 + g.size().y).max(68.0)), Sense::click());
    if resp.clicked() {
        *on = !*on;
    }
    let hov = resp.hovered();
    let p = ui.painter();
    p.rect(r, 6.0, if hov { CARD_HOVER } else { CARD }, Stroke::new(1.0, if *on { PRIMARY.gamma_multiply(0.5) } else { BORDER }));
    p.text(pos2(r.left() + 18.0, r.top() + 22.0), Align2::LEFT_CENTER, title, bold(14.5), TEXT);
    p.galley(pos2(r.left() + 18.0, r.top() + 34.0), g, MUTED);
    let t = Rect::from_center_size(pos2(r.right() - 38.0, r.center().y), vec2(40.0, 20.0));
    p.rect_filled(t, 10.0, if *on { PRIMARY } else { Color32::from_rgb(0x44, 0x44, 0x44) });
    let x = if *on { t.right() - 10.0 } else { t.left() + 10.0 };
    p.circle_filled(pos2(x, t.center().y), 8.0, Color32::WHITE);
    resp.on_hover_cursor(CursorIcon::PointingHand);
}

/// Bitis/hata ekranindaki yuvarlak simge: tik ya da carpi.
fn status_icon(ui: &mut Ui, ok: bool) {
    let (r, _) = ui.allocate_exact_size(vec2(72.0, 72.0), Sense::hover());
    let c = r.center();
    let col = if ok { PRIMARY } else { DANGER };
    let p = ui.painter();
    p.add(egui::epaint::Shadow { offset: vec2(0.0, 0.0), blur: 24.0, spread: 0.0, color: col.gamma_multiply(0.25) }.as_shape(Rect::from_center_size(c, vec2(60.0, 60.0)), Rounding::same(30.0)));
    p.circle(c, 30.0, Color32::from_black_alpha(80), Stroke::new(2.5, col));
    let s = Stroke::new(3.5, col);
    if ok {
        p.line_segment([c + vec2(-13.0, 1.0), c + vec2(-4.0, 10.0)], s);
        p.line_segment([c + vec2(-4.0, 10.0), c + vec2(14.0, -9.0)], s);
    } else {
        p.line_segment([c + vec2(-10.0, -10.0), c + vec2(10.0, 10.0)], s);
        p.line_segment([c + vec2(10.0, -10.0), c + vec2(-10.0, 10.0)], s);
    }
}

/// Ilerleme cubugu: koyu ray, camgobegi dolu kisim, uzerinde kayan parlak serit (is surerken canli gorunsun).
fn progress_bar(ui: &mut Ui, frac: f32) {
    let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 10.0), Sense::hover());
    let p = ui.painter();
    p.rect_filled(r, 5.0, Color32::from_rgb(0x2c, 0x2c, 0x2c));
    let fill = Rect::from_min_max(r.min, pos2(r.left() + r.width() * frac.clamp(0.0, 1.0), r.bottom()));
    if fill.width() < 1.0 {
        return;
    }
    p.add(egui::epaint::Shadow { offset: vec2(0.0, 0.0), blur: 14.0, spread: 0.0, color: glow() }.as_shape(fill, Rounding::same(5.0)));
    p.rect_filled(fill, 5.0, PRIMARY);
    let t = ui.input(|i| i.time) as f32;
    let x = fill.left() + (t * 0.6).fract() * (fill.width() + 80.0) - 40.0;
    let sheen = Rect::from_min_max(pos2(x.max(fill.left()), fill.top()), pos2((x + 40.0).min(fill.right()), fill.bottom()));
    if sheen.width() > 0.0 {
        p.rect_filled(sheen, 5.0, Color32::from_white_alpha(70));
    }
}

impl Setup {
    fn new(ctx: &egui::Context, removing: bool, dir: PathBuf, removed: Arc<AtomicBool>) -> Self {
        load_fonts(ctx);
        let mut v = egui::Visuals::dark();
        v.panel_fill = BG;
        v.override_text_color = Some(TEXT);
        v.selection.bg_fill = PRIMARY;
        ctx.set_visuals(v);
        let logo = image::load_from_memory(LOGO).ok().map(|img| {
            let img = img.to_rgba8();
            let ci = egui::ColorImage::from_rgba_unmultiplied([img.width() as usize, img.height() as usize], img.as_raw());
            ctx.load_texture("logo", ci, egui::TextureOptions::LINEAR)
        });
        Setup { removing, dir, desktop: true, autostart: true, driver: true, page: Page::Ask, logo, removed, shown: 0.0 }
    }

    fn start(&mut self) {
        let job: Job = Arc::default();
        let (out, dir, removing, desktop, autostart, driver) = (job.clone(), self.dir.clone(), self.removing, self.desktop, self.autostart, self.driver);
        std::thread::spawn(move || {
            let step = |f: f32, t: &str| {
                let mut p = out.lock().unwrap();
                p.frac = f;
                p.step = t.to_string();
            };
            let r = if removing { uninstall(&dir, &step) } else { install(&dir, desktop, autostart, driver, &step) };
            let mut p = out.lock().unwrap();
            p.frac = 1.0;
            p.step = t().finished.into();
            p.result = Some(r);
        });
        self.shown = 0.0;
        self.page = Page::Working(job);
    }

    /// Ust cubuk: surukle, logo, kapat dugmesi (programinki gibi).
    fn title_bar(&self, ui: &mut Ui, ctx: &egui::Context, busy: bool) {
        let bar = ui.max_rect();
        if ui.interact(bar, Id::new("drag"), Sense::click_and_drag()).drag_started() {
            ctx.send_viewport_cmd(egui::ViewportCommand::StartDrag);
        }
        ui.horizontal_centered(|ui| {
            ui.add_space(14.0);
            if let Some(tex) = &self.logo {
                let (r, _) = ui.allocate_exact_size(vec2(24.0, 24.0), Sense::hover());
                ui.painter().image(tex.id(), r, Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), Color32::WHITE);
                ui.add_space(8.0);
            }
            let caption = if self.removing { t().cap_remove } else { t().cap_install };
            ui.label(egui::RichText::new(format!("M.M.O.7  ·  {caption}")).font(bold(13.0)).color(Color32::from_gray(0xbb)));
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                let (rect, resp) = ui.allocate_exact_size(vec2(46.0, 40.0), Sense::click());
                let hov = resp.hovered() && !busy;
                if hov {
                    ui.painter().rect_filled(rect, 0.0, Color32::from_rgb(0xe8, 0x11, 0x23));
                }
                let c = rect.center();
                let col = if busy { Color32::from_gray(0x55) } else if hov { Color32::WHITE } else { Color32::from_gray(0xcc) };
                let s = Stroke::new(1.4, col);
                ui.painter().line_segment([c + vec2(-5.5, -5.5), c + vec2(5.5, 5.5)], s);
                ui.painter().line_segment([c + vec2(5.5, -5.5), c + vec2(-5.5, 5.5)], s);
                if resp.clicked() && !busy {
                    ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                }
            });
        });
    }

    fn header(&self, ui: &mut Ui, sub: &str) {
        ui.horizontal(|ui| {
            if let Some(tex) = &self.logo {
                let (r, _) = ui.allocate_exact_size(vec2(64.0, 64.0), Sense::hover());
                ui.painter().image(tex.id(), r, Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), Color32::WHITE);
                ui.add_space(12.0);
            }
            ui.vertical(|ui| {
                ui.add_space(6.0);
                // logo yazisi: "M.M.O" beyaz, "7" camgobegi (programdaki gibi)
                let p = ui.painter();
                let g1 = p.layout_no_wrap("M.M.O".into(), bold(28.0), Color32::WHITE);
                let g2 = p.layout_no_wrap(" 7".into(), bold(28.0), PRIMARY);
                let (r, _) = ui.allocate_exact_size(vec2(g1.size().x + g2.size().x, g1.size().y), Sense::hover());
                ui.painter().galley(r.min, g1.clone(), Color32::WHITE);
                ui.painter().galley(r.min + vec2(g1.size().x, 0.0), g2, PRIMARY);
                ui.label(egui::RichText::new(sub).size(13.5).color(MUTED));
            });
        });
    }

    fn ask_page(&mut self, ui: &mut Ui) {
        if self.removing {
            self.header(ui, t().sub_remove);
            ui.add_space(26.0);
            ui.label(egui::RichText::new(t().remove_q).font(bold(17.0)).color(TEXT));
            ui.add_space(8.0);
            ui.label(egui::RichText::new(t().remove_desc).size(13.5).color(MUTED));
        } else {
            self.header(ui, t().sub_install);
            ui.add_space(24.0);
            ui.label(egui::RichText::new(t().folder).font(bold(11.5)).color(MUTED));
            ui.add_space(6.0);
            let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 34.0), Sense::hover());
            ui.painter().rect(r, 4.0, Color32::from_black_alpha(80), Stroke::new(1.0, Color32::from_white_alpha(26)));
            ui.painter().text(pos2(r.left() + 12.0, r.center().y), Align2::LEFT_CENTER, self.dir.display().to_string(), FontId::monospace(13.0), PRIMARY);
            ui.add_space(18.0);
            option_row(ui, t().desktop, t().desktop_d, &mut self.desktop);
            ui.add_space(10.0);
            option_row(ui, t().autostart, t().autostart_d, &mut self.autostart);
            ui.add_space(10.0);
            option_row(ui, t().driver, t().driver_d, &mut self.driver);
        }
        let mut go = false;
        let mut cancel = false;
        ui.with_layout(Layout::bottom_up(Align::Max), |ui| {
            ui.horizontal(|ui| {
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    go = button(ui, if self.removing { t().remove } else { t().install }, true).clicked();
                    ui.add_space(10.0);
                    cancel = button(ui, t().cancel, false).clicked();
                });
            });
        });
        if go {
            self.start();
        } else if cancel {
            ui.ctx().send_viewport_cmd(egui::ViewportCommand::Close);
        }
    }

    fn result_page(&self, ui: &mut Ui, ok: bool, title: &str, lines: &[String]) {
        ui.vertical_centered(|ui| {
            ui.add_space(36.0);
            status_icon(ui, ok);
            ui.add_space(18.0);
            ui.label(egui::RichText::new(title).font(bold(20.0)).color(TEXT));
            ui.add_space(10.0);
            for l in lines {
                ui.label(egui::RichText::new(l).size(13.5).color(MUTED));
            }
        });
        ui.with_layout(Layout::bottom_up(Align::Max), |ui| {
            if button(ui, if ok { t().done } else { t().close }, ok).clicked() {
                ui.ctx().send_viewport_cmd(egui::ViewportCommand::Close);
            }
        });
    }
}

impl eframe::App for Setup {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        // is bitti mi?
        // cubuk gercek orana yumusakca yetisir; is bitince %100'u gorunce sonuc ekranina gecilir
        let mut status = String::new();
        let mut finished = None;
        if let Page::Working(job) = &self.page {
            let mut p = job.lock().unwrap();
            status = p.step.clone();
            let dt = ctx.input(|i| i.stable_dt).min(0.1);
            self.shown += (p.frac - self.shown) * (dt * 6.0).min(1.0);
            if p.result.is_some() && self.shown > 0.985 {
                finished = p.result.take();
            }
            ctx.request_repaint();
        }
        {
            if let Some(r) = finished {
                self.page = match r {
                    Ok(notes) => {
                        if self.removing {
                            self.removed.store(true, Ordering::SeqCst);
                        }
                        Page::Done(notes)
                    }
                    Err(e) => Page::Failed(e),
                };
            }
        }
        let busy = matches!(self.page, Page::Working(_));
        if busy && ctx.input(|i| i.viewport().close_requested()) {
            ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose); // yarida kalmasin (Alt+F4 dahil)
        }

        egui::TopBottomPanel::top("bar").exact_height(40.0).frame(egui::Frame::none().fill(BAR)).show(ctx, |ui| self.title_bar(ui, ctx, busy));
        egui::CentralPanel::default().frame(egui::Frame::none().fill(BG).inner_margin(28.0)).show(ctx, |ui| match &self.page {
            Page::Ask => self.ask_page(ui),
            Page::Working(_) => {
                self.header(ui, if self.removing { t().sub_remove } else { t().sub_install });
                ui.add_space(60.0);
                let title = if self.removing { t().removing } else { t().installing };
                ui.horizontal(|ui| {
                    ui.label(egui::RichText::new(title).font(bold(17.0)).color(TEXT));
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        ui.label(egui::RichText::new(t().pct(self.shown)).font(FontId::monospace(15.0)).color(PRIMARY));
                    });
                });
                ui.add_space(12.0);
                progress_bar(ui, self.shown);
                ui.add_space(10.0);
                ui.label(egui::RichText::new(&status).size(13.5).color(MUTED));
            }
            Page::Done(notes) => {
                let t = if self.removing { t().removed } else { t().installed };
                self.result_page(ui, true, t, notes);
            }
            Page::Failed(e) => {
                let t = if self.removing { t().remove_failed } else { t().install_failed };
                self.result_page(ui, false, t, &[e.clone()]);
            }
        });
        // pencere kenari (programdaki .window-frame gibi ince cerceve)
        let r = ctx.screen_rect();
        ctx.layer_painter(egui::LayerId::new(egui::Order::Foreground, Id::new("frame"))).rect_stroke(r.shrink(0.5), 0.0, Stroke::new(1.0, Color32::from_rgb(0x44, 0x44, 0x44)));
    }
}

fn main() {
    let me = std::env::current_exe().ok();
    let named_uninstaller = me.as_deref().and_then(Path::file_stem).is_some_and(|s| s.eq_ignore_ascii_case("kaldir"));
    let removing = named_uninstaller || std::env::args().any(|a| a == "--kaldir");
    let dir = match install_dir() {
        Ok(d) => d,
        Err(e) => {
            message(&format!("{}: {e}", t().e_error), MB_OK | MB_ICONERROR);
            std::process::exit(1);
        }
    };
    let icon = image::load_from_memory(LOGO).ok().map(|i| {
        let i = i.to_rgba8();
        egui::IconData { width: i.width(), height: i.height(), rgba: i.into_raw() }
    });
    let mut viewport = egui::ViewportBuilder::default().with_title(t().window_title).with_decorations(false).with_resizable(false).with_inner_size([600.0, 560.0]);
    if let Some(icon) = icon {
        viewport = viewport.with_icon(icon);
    }
    let options = eframe::NativeOptions { viewport, centered: true, ..Default::default() };
    let removed = Arc::new(AtomicBool::new(false));
    let (d, flag) = (dir.clone(), removed.clone());
    if let Err(e) = eframe::run_native(TITLE, options, Box::new(move |cc| Ok(Box::new(Setup::new(&cc.egui_ctx, removing, d, flag))))) {
        message(&format!("{}: {e}", t().e_window), MB_OK | MB_ICONERROR);
        std::process::exit(1);
    }
    if removed.load(Ordering::SeqCst) {
        remove_dir_after_exit(&dir);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn quoting_and_scripts() {
        assert_eq!(ps_quote(r"C:\a'b"), r"'C:\a''b'");
        assert_eq!(ps_quote("a\u{2019}b"), "'a\u{2019}\u{2019}b'");
        let s = shortcut_script("create", Path::new(r"C:\Program Files\MMO7\mmo7.exe"), false);
        assert!(s.contains("@('CommonPrograms')") && s.contains(r"'C:\Program Files\MMO7\mmo7.exe'"));
        assert!(s.contains(r"WorkingDirectory='C:\Program Files\MMO7'"));
        assert!(shortcut_script("remove", Path::new("x"), true).contains("'CommonDesktopDirectory'"));
    }

    #[test]
    fn windows_folders() {
        assert!(system32("cmd.exe").exists());
        assert!(system_dir().parent().unwrap().join("Fonts").exists());
        let d = install_dir().unwrap();
        assert!(d.ends_with("MMO7") && d.parent().unwrap().exists());
        assert!(same_path(Path::new(r"C:\A\kaldir.exe"), Path::new(r"c:\a\KALDIR.EXE")));
    }

    #[test]
    fn logo_decodes() {
        assert!(image::load_from_memory(LOGO).is_ok());
    }
}
