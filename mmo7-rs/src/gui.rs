//! Ayar penceresi (arcadium tarzi siyah arayuz): blueprint fare cizimi uzerinde tus atama,
//! .pr0 / .json ice-disa aktarma, canli tus testi, TR/EN. Kaydedince surucu yeni ayari kendisi yukler.

use crate::config::{self, Config};
use crate::i18n::{self, Lang, T};
use crate::{pr0, sys};
use eframe::egui::{self, pos2, vec2, Align2, Color32, CursorIcon, FontFamily, FontId, Id, LayerId, Order, Pos2, Rect, Response, Rounding, Sense, Stroke, Ui};
use std::collections::HashMap;
use std::sync::Mutex;
use windows_sys::Win32::Foundation::*;
use windows_sys::Win32::UI::Input::KeyboardAndMouse::*;
use windows_sys::Win32::UI::WindowsAndMessaging::*;

// ---------- renkler (arcadium: style.css :root) ----------

const BG: Color32 = Color32::from_rgb(0x12, 0x12, 0x12);
const BAR: Color32 = Color32::from_rgb(0x0d, 0x0d, 0x0d);
const STRIP: Color32 = Color32::from_rgb(0x19, 0x19, 0x19);
const CARD: Color32 = Color32::from_rgb(0x22, 0x22, 0x22);
const CARD_HOVER: Color32 = Color32::from_rgb(0x2a, 0x2a, 0x2a);
const BORDER: Color32 = Color32::from_rgb(0x33, 0x33, 0x33);
const TEXT: Color32 = Color32::from_rgb(0xe0, 0xe0, 0xe0);
const MUTED: Color32 = Color32::from_rgb(0x99, 0x99, 0x99);
const PRIMARY: Color32 = Color32::from_rgb(0x00, 0xd2, 0xff);
const ACCENT: Color32 = Color32::from_rgb(0x00, 0xb8, 0xe6);
const DANGER: Color32 = Color32::from_rgb(0xff, 0x44, 0x44);
const DRAW_BG: Color32 = Color32::from_rgb(0x16, 0x16, 0x16);
const DRAW_LINE: Color32 = Color32::from_rgb(0x3a, 0x3a, 0x3a);
const DRAW_TEXT: Color32 = Color32::from_rgb(0x5c, 0x5c, 0x5c);
const DRAW_ACCENT: Color32 = Color32::from_rgba_premultiplied(0, 120, 146, 150);

/// Teknik cizim olcu cizgisi: iki ucta ok, ortada etiket (sayi uydurmamak icin yalnizca harf).
fn dimension(p: &egui::Painter, a: Pos2, b: Pos2, label: &str) {
    let s = Stroke::new(1.0, DRAW_TEXT);
    let d = (b - a).normalized();
    let n = vec2(-d.y, d.x);
    let mid = a + (b - a) * 0.5;
    let gap = 12.0;
    p.line_segment([a, mid - d * gap], s);
    p.line_segment([mid + d * gap, b], s);
    for (tip, dir) in [(a, d), (b, -d)] {
        p.add(egui::Shape::convex_polygon(vec![tip, tip + dir * 7.0 + n * 2.5, tip + dir * 7.0 - n * 2.5], DRAW_TEXT, Stroke::NONE));
        p.line_segment([tip - n * 6.0, tip + n * 6.0], s); // uzatma cizgisi
    }
    p.text(mid, Align2::CENTER_CENTER, label, FontId::monospace(11.0), DRAW_TEXT);
}

fn glow() -> Color32 {
    Color32::from_rgba_unmultiplied(0, 210, 255, 50)
}

// ---------- blueprint ----------

/// Blueprint resmi (1600x1097) uzerindeki tus noktalari: (tus, sol sutunda mi, resim koordinati)
const SPOTS: &[(u32, bool, [f32; 2])] = &[
    (3, true, [505.0, 150.0]),
    (21, true, [560.0, 238.0]),
    (5, true, [560.0, 598.0]),
    (6, true, [400.0, 690.0]),
    (11, true, [592.0, 732.0]),
    (9, true, [640.0, 685.0]),
    (13, true, [640.0, 732.0]),
    (8, true, [430.0, 900.0]),
    (22, false, [745.0, 148.0]),
    (14, false, [760.0, 450.0]),
    (15, false, [830.0, 600.0]),
    (4, false, [815.0, 688.0]),
    (12, false, [688.0, 732.0]),
    (10, false, [640.0, 780.0]),
    (7, false, [890.0, 795.0]),
];
const IMG: [f32; 2] = [1600.0, 1097.0];

/// Kahverengi cizgi resmini blueprint renklerine boyar: cizgiler acik mavi, govde cok hafif dolgu.
fn blueprint_texture(ctx: &egui::Context) -> Option<egui::TextureHandle> {
    let img = image::load_from_memory(include_bytes!("../assets/blueprint.png")).ok()?.to_rgba8();
    let (w, h) = img.dimensions();
    let mut px = Vec::with_capacity((w * h * 4) as usize);
    for p in img.pixels() {
        let [r, g, b, a] = p.0;
        let lum = 0.299 * r as f32 + 0.587 * g as f32 + 0.114 * b as f32;
        let ink = ((230.0 - lum) / 170.0).clamp(0.0, 1.0) * a as f32 / 255.0;
        let alpha = ink.max(a as f32 / 255.0 * 0.07);
        px.extend_from_slice(&[170, 225, 255, (alpha * 255.0) as u8]);
    }
    let ci = egui::ColorImage::from_rgba_unmultiplied([w as usize, h as usize], &px);
    Some(ctx.load_texture("blueprint", ci, egui::TextureOptions::LINEAR))
}

fn layout_path() -> std::path::PathBuf {
    config::data_dir().join("layout.json")
}

// ---------- tus yakalama: pencerenin kendi tus mesajlari (fiziksel tarama kodu + genisletilmis bayragi) ----------

static CAPTURED: Mutex<Option<String>> = Mutex::new(None);

fn is_modifier(vk: u32) -> bool {
    matches!(vk, 0x10..=0x12 | 0xA0..=0xA5 | 0x5B | 0x5C)
}

/// Pencerenin asil prosedurü (yakalama sirasinda araya girdigimiz icin saklanir).
static ORIG_WNDPROC: std::sync::atomic::AtomicIsize = std::sync::atomic::AtomicIsize::new(0);

/// Basilan tusu ad olarak verir: "ctrl+alt+j". lparam: WM_KEYDOWN'un 16-23. bitleri tarama kodu, 24. bit genisletilmis.
fn combo_text(lparam: LPARAM, ctrl: bool, alt: bool, shift: bool) -> String {
    let scan = ((lparam >> 16) & 0xFF) as u16 | if lparam & (1 << 24) != 0 { 0xE000 } else { 0 };
    let mut parts: Vec<&str> = vec![];
    if ctrl { parts.push("ctrl"); }
    if alt { parts.push("alt"); }
    if shift { parts.push("shift"); }
    match config::name_of(scan) {
        Some(n) => { parts.push(n); parts.join("+") }
        None => format!("?{scan:#x}"),
    }
}

/// Yakalama acikken pencerenin tus mesajlarini dogrudan okur (arcadium'daki keydown gibi). Genel klavye
/// kancasi (WH_KEYBOARD_LL) kullanici bilgisayarinda tuslari hic almiyordu; pencere mesaji kancalardan etkilenmez.
unsafe extern "system" fn capture_wndproc(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    match msg {
        WM_KEYDOWN | WM_SYSKEYDOWN => {
            if !is_modifier(wparam as u32) {
                let down = |vk: VIRTUAL_KEY| GetKeyState(vk as i32) < 0;
                *CAPTURED.lock().unwrap() = Some(combo_text(lparam, down(VK_CONTROL), down(VK_MENU), down(VK_SHIFT)));
            }
            return 0; // tusu yut: Alt+F4 pencereyi kapatmasin, Alt menuyu acmasin
        }
        WM_KEYUP | WM_SYSKEYUP | WM_CHAR | WM_SYSCHAR => return 0,
        _ => {}
    }
    let orig = ORIG_WNDPROC.load(std::sync::atomic::Ordering::SeqCst);
    CallWindowProcW(std::mem::transmute::<isize, WNDPROC>(orig), hwnd, msg, wparam, lparam)
}

struct Capture {
    mode: usize,
    slot: String, // "on_enter" ya da tus numarasi
    title: String,
    hwnd: HWND,
}

impl Capture {
    /// Etkin pencerenin prosedurunu yakalama prosedürüyle degistirir. Pencere bulunamazsa None.
    fn begin(mode: usize, slot: &str, title: String) -> Option<Capture> {
        unsafe {
            let hwnd = GetActiveWindow();
            if hwnd.is_null() {
                return None;
            }
            let orig = SetWindowLongPtrW(hwnd, GWLP_WNDPROC, capture_wndproc as *const () as isize);
            if orig == 0 {
                return None;
            }
            ORIG_WNDPROC.store(orig, std::sync::atomic::Ordering::SeqCst);
            Some(Capture { mode, slot: slot.to_string(), title, hwnd })
        }
    }
}

impl Drop for Capture {
    fn drop(&mut self) {
        // pencerenin asil prosedurunu geri koy
        let orig = ORIG_WNDPROC.swap(0, std::sync::atomic::Ordering::SeqCst);
        if orig != 0 {
            unsafe { SetWindowLongPtrW(self.hwnd, GWLP_WNDPROC, orig) };
        }
    }
}

#[cfg(test)]
mod capture_tests {
    use super::*;

    #[test]
    fn combo_from_keydown_lparam() {
        // J: tarama 0x24; numpad 1: 0x4F (genisletilmemis); End: 0x4F + genisletilmis bit -> "end"
        assert_eq!(combo_text(0x24 << 16, true, true, false), "ctrl+alt+j");
        assert_eq!(combo_text(0x4F << 16, true, true, false), "ctrl+alt+num1");
        assert_eq!(combo_text((0x4F << 16) | (1 << 24), true, true, false), "ctrl+alt+end");
        assert_eq!(combo_text(0x3E << 16, false, false, true), "shift+f4");
    }
}

// ---------- kucuk cizim yardimcilari ----------

#[derive(Clone, Copy, PartialEq)]
enum Kind {
    Normal,
    Primary,
}

/// arcadium .btn / .btn.primary
fn button(ui: &mut Ui, text: &str, kind: Kind) -> Response {
    let font = FontId::proportional(13.5);
    let w = ui.painter().layout_no_wrap(text.to_string(), font.clone(), TEXT).size().x;
    let (rect, resp) = ui.allocate_exact_size(vec2(w + 28.0, 32.0), Sense::click());
    let on = ui.is_enabled();
    let hov = on && resp.hovered();
    let (fill, fg) = match kind {
        Kind::Primary if on => (if hov { ACCENT } else { PRIMARY }, Color32::BLACK),
        Kind::Primary => (Color32::from_rgb(0x2a, 0x2a, 0x2a), Color32::from_gray(0x66)),
        Kind::Normal => (if hov { Color32::from_rgb(0x44, 0x44, 0x44) } else { BORDER }, if on { Color32::WHITE } else { Color32::from_gray(0x66) }),
    };
    if hov && kind == Kind::Primary {
        ui.painter().add(egui::epaint::Shadow { offset: vec2(0.0, 0.0), blur: 14.0, spread: 0.0, color: glow() }.as_shape(rect, Rounding::same(4.0)));
    }
    ui.painter().rect_filled(rect, 4.0, fill);
    ui.painter().text(rect.center(), Align2::CENTER_CENTER, text, font, fg);
    if on { resp.on_hover_cursor(CursorIcon::PointingHand) } else { resp }
}

/// arcadium .mapping-value: monospace camgobegi deger kutusu
fn value_box(ui: &mut Ui, text: &str, empty: bool, width: f32) -> Response {
    let (rect, resp) = ui.allocate_exact_size(vec2(width, 30.0), Sense::click());
    let hov = resp.hovered();
    ui.painter().rect(rect, 4.0, Color32::from_black_alpha(80), Stroke::new(1.0, if hov { PRIMARY } else { Color32::from_white_alpha(26) }));
    ui.painter().text(rect.center(), Align2::CENTER_CENTER, text, FontId::monospace(13.0), if empty { MUTED } else { PRIMARY });
    resp.on_hover_cursor(CursorIcon::PointingHand)
}

#[derive(Clone, Copy)]
enum WinIcon {
    Minimize,
    Maximize,
    Close,
    Gear,
    Cross,
    Help,
}

/// arcadium .win-btn / .power-btn
fn win_button(ui: &mut Ui, icon: WinIcon, tip: &str) -> Response {
    let (rect, resp) = ui.allocate_exact_size(vec2(45.0, 40.0), Sense::click());
    let hov = resp.hovered();
    let p = ui.painter();
    let c = rect.center();
    let close = matches!(icon, WinIcon::Close);
    if hov {
        if close {
            p.add(egui::epaint::Shadow { offset: vec2(0.0, 0.0), blur: 12.0, spread: 0.0, color: Color32::from_rgba_unmultiplied(255, 0, 0, 120) }.as_shape(rect, Rounding::same(4.0)));
            p.rect_filled(rect, 4.0, Color32::from_rgb(255, 0, 0));
        } else {
            p.rect_filled(rect, 4.0, Color32::from_white_alpha(26));
        }
    }
    let col = if close { if hov { Color32::WHITE } else { DANGER } } else if hov { Color32::WHITE } else { Color32::from_gray(0xcc) };
    let s = Stroke::new(1.4, col);
    match icon {
        WinIcon::Minimize => {
            p.line_segment([c + vec2(-6.0, 0.0), c + vec2(6.0, 0.0)], s);
        }
        WinIcon::Maximize => {
            p.rect_stroke(Rect::from_center_size(c, vec2(11.0, 11.0)), 1.0, s);
        }
        WinIcon::Help => {
            p.circle_stroke(c, 8.5, Stroke::new(1.6, col));
            p.text(c + vec2(0.0, 0.5), Align2::CENTER_CENTER, "?", bold(13.0), col);
        }
        WinIcon::Cross => {
            p.line_segment([c + vec2(-6.0, -6.0), c + vec2(6.0, 6.0)], s);
            p.line_segment([c + vec2(-6.0, 6.0), c + vec2(6.0, -6.0)], s);
        }
        WinIcon::Gear => {
            // disli: 8 dis + govde + gobek
            let s2 = Stroke::new(2.2, col);
            for i in 0..8 {
                let a = (i as f32 * 45.0).to_radians();
                let d = vec2(a.cos(), a.sin());
                p.line_segment([c + d * 6.0, c + d * 9.0], s2);
            }
            p.circle_stroke(c, 6.0, Stroke::new(1.8, col));
            p.circle_stroke(c, 2.3, Stroke::new(1.4, col));
        }
        WinIcon::Close => {
            // guc simgesi: ustu acik daire + dikey cizgi
            let r = 6.5;
            let pts: Vec<Pos2> = (0..=28)
                .map(|i| {
                    let a = (-50.0 + 280.0 * i as f32 / 28.0).to_radians();
                    c + vec2(a.cos(), a.sin()) * r
                })
                .collect();
            p.add(egui::Shape::line(pts, Stroke::new(1.8, col)));
            p.line_segment([c + vec2(0.0, -8.5), c + vec2(0.0, -1.5)], Stroke::new(1.8, col));
        }
    }
    resp.on_hover_text(tip)
}

fn load_fonts(ctx: &egui::Context) {
    let mut fonts = egui::FontDefinitions::default();
    let dir = std::env::var("WINDIR").unwrap_or_else(|_| r"C:\Windows".into()) + r"\Fonts\";
    let mut add = |name: &str, file: &str, fam: FontFamily| {
        if let Ok(bytes) = std::fs::read(format!("{dir}{file}")) {
            fonts.font_data.insert(name.into(), egui::FontData::from_owned(bytes));
            fonts.families.entry(fam).or_default().insert(0, name.into());
        }
    };
    add("segoe", "segoeui.ttf", FontFamily::Proportional);
    add("consolas", "consola.ttf", FontFamily::Monospace);
    add("segoe-sb", "seguisb.ttf", FontFamily::Name("bold".into()));
    // kalin aile yoksa normal yaziya dussun
    let fallback = fonts.families[&FontFamily::Proportional].clone();
    fonts.families.entry(FontFamily::Name("bold".into())).or_default().extend(fallback);
    ctx.set_fonts(fonts);
}

fn bold(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name("bold".into()))
}

fn style(ctx: &egui::Context) {
    let mut v = egui::Visuals::dark();
    v.panel_fill = BG;
    v.window_fill = CARD;
    v.window_stroke = Stroke::new(1.0, Color32::from_rgb(0x44, 0x44, 0x44));
    v.extreme_bg_color = BAR;
    v.override_text_color = Some(TEXT);
    v.selection.bg_fill = PRIMARY;
    ctx.set_visuals(v);
}

// ---------- uygulama ----------

pub struct App {
    cfg: Config,
    dirty: bool,
    tab: usize,
    status: String,
    capture: Option<Capture>,
    confirm_close: bool,
    shared: Option<crate::shared::Shared>,
    live: (u32, Option<usize>), // surucunun bildirdigi basili tuslar ve mod
    dpi: Option<u32>,           // surucunun saydigi DPI kademesi (0 tabanli)
    dpi_synced: bool,           // kullanici gostergeyi farenin gercek kademesine esitledi mi
    tex: Option<egui::TextureHandle>,
    anchors: HashMap<u32, [f32; 2]>,
    edit_anchors: bool,
    lang: Lang,
    drv_state: crate::installer::State,
    next_state_check: f64,
    install: Option<std::sync::Arc<Mutex<Option<Result<u32, String>>>>>, // arka planda suren kurulum
    settings_open: bool,
    speed_pending: Option<f64>, // hiz degisti, bu zamandan beri bekliyor (diske yazilacak)
    autostart: bool,
    logo: Option<egui::TextureHandle>,
}

fn logo_texture(ctx: &egui::Context) -> Option<egui::TextureHandle> {
    let img = image::load_from_memory(sys::LOGO_256).ok()?.to_rgba8();
    let (w, h) = img.dimensions();
    let ci = egui::ColorImage::from_rgba_unmultiplied([w as usize, h as usize], &img.into_raw());
    Some(ctx.load_texture("logo", ci, egui::TextureOptions::LINEAR))
}

/// arcadium .toggle-switch
fn toggle(ui: &mut Ui, on: bool) -> Response {
    let (r, resp) = ui.allocate_exact_size(vec2(40.0, 20.0), Sense::click());
    ui.painter().rect_filled(r, 10.0, if on { PRIMARY } else { Color32::from_rgb(0x44, 0x44, 0x44) });
    let x = if on { r.right() - 10.0 } else { r.left() + 10.0 };
    ui.painter().circle_filled(pos2(x, r.center().y), 8.0, Color32::WHITE);
    resp.on_hover_cursor(CursorIcon::PointingHand)
}

/// arcadium .range-slider: ince ray, camgobegi topuz. Deger degistiyse true.
/// (Uygulama "birakinca" sinyaline baglanmaz: kaydirma alani icinde o sinyal gelmeyebiliyor.)
fn slider(ui: &mut Ui, value: &mut f32, min: f32, max: f32, step: f32, width: f32) -> bool {
    let (r, resp) = ui.allocate_exact_size(vec2(width, 20.0), Sense::click_and_drag());
    let track = Rect::from_center_size(r.center(), vec2(r.width() - 14.0, 4.0));
    let old = *value;
    if let Some(p) = resp.interact_pointer_pos() {
        let f = ((p.x - track.left()) / track.width()).clamp(0.0, 1.0);
        *value = ((min + f * (max - min)) / step).round() * step;
    }
    let f = (*value - min) / (max - min);
    let x = track.left() + track.width() * f;
    let hot = resp.hovered() || resp.dragged();
    ui.painter().rect_filled(track, 2.0, Color32::from_rgb(0x44, 0x44, 0x44));
    ui.painter().rect_filled(Rect::from_min_max(track.min, pos2(x, track.max.y)), 2.0, PRIMARY);
    if hot {
        ui.painter().circle_filled(pos2(x, track.center().y), 11.0, glow());
    }
    ui.painter().circle_filled(pos2(x, track.center().y), 7.0, PRIMARY);
    resp.on_hover_cursor(CursorIcon::PointingHand);
    (*value - old).abs() > 1e-4
}

const WARN: Color32 = Color32::from_rgb(0xff, 0xc8, 0x00);

fn base64(data: &[u8]) -> String {
    const T: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut s = String::with_capacity(data.len().div_ceil(3) * 4);
    for c in data.chunks(3) {
        let n = (c[0] as u32) << 16 | (*c.get(1).unwrap_or(&0) as u32) << 8 | *c.get(2).unwrap_or(&0) as u32;
        for (i, shift) in [18, 12, 6, 0].into_iter().enumerate() {
            s.push(if i <= c.len() { T[(n >> shift & 63) as usize] as char } else { '=' });
        }
    }
    s
}

#[cfg(test)]
mod tests {
    #[test]
    fn base64_matches_rfc4648() {
        assert_eq!(super::base64(b""), "");
        assert_eq!(super::base64(b"f"), "Zg==");
        assert_eq!(super::base64(b"fo"), "Zm8=");
        assert_eq!(super::base64(b"foo"), "Zm9v");
        assert_eq!(super::base64(b"foobar"), "Zm9vYmFy");
    }
}

/// Yardim sayfasini (exe icine gomulu) veri klasorune yazip tarayicida acar.
fn open_help(lang: Lang) {
    let path = config::data_dir().join("help.html");
    let html = include_str!("../assets/help.html")
        .replace("__LANG__", if lang == Lang::Tr { "tr" } else { "en" })
        .replace("__LOGO__", &format!("data:image/png;base64,{}", base64(sys::LOGO_256)));
    if std::fs::write(&path, html).is_ok() {
        sys::open(&path);
    }
}

impl App {
    fn new(ctx: &egui::Context) -> App {
        load_fonts(ctx);
        style(ctx);
        let lang = i18n::load();
        let t = lang.t();
        let path = config::config_path();
        let (cfg, status) = match Config::load(&path) {
            Ok(c) => (c, format!("{}: {}", t.settings_file, path.display())),
            Err(_) if !path.exists() => (Config::default(), t.no_settings.to_string()),
            Err(e) => (Config::default(), format!("{} ({e})", t.settings_bad)),
        };
        let mut anchors: HashMap<u32, [f32; 2]> = SPOTS.iter().map(|&(n, _, at)| (n, at)).collect();
        if let Ok(Ok(saved)) = std::fs::read_to_string(layout_path()).map(|t| serde_json::from_str::<HashMap<u32, [f32; 2]>>(&t)) {
            anchors.extend(saved);
        }
        App {
            cfg, dirty: false, tab: 0, status, capture: None, confirm_close: false, shared: None, live: (0, None), dpi: None, dpi_synced: false,
            tex: blueprint_texture(ctx), anchors, edit_anchors: false, lang,
            drv_state: crate::installer::state(), next_state_check: 0.0, install: None,
            settings_open: std::env::args().any(|a| a == "--ayarlar"), speed_pending: None, autostart: sys::autostart_enabled(), logo: logo_texture(ctx),
        }
    }

    /// Surucu durumunu 2 sn'de bir yeniler; suren kurulumun sonucunu toplar.
    fn poll_driver_state(&mut self, now: f64) {
        if let Some(slot) = &self.install {
            let done = slot.lock().unwrap().take();
            if let Some(r) = done {
                let t = self.t();
                self.status = match r {
                    Ok(0) => t.install_ok.into(),
                    Ok(code) => format!("{} ({code}, mmo7_log.txt)", t.install_fail),
                    Err(e) => format!("{}: {e}", t.install_fail),
                };
                self.install = None;
                self.next_state_check = 0.0;
            }
        }
        if now >= self.next_state_check {
            self.next_state_check = now + 2.0;
            self.drv_state = crate::installer::state();
        }
    }

    fn start_install(&mut self) {
        let slot = std::sync::Arc::new(Mutex::new(None));
        let s = slot.clone();
        std::thread::spawn(move || *s.lock().unwrap() = Some(sys::run_elevated("--kur")));
        self.install = Some(slot);
    }

    /// Fare WinUSB'de degilse sari uyari seridi (arcadium .warning-box)
    fn setup_banner(&mut self, ui: &mut Ui) {
        let t = self.t();
        let r = ui.max_rect();
        ui.painter().rect(r.shrink2(vec2(20.0, 6.0)), 6.0, Color32::from_rgba_unmultiplied(255, 200, 0, 22), Stroke::new(1.0, Color32::from_rgba_unmultiplied(255, 200, 0, 80)));
        ui.horizontal_centered(|ui| {
            ui.add_space(36.0);
            let (d, _) = ui.allocate_exact_size(vec2(10.0, 10.0), Sense::hover());
            ui.painter().circle_filled(d.center(), 4.0, WARN);
            let msg = if self.install.is_some() {
                t.installing
            } else if self.drv_state == crate::installer::State::Missing {
                t.setup_missing
            } else {
                t.setup_needed
            };
            ui.label(egui::RichText::new(msg).size(13.0).color(WARN));
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.add_space(30.0);
                if button(ui, t.help, Kind::Normal).clicked() {
                    open_help(self.lang);
                }
                if self.drv_state == crate::installer::State::NeedsSetup {
                    ui.add_enabled_ui(self.install.is_none(), |ui| {
                        if button(ui, t.auto_install, Kind::Primary).clicked() {
                            self.start_install();
                        }
                    });
                }
            });
        });
    }

    fn t(&self) -> &'static T {
        self.lang.t()
    }

    fn get(&self, mode: usize, slot: &str) -> String {
        let m = &self.cfg.modes[mode];
        if slot == "on_enter" { m.on_enter.clone() } else { m.keys.get(slot).cloned().unwrap_or_default() }
    }

    fn set(&mut self, mode: usize, slot: &str, value: String) {
        let m = &mut self.cfg.modes[mode];
        if slot == "on_enter" {
            m.on_enter = value;
        } else if value.is_empty() {
            m.keys.remove(slot);
        } else {
            m.keys.insert(slot.to_string(), value);
        }
        self.dirty = true;
    }

    fn start_capture(&mut self, mode: usize, slot: &str, title: String) {
        *CAPTURED.lock().unwrap() = None;
        self.capture = None; // onceki yakalama varsa pencere prosedurunu once geri koysun
        match Capture::begin(mode, slot, title) {
            Some(c) => self.capture = Some(c),
            None => self.status = format!("{} ({})", self.t().capture_failed, unsafe { GetLastError() }),
        }
    }

    fn save(&mut self) {
        let t = self.t();
        match self.cfg.save(&config::config_path()) {
            Ok(()) => {
                self.dirty = false;
                self.status = (if sys::driver_running() { t.saved_running } else { t.saved_stopped }).into();
            }
            Err(e) => self.status = format!("{}: {e}", t.save_failed),
        }
    }

    fn load(&mut self, r: Result<Config, String>, what: &str) {
        let t = self.t();
        match r {
            Ok(c) => {
                self.cfg = c;
                self.tab = 0;
                self.dirty = true;
                self.status = format!("{what} {}", t.loaded);
            }
            Err(e) => self.status = format!("{what} {}: {e}", t.unreadable),
        }
    }

    fn save_layout(&mut self) {
        let t = self.t();
        let r = serde_json::to_string_pretty(&self.anchors).map_err(|e| e.to_string())
            .and_then(|s| std::fs::write(layout_path(), s).map_err(|e| e.to_string()));
        self.status = match r {
            Ok(()) => t.pos_saved.into(),
            Err(e) => format!("{}: {e}", t.pos_failed),
        };
    }

    /// Canli tus testi: surucuden o an basili tuslari okur.
    fn poll_live(&mut self, running: bool) {
        if !running {
            self.shared = None;
        } else if self.shared.is_none() {
            self.shared = crate::shared::Shared::open();
        }
        self.live = self.shared.as_ref().map_or((0, None), |s| s.get());
        let d = self.shared.as_ref().and_then(|s| s.dpi());
        self.dpi = d.map(|(l, _)| l);
        self.dpi_synced = d.is_some_and(|(_, s)| s);
    }

    /// Ust cubuktaki sabit genislikli DPI rozeti: "DPI ▮▯▯▯ 1/4". Hepsi tek bir orta cizgiye gore
    /// cizilir (yazi tiplerinin farkli taban cizgileri hizayi bozmasin).
    fn dpi_chip(&mut self, ui: &mut Ui) {
        let t = self.t();
        let Some(level) = self.dpi else { return };
        let (r, resp) = ui.allocate_exact_size(vec2(118.0, 40.0), Sense::hover());
        let p = ui.painter();
        let cy = r.center().y;
        let (text, col, tip) = if self.dpi_synced {
            (format!("{}/{}", level + 1, crate::shared::DPI_LEVELS), PRIMARY, t.dpi_hint)
        } else {
            (format!("?/{}", crate::shared::DPI_LEVELS), WARN, t.dpi_unsynced)
        };
        // yazi kutusu ortalaninca gorunen harfler kayiyor (olculdu: rakamlar ~2.3 yukari, "DPI" ~1.1 asagi);
        // kutularin orta cizgisine gore duzeltilir
        let label = p.text(pos2(r.left(), cy - 1.1), Align2::LEFT_CENTER, "DPI", bold(12.0), MUTED);
        let mut x = label.right() + 8.0;
        for i in 0..crate::shared::DPI_LEVELS {
            let cell = Rect::from_center_size(pos2(x + 5.0, cy), vec2(10.0, 16.0));
            let on = i <= level;
            let fill = if !on { Color32::from_rgb(0x2c, 0x2c, 0x2c) } else if i == level { col } else { col.gamma_multiply(0.45) };
            p.rect(cell, 3.0, fill, Stroke::new(1.0, if on { col } else { BORDER }));
            x += 13.0;
        }
        p.text(pos2(x + 6.0, cy + 2.3), Align2::LEFT_CENTER, text, FontId::monospace(13.0), col);
        resp.on_hover_text(tip);
    }

    /// DPI kademe gostergesi: 4 kutu, dolu olanlar o anki kademeye kadar. `edit` ise tiklanarak duzeltilir.
    fn dpi_meter(&mut self, ui: &mut Ui, edit: bool, cell: egui::Vec2) {
        use crate::shared::DPI_LEVELS;
        let cur = self.dpi;
        for i in 0..DPI_LEVELS {
            let (r, resp) = ui.allocate_exact_size(cell, if edit { Sense::click() } else { Sense::hover() });
            let on = cur.is_some_and(|c| i <= c);
            let top = cur == Some(i);
            let fill = if on { if top { PRIMARY } else { PRIMARY.gamma_multiply(0.45) } } else { Color32::from_rgb(0x2c, 0x2c, 0x2c) };
            if top {
                ui.painter().add(egui::epaint::Shadow { offset: vec2(0.0, 0.0), blur: 10.0, spread: 0.0, color: glow() }.as_shape(r, Rounding::same(3.0)));
            }
            ui.painter().rect(r, 3.0, fill, Stroke::new(1.0, if edit && resp.hovered() { TEXT } else if on { PRIMARY } else { BORDER }));
            if cell.y >= 20.0 {
                ui.painter().text(r.center(), Align2::CENTER_CENTER, (i + 1).to_string(), bold(12.0), if on { Color32::BLACK } else { MUTED });
            }
            if edit && resp.on_hover_cursor(CursorIcon::PointingHand).clicked() {
                if let Some(s) = &self.shared {
                    s.sync_dpi(i);
                    self.dpi_synced = true;
                }
            }
        }
    }

    fn mode_name(&self, i: usize) -> String {
        let n = &self.cfg.modes[i].name;
        if n.is_empty() { format!("Mode {}", i + 1) } else { n.clone() }
    }

    fn empty_text(&self, btn: u32) -> &'static str {
        let t = self.t();
        match btn { 3 => t.normal_middle, 4 => t.normal_back, 5 => t.normal_forward, _ => t.empty }
    }

    // ---------- pencere: ust cubuk (surukle, dil, pencere tuslari) ----------
    fn title_bar(&mut self, ui: &mut Ui, ctx: &egui::Context) {
        let bar = ui.max_rect();
        // bos alana tiklayip surukle / cift tikla buyut (sonra eklenen widget'lar onceliklidir)
        let drag = ui.interact(bar, Id::new("titlebar-drag"), Sense::click_and_drag());
        let maximized = ctx.input(|i| i.viewport().maximized.unwrap_or(false));
        if drag.drag_started() {
            ctx.send_viewport_cmd(egui::ViewportCommand::StartDrag);
        }
        if drag.double_clicked() {
            ctx.send_viewport_cmd(egui::ViewportCommand::Maximized(!maximized));
        }

        ui.horizontal_centered(|ui| {
            ui.add_space(16.0);
            if let Some(tex) = &self.logo {
                let (r, _) = ui.allocate_exact_size(vec2(40.0, 40.0), Sense::hover());
                ui.painter().image(tex.id(), r, Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), Color32::WHITE);
                ui.add_space(6.0);
            }
            // logo yazisi: "M.M.O" beyaz, "7" camgobegi (arcadium .logo span)
            let p = ui.painter();
            let g1 = p.layout_no_wrap("M.M.O".into(), bold(24.0), Color32::WHITE);
            let g2 = p.layout_no_wrap(" 7".into(), bold(24.0), PRIMARY);
            let (r, _) = ui.allocate_exact_size(vec2(g1.size().x + g2.size().x, 40.0), Sense::hover());
            let y = r.center().y - g1.size().y / 2.0;
            ui.painter().galley(pos2(r.left(), y), g1.clone(), Color32::WHITE);
            ui.painter().galley(pos2(r.left() + g1.size().x, y), g2, PRIMARY);
            ui.add_space(44.0);

            // mod sekmeleri (arcadium .tab-button)
            for i in 0..self.cfg.modes.len() {
                let name = self.mode_name(i).to_uppercase();
                let active = self.tab == i;
                let hw = self.live.1 == Some(i);
                let font = bold(14.0);
                let w = ui.painter().layout_no_wrap(name.clone(), font.clone(), TEXT).size().x + 32.0;
                let (r, resp) = ui.allocate_exact_size(vec2(w, 40.0), Sense::click());
                let hov = resp.hovered();
                if hov && !active {
                    ui.painter().rect_filled(r, 4.0, Color32::from_white_alpha(13));
                }
                let col = if active { PRIMARY } else if hov { TEXT } else { TEXT.gamma_multiply(0.6) };
                ui.painter().text(r.center(), Align2::CENTER_CENTER, &name, font, col);
                if active {
                    ui.painter().line_segment([r.left_bottom() + vec2(6.0, -1.0), r.right_bottom() + vec2(-6.0, -1.0)], Stroke::new(2.0, PRIMARY));
                }
                if hw {
                    ui.painter().circle_filled(pos2(r.right() - 9.0, r.top() + 10.0), 3.0, PRIMARY);
                }
                let resp = if hw { resp.on_hover_text(self.t().current_mode) } else { resp };
                if resp.on_hover_cursor(CursorIcon::PointingHand).clicked() {
                    self.tab = i;
                }
            }

            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.add_space(6.0);
                let t = self.t();
                if win_button(ui, WinIcon::Close, t.close).clicked() {
                    ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                }
                if win_button(ui, WinIcon::Maximize, t.maximize).clicked() {
                    ctx.send_viewport_cmd(egui::ViewportCommand::Maximized(!maximized));
                }
                // kucult = sistem tepsisine: ayar penceresi kapanir (gorev cubugunda simge kalmaz),
                // surucu tepside calismaya devam eder; tepsi simgesine cift tik pencereyi geri acar
                if win_button(ui, WinIcon::Minimize, t.to_tray).clicked() {
                    ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                }
                // dikey ayirici
                let (r, _) = ui.allocate_exact_size(vec2(16.0, 30.0), Sense::hover());
                ui.painter().line_segment([r.center_top(), r.center_bottom()], Stroke::new(1.0, Color32::from_white_alpha(50)));
                if win_button(ui, WinIcon::Gear, t.settings).clicked() {
                    self.autostart = sys::autostart_enabled();
                    self.settings_open = true;
                }
                if win_button(ui, WinIcon::Help, t.help).clicked() {
                    open_help(self.lang);
                }
                ui.add_space(10.0);
                self.dpi_chip(ui);
            });
        });
        ui.painter().line_segment([bar.left_bottom(), bar.right_bottom()], Stroke::new(1.0, BORDER));
    }

    // ---------- arac cubugu (arcadium .filter-bar) ----------
    fn tool_bar(&mut self, ui: &mut Ui, running: bool) {
        let t = self.t();
        let mode = self.tab;
        ui.horizontal_centered(|ui| {
            ui.add_space(20.0);
            ui.label(egui::RichText::new(t.on_enter.to_uppercase()).size(11.5).color(MUTED));
            ui.add_space(4.0);
            let v = self.get(mode, "on_enter");
            let text = if v.is_empty() { t.empty.to_string() } else { v.to_uppercase() };
            if value_box(ui, &text, v.is_empty(), 150.0).on_hover_text(t.spot_hint).clicked() {
                let title = format!("{} · {}", self.mode_name(mode), t.on_mode_switch);
                self.start_capture(mode, "on_enter", title);
            }
            ui.add_space(24.0);

            // canli test
            ui.label(egui::RichText::new(t.live.to_uppercase()).size(11.5).color(MUTED));
            ui.add_space(4.0);
            if !running {
                ui.label(egui::RichText::new(t.driver_off).color(DANGER));
                if button(ui, t.start_driver, Kind::Normal).clicked() {
                    sys::spawn_self(None);
                }
            } else if self.live.1.is_none() {
                ui.label(egui::RichText::new(t.move_mouse).color(MUTED));
            } else {
                let pressed: Vec<String> = (1..=22u32)
                    .filter(|n| self.live.0 & (1 << (n - 1)) != 0 && !self.cfg.mode_bits.contains(n))
                    .map(|n| n.to_string())
                    .collect();
                if pressed.is_empty() {
                    ui.label(egui::RichText::new(t.press_button).color(MUTED));
                } else {
                    ui.label(egui::RichText::new(format!("{}: {}", t.pressed, pressed.join(", "))).font(bold(13.5)).color(PRIMARY));
                }
            }
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.add_space(20.0);
                ui.add_enabled_ui(self.dirty, |ui| {
                    if button(ui, t.save, Kind::Primary).clicked() {
                        self.save();
                    }
                });
                ui.add_space(4.0);
                let edit = if self.edit_anchors { t.save_pos } else { t.edit_pos };
                if button(ui, edit, if self.edit_anchors { Kind::Primary } else { Kind::Normal }).clicked() {
                    if self.edit_anchors {
                        self.save_layout();
                    }
                    self.edit_anchors = !self.edit_anchors;
                }
            });
        });
        let r = ui.max_rect();
        ui.painter().line_segment([r.left_bottom(), r.right_bottom()], Stroke::new(1.0, BORDER));
    }

    /// Teknik cizim cercevesi: bolge isaretleri (1-6, A-D), kose isaretleri, cizim no ve baslik kutusu.
    fn drawing_frame(&self, p: &egui::Painter, f: Rect) {
        let line = Stroke::new(1.0, DRAW_LINE);
        let tiny = FontId::monospace(9.5);
        p.rect_stroke(f, 0.0, line);

        // bolge isaretleri: ust/alt kenarda 1-6, sol/sag kenarda A-D
        for i in 0..6 {
            let x0 = f.left() + f.width() * i as f32 / 6.0;
            let xc = x0 + f.width() / 12.0;
            if i > 0 {
                p.line_segment([pos2(x0, f.top()), pos2(x0, f.top() + 6.0)], line);
                p.line_segment([pos2(x0, f.bottom() - 6.0), pos2(x0, f.bottom())], line);
            }
            p.text(pos2(xc, f.top() - 7.0), Align2::CENTER_CENTER, (i + 1).to_string(), tiny.clone(), DRAW_TEXT);
            p.text(pos2(xc, f.bottom() + 7.0), Align2::CENTER_CENTER, (i + 1).to_string(), tiny.clone(), DRAW_TEXT);
        }
        for (i, c) in ["A", "B", "C", "D"].iter().enumerate() {
            let y0 = f.top() + f.height() * i as f32 / 4.0;
            let yc = y0 + f.height() / 8.0;
            if i > 0 {
                p.line_segment([pos2(f.left(), y0), pos2(f.left() + 6.0, y0)], line);
                p.line_segment([pos2(f.right() - 6.0, y0), pos2(f.right(), y0)], line);
            }
            p.text(pos2(f.left() - 7.0, yc), Align2::CENTER_CENTER, *c, tiny.clone(), DRAW_TEXT);
            p.text(pos2(f.right() + 7.0, yc), Align2::CENTER_CENTER, *c, tiny.clone(), DRAW_TEXT);
        }

        // kose isaretleri (camgobegi)
        let acc = Stroke::new(2.0, DRAW_ACCENT);
        let k = 18.0;
        for (c, sx, sy) in [(f.left_top(), 1.0, 1.0), (f.right_top(), -1.0, 1.0), (f.left_bottom(), 1.0, -1.0), (f.right_bottom(), -1.0, -1.0)] {
            let c = c + vec2(sx * 6.0, sy * 6.0);
            p.line_segment([c, c + vec2(sx * k, 0.0)], acc);
            p.line_segment([c, c + vec2(0.0, sy * k)], acc);
        }

        // cizim no
        let small = FontId::monospace(10.5);
        p.text(f.left_top() + vec2(30.0, 14.0), Align2::LEFT_TOP, "DWG NO. MC-MMO7-001   REV A", small.clone(), DRAW_TEXT);
        p.text(f.left_top() + vec2(30.0, 30.0), Align2::LEFT_TOP, "SIDE ELEVATION  /  THUMB SIDE", small, DRAW_TEXT);
    }

    /// Alt ortadaki baslik kutusu. Ayri bir ust katmanda cizilir: tasiyici cizgiler hicbir zaman
    /// kutunun ve yazilarinin ustune binmez.
    fn title_block(&self, p: &egui::Painter, f: Rect) {
        let p = &p.clone().with_layer_id(LayerId::new(Order::Middle, Id::new("title-block")));
        let line = Stroke::new(1.0, DRAW_LINE);
        let tiny = FontId::monospace(9.5);
        let small = FontId::monospace(10.5);
        let tb = Rect::from_min_size(pos2(f.center().x - 150.0, f.bottom() - 62.0), vec2(300.0, 56.0));
        p.rect_filled(tb, 0.0, DRAW_BG);
        p.rect_stroke(tb, 0.0, line);
        let r1 = tb.top() + 21.0;
        let r2 = tb.top() + 38.0;
        p.line_segment([pos2(tb.left(), r1), pos2(tb.right(), r1)], line);
        p.line_segment([pos2(tb.left(), r2), pos2(tb.right(), r2)], line);
        let c1 = tb.left() + 120.0;
        let c2 = tb.left() + 210.0;
        p.line_segment([pos2(c1, r1), pos2(c1, r2)], line);
        p.line_segment([pos2(c2, r1), pos2(c2, r2)], line);
        p.text(pos2(tb.left() + 10.0, (tb.top() + r1) / 2.0), Align2::LEFT_CENTER, "M.M.O.7", FontId::new(13.0, FontFamily::Name("bold".into())), Color32::from_gray(0xbb));
        p.text(pos2(tb.right() - 10.0, (tb.top() + r1) / 2.0), Align2::RIGHT_CENTER, "MADCATZ", small, DRAW_TEXT);
        let mid = (r1 + r2) / 2.0;
        p.text(pos2(tb.left() + 10.0, mid), Align2::LEFT_CENTER, "SIDE ELEV.", tiny.clone(), DRAW_TEXT);
        p.text(pos2(c1 + 10.0, mid), Align2::LEFT_CENTER, "SCALE NTS", tiny.clone(), DRAW_TEXT);
        p.text(pos2(c2 + 10.0, mid), Align2::LEFT_CENTER, "SHEET 1/1", tiny.clone(), DRAW_TEXT);
        let mode = format!("PROFILE  ·  {}", self.mode_name(self.tab).to_uppercase());
        p.text(pos2(tb.left() + 10.0, (r2 + tb.bottom()) / 2.0), Align2::LEFT_CENTER, mode, tiny, PRIMARY);
    }

    // ---------- orta alan: etiket kartlari + cizim karti ----------
    fn main_area(&mut self, ui: &mut Ui) {
        let area = ui.max_rect().shrink2(vec2(20.0, 16.0));
        let painter = ui.painter_at(ui.max_rect());
        let col_w = 250.0;
        let gap = 28.0;

        // cizim karti: koyu kart + teknik cizim cercevesi (yalnizca fare cizimi mavi)
        let card = Rect::from_min_max(pos2(area.left() + col_w + gap, area.top()), pos2(area.right() - col_w - gap, area.bottom()));
        painter.add(egui::epaint::Shadow { offset: vec2(0.0, 5.0), blur: 15.0, spread: 0.0, color: Color32::from_black_alpha(128) }.as_shape(card, Rounding::same(8.0)));
        painter.rect(card, 8.0, DRAW_BG, Stroke::new(1.0, BORDER));
        let frame = card.shrink(14.0);
        self.drawing_frame(&painter, frame);

        // altta olcu cizgisi + baslik kutusu icin yer birak
        let inner = Rect::from_min_max(frame.min + vec2(46.0, 40.0), frame.max - vec2(30.0, 96.0));
        let scale = (inner.width() / IMG[0]).min(inner.height() / IMG[1]).max(0.05);
        let img = Rect::from_center_size(inner.center(), vec2(IMG[0], IMG[1]) * scale);
        dimension(&painter, pos2(img.left(), img.bottom() + 16.0), pos2(img.right(), img.bottom() + 16.0), "L");
        dimension(&painter, pos2(img.left() - 22.0, img.top()), pos2(img.left() - 22.0, img.bottom()), "H");
        if let Some(tex) = &self.tex {
            painter.image(tex.id(), img, Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), Color32::WHITE);
        }
        let to_screen = |p: [f32; 2]| pos2(img.left() + p[0] * scale, img.top() + p[1] * scale);

        // etiket kartlari (arcadium .mapping-row)
        let mode = self.tab;
        let (mut clicked, mut cleared): (Option<u32>, Option<u32>) = (None, None);
        let mut lines: Vec<(Pos2, Pos2, Pos2, bool, bool)> = vec![]; // kenar, dirsek, nokta, yanik, vurgulu
        for left in [true, false] {
            let mut spots: Vec<_> = SPOTS.iter().filter(|s| s.1 == left).collect();
            spots.sort_by(|a, b| self.anchors[&a.0][1].total_cmp(&self.anchors[&b.0][1]));
            let h = area.height() / spots.len() as f32;
            for (k, &&(btn, _, _)) in spots.iter().enumerate() {
                let cy = area.top() + h * (k as f32 + 0.5);
                let x0 = if left { area.left() } else { area.right() - col_w };
                let rect = Rect::from_min_size(pos2(x0, cy - 26.0), vec2(col_w, 52.0));
                let resp = ui.interact(rect, Id::new(("spot", btn)), Sense::click());
                let lit = self.live.0 & (1 << (btn - 1)) != 0;
                let capturing = self.capture.as_ref().is_some_and(|c| c.mode == mode && c.slot == btn.to_string());
                let hov = resp.hovered() && !self.edit_anchors;
                let hot = lit || capturing;

                if hot {
                    painter.add(egui::epaint::Shadow { offset: vec2(0.0, 0.0), blur: 16.0, spread: 1.0, color: glow() }.as_shape(rect, Rounding::same(8.0)));
                } else if hov {
                    painter.add(egui::epaint::Shadow { offset: vec2(0.0, 5.0), blur: 15.0, spread: 0.0, color: Color32::from_black_alpha(128) }.as_shape(rect, Rounding::same(8.0)));
                }
                let fill = if hot { Color32::from_rgb(0x0f, 0x2a, 0x33) } else if hov { CARD_HOVER } else { CARD };
                painter.rect(rect, 8.0, fill, Stroke::new(if hot { 1.5 } else { 1.0 }, if hot || hov { PRIMARY } else { BORDER }));

                // ust satir: ad + numara rozeti
                let name = self.lang.button(btn);
                painter.text(rect.left_top() + vec2(12.0, 9.0), Align2::LEFT_TOP, name, FontId::proportional(13.0), TEXT);
                let badge = Rect::from_min_size(rect.right_top() + vec2(-34.0, 8.0), vec2(24.0, 16.0));
                painter.rect_filled(badge, 8.0, if hot { PRIMARY } else { Color32::from_rgb(0x33, 0x33, 0x33) });
                painter.text(badge.center(), Align2::CENTER_CENTER, btn.to_string(), bold(10.5), if hot { Color32::BLACK } else { MUTED });
                // alt satir: atanmis kisayol
                let v = self.get(mode, &btn.to_string());
                let (val, col) = if v.is_empty() { (self.empty_text(btn).to_string(), Color32::from_gray(0x66)) } else { (v.to_uppercase(), PRIMARY) };
                painter.text(rect.left_bottom() + vec2(12.0, -9.0), Align2::LEFT_BOTTOM, val, FontId::monospace(13.0), col);

                let edge = if left { rect.right_center() } else { rect.left_center() };
                let elbow = pos2(if left { edge.x + 14.0 } else { edge.x - 14.0 }, edge.y);
                lines.push((edge, elbow, to_screen(self.anchors[&btn]), hot, hov));

                if !self.edit_anchors {
                    let resp = resp.on_hover_cursor(CursorIcon::PointingHand).on_hover_text(self.t().spot_hint);
                    if resp.clicked() {
                        clicked = Some(btn);
                    }
                    if resp.secondary_clicked() && !v.is_empty() {
                        cleared = Some(btn);
                    }
                }
            }
        }

        // tasiyici cizgiler: once soluklar, sonra vurgulular ustte
        lines.sort_by_key(|l| l.3 || l.4);
        for (edge, elbow, anchor, hot, hov) in lines {
            let col = if hot || hov { PRIMARY } else { Color32::from_gray(0x55) };
            let s = Stroke::new(if hot { 2.0 } else { 1.0 }, col);
            painter.line_segment([edge, elbow], s);
            painter.line_segment([elbow, anchor], s);
            if hot {
                painter.circle_filled(anchor, 10.0, glow());
            }
            painter.circle(anchor, if hot { 5.5 } else { 4.0 }, if hot { PRIMARY } else { DRAW_BG }, Stroke::new(1.5, if hot || hov { PRIMARY } else { Color32::from_rgb(110, 200, 255) }));
        }

        self.title_block(&painter, frame);

        // konum duzenleme: noktalari surukle
        if self.edit_anchors {
            for &(btn, _, _) in SPOTS {
                let p = to_screen(self.anchors[&btn]);
                let resp = ui.interact(Rect::from_center_size(p, vec2(20.0, 20.0)), Id::new(("drag", btn)), Sense::drag());
                if resp.dragged() {
                    let d = resp.drag_delta() / scale;
                    let a = self.anchors.get_mut(&btn).unwrap();
                    a[0] = (a[0] + d.x).clamp(0.0, IMG[0]);
                    a[1] = (a[1] + d.y).clamp(0.0, IMG[1]);
                }
                resp.on_hover_cursor(CursorIcon::Grab);
                painter.circle_stroke(p, 9.0, Stroke::new(1.5, PRIMARY));
                painter.text(p + vec2(11.0, -11.0), Align2::LEFT_BOTTOM, btn.to_string(), bold(12.0), PRIMARY);
            }
            painter.text(pos2(card.center().x, card.bottom() - 12.0), Align2::CENTER_BOTTOM, self.t().drag_hint, FontId::proportional(13.0), PRIMARY);
        }

        if let Some(btn) = clicked {
            let title = format!("{} · {}", self.mode_name(mode), self.lang.button(btn));
            self.start_capture(mode, &btn.to_string(), title);
        }
        if let Some(btn) = cleared {
            self.set(mode, &btn.to_string(), String::new());
        }
    }

    // ---------- alt durum cubugu (arcadium .status-bar) ----------
    fn status_bar(&self, ui: &mut Ui, running: bool) {
        let t = self.t();
        let r = ui.max_rect();
        ui.painter().line_segment([r.left_top(), r.right_top()], Stroke::new(1.0, BORDER));
        ui.horizontal_centered(|ui| {
            ui.add_space(20.0);
            let (d, _) = ui.allocate_exact_size(vec2(10.0, 10.0), Sense::hover());
            ui.painter().circle_filled(d.center(), 4.0, if running { PRIMARY } else { DANGER });
            ui.label(egui::RichText::new(if running { t.driver_running } else { t.driver_stopped }).font(bold(12.0)).color(if running { PRIMARY } else { DANGER }));
            ui.add_space(12.0);
            let msg = if self.dirty { t.unsaved } else { self.status.as_str() };
            ui.label(egui::RichText::new(msg).size(12.5).color(if self.dirty { PRIMARY } else { MUTED }));
        });
    }

    // ---------- modal pencereler (arcadium .modal) ----------
    fn modal(ctx: &egui::Context, id: &str, size: egui::Vec2, add: impl FnOnce(&mut Ui)) {
        egui::Area::new(Id::new(id)).order(Order::Foreground).fixed_pos(pos2(0.0, 0.0)).show(ctx, |ui| {
            let screen = ctx.screen_rect();
            ui.painter().rect_filled(screen, 0.0, Color32::from_black_alpha(204));
            ui.allocate_rect(screen, Sense::click()); // arkadaki tiklamalari yut
            let card = Rect::from_center_size(screen.center(), size);
            ui.painter().add(egui::epaint::Shadow { offset: vec2(0.0, 10.0), blur: 30.0, spread: 0.0, color: Color32::from_black_alpha(128) }.as_shape(card, Rounding::same(8.0)));
            ui.painter().rect(card, 8.0, CARD, Stroke::new(1.0, Color32::from_rgb(0x44, 0x44, 0x44)));
            ui.allocate_new_ui(egui::UiBuilder::new().max_rect(card.shrink(28.0)), |ui| {
                ui.vertical_centered(add);
            });
        });
    }

    // ---------- ayarlar paneli (arcadium .settings-screen: sagdan kayarak acilan cekmece) ----------
    fn settings_panel(&mut self, ctx: &egui::Context) {
        // 0 -> 1 acilis animasyonu (kapanirken geri oynar); yavaslayarak dur (ease-out)
        let t = ctx.animate_bool_with_time(Id::new("settings-anim"), self.settings_open, 0.24);
        if t <= 0.0 {
            return;
        }
        let ease = 1.0 - (1.0 - t).powi(3);
        let open = self.settings_open;
        if open && ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
            self.settings_open = false;
        }
        let t_ = self.t();
        let screen = ctx.screen_rect();
        let w = 520.0;
        let x = screen.right() - w * ease;
        let panel = Rect::from_min_max(pos2(x, screen.top() + 1.0), pos2(x + w - 1.0, screen.bottom() - 1.0));
        let mut close = false;
        egui::Area::new(Id::new("settings")).order(Order::Foreground).fixed_pos(pos2(0.0, 0.0)).interactable(open).show(ctx, |ui| {
            ui.painter().rect_filled(screen, 0.0, Color32::from_black_alpha((150.0 * ease) as u8));
            let bg = ui.allocate_rect(screen, Sense::click());
            if bg.clicked() && bg.interact_pointer_pos().is_some_and(|p| !panel.contains(p)) {
                close = true;
            }
            ui.painter().add(egui::epaint::Shadow { offset: vec2(-5.0, 0.0), blur: 20.0, spread: 0.0, color: Color32::from_black_alpha(128) }.as_shape(panel, Rounding::ZERO));
            ui.painter().rect_filled(panel, 0.0, Color32::from_rgb(0x1a, 0x1a, 0x1a));
            ui.painter().line_segment([panel.left_top(), panel.left_bottom()], Stroke::new(1.0, BORDER));

            // baslik (arcadium .settings-header)
            let head = Rect::from_min_size(panel.min, vec2(panel.width(), 60.0));
            ui.painter().rect_filled(head, 0.0, CARD);
            ui.painter().line_segment([head.left_bottom(), head.right_bottom()], Stroke::new(1.0, BORDER));
            ui.painter().text(head.left_center() + vec2(24.0, 0.0), Align2::LEFT_CENTER, t_.settings.to_uppercase(), bold(17.0), Color32::WHITE);
            ui.allocate_new_ui(egui::UiBuilder::new().max_rect(Rect::from_min_size(head.right_top() + vec2(-58.0, 10.0), vec2(45.0, 40.0))), |ui| {
                if win_button(ui, WinIcon::Cross, t_.close).clicked() {
                    close = true;
                }
            });

            let body = Rect::from_min_max(head.left_bottom() + vec2(20.0, 20.0), panel.max - vec2(14.0, 12.0));
            ui.allocate_new_ui(egui::UiBuilder::new().max_rect(body), |ui| {
                egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
                    ui.set_width(body.width() - 14.0);
                    self.settings_body(ui, ctx);
                });
            });
        });
        if close {
            self.settings_open = false;
        }
        if t < 1.0 {
            ctx.request_repaint();
        }
    }

    /// Hizi aninda uygular: diskteki ayarin yalnizca hiz alanini degistirip yazar. Pencerede kaydedilmemis
    /// tus degisiklikleri varsa onlara dokunmaz; surucu dosya degisince yeni hizi kendisi alir.
    fn apply_speed(&mut self, v: f32) {
        self.cfg.sensitivity = v;
        let path = config::config_path();
        let mut disk = Config::load(&path).unwrap_or_else(|_| self.cfg.clone());
        disk.sensitivity = v;
        match disk.save(&path) {
            Ok(()) => crate::driver::log(&format!("hiz uygulandi: {v:.2}")),
            Err(e) => {
                crate::driver::log(&format!("hiz yazilamadi: {e}"));
                self.status = format!("{}: {e}", self.t().save_failed);
            }
        }
    }

    fn flush_speed(&mut self, ctx: &egui::Context) {
        let Some(t0) = self.speed_pending else { return };
        if ctx.input(|i| i.time) - t0 >= 0.15 {
            self.speed_pending = None;
            self.apply_speed(self.cfg.sensitivity);
        } else {
            ctx.request_repaint_after(std::time::Duration::from_millis(60));
        }
    }

    fn settings_body(&mut self, ui: &mut Ui, ctx: &egui::Context) {
        let t = self.t();

        // bolum: baslik + kart; satirlar arasinda ince cizgi (arcadium details/settings-group)
        fn section(ui: &mut Ui, title: &str, add: impl FnOnce(&mut Ui)) {
            ui.label(egui::RichText::new(title.to_uppercase()).font(bold(12.0)).color(PRIMARY));
            ui.add_space(8.0);
            egui::Frame::none().fill(CARD).stroke(Stroke::new(1.0, BORDER)).rounding(6.0).inner_margin(egui::Margin::symmetric(18.0, 14.0)).show(ui, |ui| {
                ui.set_width(ui.available_width());
                add(ui);
            });
            ui.add_space(22.0);
        }
        // satir: solda baslik + aciklama, sagda kontrol (arcadium .settings-row: 1fr | kontrol)
        fn row(ui: &mut Ui, label: &str, hint: Option<&str>, control_w: f32, control: impl FnOnce(&mut Ui)) {
            ui.horizontal(|ui| {
                let text_w = (ui.available_width() - control_w - 12.0).max(120.0);
                ui.allocate_ui_with_layout(vec2(text_w, 0.0), egui::Layout::top_down(egui::Align::Min), |ui| {
                    ui.set_width(text_w);
                    ui.label(egui::RichText::new(label).size(14.0).color(TEXT));
                    if let Some(h) = hint {
                        ui.add(egui::Label::new(egui::RichText::new(h).size(12.0).color(MUTED)).wrap());
                    }
                });
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), control);
            });
        }
        fn divider(ui: &mut Ui) {
            ui.add_space(10.0);
            let r = ui.available_rect_before_wrap();
            ui.painter().line_segment([pos2(r.left(), r.top()), pos2(r.right(), r.top())], Stroke::new(1.0, BORDER));
            ui.add_space(10.0);
        }

        // ---- genel
        let mut lang_pick = None;
        let mut flip_autostart = false;
        section(ui, t.sec_general, |ui| {
            row(ui, t.language, None, 110.0, |ui| {
                for l in [Lang::En, Lang::Tr] {
                    let on = self.lang == l;
                    let (r, resp) = ui.allocate_exact_size(vec2(48.0, 28.0), Sense::click());
                    let hov = resp.hovered();
                    ui.painter().rect(r, 4.0, if on { PRIMARY } else if hov { Color32::from_white_alpha(20) } else { Color32::TRANSPARENT }, Stroke::new(1.0, if on { PRIMARY } else { BORDER }));
                    ui.painter().text(r.center(), Align2::CENTER_CENTER, if l == Lang::Tr { "TR" } else { "EN" }, bold(12.5), if on { Color32::BLACK } else { MUTED });
                    if resp.on_hover_cursor(CursorIcon::PointingHand).clicked() && !on {
                        lang_pick = Some(l);
                    }
                }
            });
            divider(ui);
            row(ui, t.start_with_windows, Some(t.start_hint), 60.0, |ui| {
                flip_autostart = toggle(ui, self.autostart).clicked();
            });
        });
        if let Some(l) = lang_pick {
            self.lang = l;
            i18n::save(l);
            ctx.send_viewport_cmd(egui::ViewportCommand::Title(l.t().window_title.into()));
        }
        if flip_autostart {
            if let Err(e) = sys::set_autostart(!self.autostart) {
                self.status = e;
            }
            self.autostart = sys::autostart_enabled();
        }

        // ---- fare: imlec hizi (aninda uygulanir)
        let mut speed = self.cfg.sensitivity;
        let mut commit = false;
        section(ui, t.sec_mouse, |ui| {
            if !self.dpi_synced && self.dpi.is_some() {
                ui.label(egui::RichText::new(t.dpi_unsynced).size(13.0).color(WARN));
                ui.add_space(8.0);
            }
            row(ui, t.dpi_level, Some(t.dpi_hint), 4.0 * 46.0, |ui| {
                // sagdan sola dizilir: kutulari 4..1 sirasiyla degil, ters cevirmemek icin soldan-saga alt duzen
                ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| {
                    ui.spacing_mut().item_spacing.x = 6.0;
                    self.dpi_meter(ui, true, vec2(40.0, 26.0));
                });
            });
            divider(ui);
            row(ui, t.speed, None, 150.0, |ui| {
                if ui.add_enabled(speed != 1.0, egui::Button::new(egui::RichText::new(t.reset).size(12.0)).fill(BORDER)).clicked() {
                    speed = 1.0;
                    commit = true;
                }
                ui.add_space(8.0);
                ui.label(egui::RichText::new(format!("{speed:.2}×")).monospace().size(15.0).color(PRIMARY));
            });
            ui.add_space(8.0);
            commit |= slider(ui, &mut speed, config::SENS_MIN, config::SENS_MAX, 0.05, ui.available_width());
            ui.horizontal(|ui| {
                ui.label(egui::RichText::new(format!("{:.2}×", config::SENS_MIN)).monospace().size(11.0).color(Color32::from_gray(0x66)));
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.label(egui::RichText::new(format!("{:.2}×", config::SENS_MAX)).monospace().size(11.0).color(Color32::from_gray(0x66)));
                });
            });
            ui.add_space(4.0);
            ui.add(egui::Label::new(egui::RichText::new(t.speed_hint).size(12.0).color(MUTED)).wrap());
        });
        if commit {
            // oynatma 150 ms durunca diske yazilir (update() -> flush_speed); her karede yazilmaz
            self.cfg.sensitivity = speed;
            self.speed_pending = Some(ctx.input(|i| i.time));
        }

        // ---- profil
        section(ui, t.sec_profile, |ui| {
            ui.label(egui::RichText::new(t.profile_hint).size(12.5).color(MUTED));
            ui.add_space(12.0);
            ui.horizontal(|ui| {
                if button(ui, t.open_pr0, Kind::Normal).clicked() {
                    if let Some(p) = rfd::FileDialog::new().add_filter(t.profile_filter, &["pr0"]).pick_file() {
                        let name = p.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
                        self.load(pr0::load(&p), &name);
                    }
                }
                if button(ui, t.import, Kind::Normal).clicked() {
                    if let Some(p) = rfd::FileDialog::new().add_filter(t.config_filter, &["json"]).pick_file() {
                        let name = p.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
                        self.load(Config::load(&p), &name);
                    }
                }
                if button(ui, t.export, Kind::Normal).clicked() {
                    if let Some(p) = rfd::FileDialog::new().add_filter(t.config_filter, &["json"]).set_file_name("mmo7_profile.json").save_file() {
                        self.status = match self.cfg.save(&p) {
                            Ok(()) => format!("{}: {}", t.exported, p.display()),
                            Err(e) => format!("{}: {e}", t.export_failed),
                        };
                    }
                }
            });
        });

        // ---- surucu: durum + onarim
        use crate::installer::State;
        let (msg, col) = match self.drv_state {
            _ if self.install.is_some() => (t.installing, WARN),
            State::Ready => (t.drv_ready, PRIMARY),
            State::NeedsSetup => (t.drv_needs, WARN),
            State::Missing => (t.drv_missing, DANGER),
        };
        let mut reinstall = false;
        section(ui, t.sec_driver, |ui| {
            ui.horizontal(|ui| {
                ui.set_min_height(32.0); // dugme yuksekligi: yazi ve nokta dikeyde ortalansin
                let (d, _) = ui.allocate_exact_size(vec2(10.0, 32.0), Sense::hover());
                ui.painter().circle_filled(d.center(), 4.0, col);
                ui.label(egui::RichText::new(msg).size(13.5).color(col));
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.add_enabled_ui(self.drv_state != State::Missing && self.install.is_none(), |ui| {
                        let label = if self.drv_state == State::Ready { t.reinstall } else { t.auto_install };
                        reinstall = button(ui, label, Kind::Normal).clicked();
                    });
                });
            });
        });
        if reinstall {
            self.start_install();
        }

        // ---- hakkinda
        section(ui, t.sec_about, |ui| {
            ui.horizontal(|ui| {
                if let Some(tex) = &self.logo {
                    let (r, _) = ui.allocate_exact_size(vec2(76.0, 76.0), Sense::hover());
                    ui.painter().image(tex.id(), r, Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), Color32::WHITE);
                }
                ui.add_space(12.0);
                ui.vertical(|ui| {
                    ui.horizontal(|ui| {
                        ui.label(egui::RichText::new(t.window_title).font(bold(16.0)).color(Color32::WHITE));
                        ui.label(egui::RichText::new(format!("v{}", env!("CARGO_PKG_VERSION"))).monospace().size(12.0).color(PRIMARY));
                    });
                    ui.add_space(2.0);
                    ui.add(egui::Label::new(egui::RichText::new(t.about_text).size(12.5).color(MUTED)).wrap());
                    ui.add_space(4.0);
                    ui.label(egui::RichText::new("VID 0738  ·  PID 1713").monospace().size(11.0).color(Color32::from_gray(0x5c)));
                });
            });
        });
    }

    fn capture_modal(&mut self, ctx: &egui::Context) {
        let Some(cap) = &self.capture else { return };
        ctx.request_repaint_after(std::time::Duration::from_millis(30));
        if let Some(text) = CAPTURED.lock().unwrap().take() {
            let (mode, slot) = (cap.mode, cap.slot.clone());
            self.capture = None; // pencere prosedurunu geri koyar
            if let Some(code) = text.strip_prefix('?') {
                self.status = format!("{} ({code})", self.t().unsupported_key);
            } else {
                self.set(mode, &slot, text);
            }
            return;
        }
        let t = self.t();
        let (title, current) = (cap.title.clone(), self.get(cap.mode, &cap.slot));
        let (mut cancel, mut clear) = (false, false);
        let pulse = (ctx.input(|i| i.time) * 3.0).sin() as f32 * 0.5 + 0.5;
        Self::modal(ctx, "capture", vec2(440.0, 250.0), |ui| {
            ui.label(egui::RichText::new(t.assign_key.to_uppercase()).font(bold(12.0)).color(PRIMARY));
            ui.add_space(4.0);
            ui.label(egui::RichText::new(title).font(bold(20.0)).color(Color32::WHITE));
            ui.add_space(10.0);
            ui.label(egui::RichText::new(t.press_combo).size(13.5).color(MUTED));
            ui.add_space(12.0);
            let (r, _) = ui.allocate_exact_size(vec2(200.0, 4.0), Sense::hover());
            ui.painter().rect_filled(r, 2.0, BORDER);
            ui.painter().rect_filled(Rect::from_min_size(r.min, vec2(r.width() * (0.25 + 0.75 * pulse), 4.0)), 2.0, PRIMARY);
            ui.add_space(10.0);
            if !current.is_empty() {
                ui.label(egui::RichText::new(format!("{}: {}", t.current, current.to_uppercase())).monospace().color(PRIMARY));
            }
            ui.add_space(12.0);
            ui.horizontal(|ui| {
                ui.add_space((ui.available_width() - 200.0).max(0.0) / 2.0);
                cancel = button(ui, t.cancel, Kind::Normal).clicked();
                ui.add_enabled_ui(!current.is_empty(), |ui| clear = button(ui, t.clear, Kind::Normal).clicked());
            });
        });
        if cancel || clear {
            let (mode, slot) = (cap.mode, cap.slot.clone());
            self.capture = None;
            if clear {
                self.set(mode, &slot, String::new());
            }
        }
    }

    fn close_modal(&mut self, ctx: &egui::Context) {
        if !self.confirm_close {
            return;
        }
        let t = self.t();
        let (mut save, mut quit, mut cancel) = (false, false, false);
        Self::modal(ctx, "close", vec2(460.0, 190.0), |ui| {
            ui.label(egui::RichText::new(t.quit_title).font(bold(18.0)).color(Color32::WHITE));
            ui.add_space(8.0);
            ui.label(egui::RichText::new(t.quit_question).color(MUTED));
            ui.add_space(22.0);
            ui.horizontal(|ui| {
                ui.add_space(8.0);
                save = button(ui, t.save_quit, Kind::Primary).clicked();
                quit = button(ui, t.quit_nosave, Kind::Normal).clicked();
                cancel = button(ui, t.cancel, Kind::Normal).clicked();
            });
        });
        if save {
            self.save();
            if !self.dirty {
                ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            }
        }
        if quit {
            self.dirty = false;
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
        }
        if cancel {
            self.confirm_close = false;
        }
    }
}

/// Cercevesiz pencere: kenarlardan yeniden boyutlandirma.
fn resize_edges(ctx: &egui::Context) {
    if ctx.input(|i| i.viewport().maximized.unwrap_or(false)) {
        return;
    }
    let Some(p) = ctx.input(|i| i.pointer.hover_pos()) else { return };
    let r = ctx.screen_rect();
    let m = 6.0;
    let (l, rt, t, b) = (p.x - r.left() < m, r.right() - p.x < m, p.y - r.top() < m, r.bottom() - p.y < m);
    use egui::viewport::ResizeDirection as D;
    let dir = match (l, rt, t, b) {
        (true, _, true, _) => D::NorthWest,
        (_, true, true, _) => D::NorthEast,
        (true, _, _, true) => D::SouthWest,
        (_, true, _, true) => D::SouthEast,
        (true, ..) => D::West,
        (_, true, ..) => D::East,
        (_, _, true, _) => D::North,
        (_, _, _, true) => D::South,
        _ => return,
    };
    ctx.set_cursor_icon(match dir {
        D::NorthWest | D::SouthEast => CursorIcon::ResizeNwSe,
        D::NorthEast | D::SouthWest => CursorIcon::ResizeNeSw,
        D::West | D::East => CursorIcon::ResizeHorizontal,
        _ => CursorIcon::ResizeVertical,
    });
    if ctx.input(|i| i.pointer.primary_pressed()) {
        ctx.send_viewport_cmd(egui::ViewportCommand::BeginResize(dir));
    }
}

impl eframe::App for App {
    fn clear_color(&self, _: &egui::Visuals) -> [f32; 4] {
        BG.to_normalized_gamma_f32()
    }

    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        if ctx.input(|i| i.viewport().close_requested()) && self.dirty && !self.confirm_close {
            ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
            self.confirm_close = true;
        }
        let running = sys::driver_running();
        self.poll_live(running);
        ctx.request_repaint_after(std::time::Duration::from_millis(50));
        self.tab = self.tab.min(self.cfg.modes.len() - 1);
        let blocked = self.capture.is_some() || self.confirm_close || self.settings_open;

        egui::TopBottomPanel::top("title").exact_height(60.0).frame(egui::Frame::none().fill(BAR)).show(ctx, |ui| {
            ui.add_enabled_ui(!blocked, |ui| self.title_bar(ui, ctx));
        });
        egui::TopBottomPanel::top("tools").exact_height(58.0).frame(egui::Frame::none().fill(STRIP)).show(ctx, |ui| {
            ui.add_enabled_ui(!blocked, |ui| self.tool_bar(ui, running));
        });
        self.poll_driver_state(ctx.input(|i| i.time));
        if self.drv_state != crate::installer::State::Ready || self.install.is_some() {
            egui::TopBottomPanel::top("setup").exact_height(56.0).frame(egui::Frame::none().fill(BG)).show(ctx, |ui| {
                ui.add_enabled_ui(!blocked, |ui| self.setup_banner(ui));
            });
        }
        egui::TopBottomPanel::bottom("status").exact_height(30.0).frame(egui::Frame::none().fill(Color32::from_rgb(0x1c, 0x1c, 0x1c))).show(ctx, |ui| {
            self.status_bar(ui, running);
        });
        egui::CentralPanel::default().frame(egui::Frame::none().fill(BG)).show(ctx, |ui| {
            ui.add_enabled_ui(!blocked, |ui| self.main_area(ui));
        });

        self.settings_panel(ctx);
        self.flush_speed(ctx);
        self.capture_modal(ctx);
        self.close_modal(ctx);

        // pencere kenarligi + kenardan boyutlandirma
        let screen = ctx.screen_rect();
        ctx.layer_painter(LayerId::new(Order::Foreground, Id::new("frame"))).rect_stroke(screen.shrink(0.5), 0.0, Stroke::new(1.0, BORDER));
        if !blocked {
            resize_edges(ctx);
        }
    }
}

pub fn run() -> Result<(), String> {
    let (rgba, w, h) = sys::icon_rgba();
    let title = i18n::load().t().window_title;
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title(title)
            .with_decorations(false)
            .with_inner_size([1280.0, 820.0])
            .with_min_inner_size([1100.0, 660.0])
            .with_icon(egui::IconData { rgba, width: w, height: h }),
        ..Default::default()
    };
    eframe::run_native(title, options, Box::new(|cc| Ok(Box::new(App::new(&cc.egui_ctx))))).map_err(|e| e.to_string())
}
