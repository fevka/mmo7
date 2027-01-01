//! Ayar penceresi (arcadium tarzi siyah arayuz): blueprint fare cizimi uzerinde tus atama,
//! .pr0 / .json ice-disa aktarma, canli tus testi, TR/EN. Kaydedince surucu yeni ayari kendisi yukler.

use crate::macros;
use crate::config::{self, Config};
use crate::i18n::{self, Lang, T};
use crate::sys;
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

/// Blueprint resmi (2427x1664 koordinat) uzerindeki tus noktalari: (tus, sol sutunda mi, resim koordinati)
const SPOTS: &[(u32, bool, [f32; 2])] = &[
    (23, true, [658.6, 177.3]),
    (3, true, [777.8, 189.9]),
    (21, true, [825.0, 345.0]),
    (5, true, [852.7, 900.1]),
    (6, true, [610.0, 1050.0]),
    (11, true, [893.0, 1125.0]),
    (9, true, [955.0, 1062.0]),
    (13, true, [955.0, 1125.0]),
    (8, true, [640.0, 1370.0]),
    (24, false, [874.1, 257.8]),
    (19, false, [2332.0, -63.0]),
    (22, false, [1123.1, 186.6]),
    (14, false, [1227.4, 702.2]),
    (15, false, [1124.4, 849.9]),
    (4, false, [1195.4, 1015.4]),
    (12, false, [1017.0, 1125.0]),
    (10, false, [955.0, 1188.0]),
    (7, false, [1317.5, 1235.7]),
];
const IMG: [f32; 2] = [2427.0, 1664.0];
/// Cizimde gorunmeyen sag yan tus (19) icin ayri yuvarlak detay cizimi: sag tusun yaninda (merkez, yaricap;
/// resim koordinati). Tusun noktasi detay resmindeki tusun uzerinde.
const SIDE_DETAIL: ([f32; 2], f32) = ([2280.0, -80.0], 300.0);
/// Yakalama penceresinde etkin profilin genel kisayolu icin yuva adi
const HOTKEY: &str = "hotkey";

/// Seffaf zeminli cizim resmi (beyaz ve mavi cizgiler) oldugu gibi yuklenir.
fn drawing_texture(ctx: &egui::Context, name: &str, png: &[u8]) -> Option<egui::TextureHandle> {
    let img = image::load_from_memory(png).ok()?.to_rgba8();
    let ci = egui::ColorImage::from_rgba_unmultiplied([img.width() as usize, img.height() as usize], img.as_raw());
    Some(ctx.load_texture(name, ci, egui::TextureOptions::LINEAR))
}

/// Konumlar resim koordinatinda; cizim degisince eski kayitlar gecersiz, o yuzden dosya adi surumlu.
fn layout_path() -> std::path::PathBuf {
    config::data_dir().join("layout_v2.json")
}

// ---------- tus yakalama: pencerenin kendi tus mesajlari (fiziksel tarama kodu + genisletilmis bayragi) ----------

static CAPTURED: Mutex<Option<String>> = Mutex::new(None);
/// Makro kaydi surerken basilan/birakilan tuslar (None: kayit yok)
static RECORDED: Mutex<Option<Vec<(std::time::Instant, bool, String)>>> = Mutex::new(None);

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
    if let (WM_KEYDOWN | WM_SYSKEYDOWN | WM_KEYUP | WM_SYSKEYUP, Some(rec)) = (msg, RECORDED.lock().unwrap().as_mut()) {
        let down = matches!(msg, WM_KEYDOWN | WM_SYSKEYDOWN);
        // 30. bit: tus zaten basiliydi (klavyenin kendi tekrari)
        if !(down && lparam & (1 << 30) != 0) {
            let name = combo_text(lparam, false, false, false);
            if macros::known(&name) {
                rec.push((std::time::Instant::now(), down, name));
            }
        }
        return 0;
    }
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
    button_w(ui, text, kind, None)
}

/// `width` verilirse dugme o genislikte; yazi sigmazsa once kenar boslugu daralir, sonra dugme genisler
fn button_w(ui: &mut Ui, text: &str, kind: Kind, width: Option<f32>) -> Response {
    let font = FontId::proportional(13.5);
    let w = ui.painter().layout_no_wrap(text.to_string(), font.clone(), TEXT).size().x + 28.0;
    let (rect, resp) = ui.allocate_exact_size(vec2(width.map_or(w, |x| x.max(w - 20.0)), 32.0), Sense::click());
    let on = ui.is_enabled();
    let hov = on && resp.hovered();
    let (fill, fg) = match kind {
        Kind::Primary if on => (if hov { ACCENT } else { PRIMARY }, Color32::BLACK),
        Kind::Primary => (Color32::from_rgb(0x2a, 0x2a, 0x2a), Color32::from_gray(0x66)),
        Kind::Normal => (if hov { Color32::from_rgb(0x44, 0x44, 0x44) } else { BORDER }, if on { Color32::WHITE } else { Color32::from_gray(0x66) }),
    };
    if hov && kind == Kind::Primary {
        ui.painter().add(egui::epaint::Shadow { offset: vec2(0.0, 0.0), blur: 14.0, spread: 0.0, color: glow() }.as_shape(rect, Rounding::same(8.0)));
    }
    ui.painter().rect_filled(rect, 8.0, fill);
    ui.painter().text(rect.center(), Align2::CENTER_CENTER, text, font, fg);
    if on { resp.on_hover_cursor(CursorIcon::PointingHand) } else { resp }
}

/// Satiri esit genislikte dugmelerle doldurur; tiklanan dugmenin sirasi.
fn button_row(ui: &mut Ui, labels: &[&str]) -> Option<usize> {
    let gap = 8.0;
    let w = (ui.available_width() - gap * (labels.len() as f32 - 1.0)) / labels.len() as f32;
    let mut hit = None;
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = gap;
        for (i, l) in labels.iter().enumerate() {
            if button_w(ui, l, Kind::Normal, Some(w)).clicked() {
                hit = Some(i);
            }
        }
    });
    hit
}

/// Solda sabit genislikte ad, sagda satirin kalanini dolduran kontrol: alt alta satirlar ayni hizada durur.
fn pick_row(ui: &mut Ui, label: &str, add: impl FnOnce(&mut Ui, f32)) {
    ui.horizontal(|ui| {
        ui.spacing_mut().interact_size.y = 32.0;
        ui.spacing_mut().item_spacing.x = 0.0;
        let (r, _) = ui.allocate_exact_size(vec2(130.0, 32.0), Sense::hover());
        ui.painter().text(r.left_center(), Align2::LEFT_CENTER, label, FontId::proportional(13.5), MUTED);
        let w = ui.available_width();
        add(ui, w);
    });
}

/// Ust uste iki ok: adimi yukari / asagi tasir (-1 / 1)
fn move_arrows(ui: &mut Ui, up: bool, down: bool, tips: [&str; 2]) -> isize {
    let (rect, _) = ui.allocate_exact_size(vec2(24.0, 32.0), Sense::hover());
    let id = ui.next_auto_id();
    let mut hit = 0;
    for (i, on) in [up, down].into_iter().enumerate() {
        let r = Rect::from_min_size(rect.min + vec2(0.0, i as f32 * 17.0), vec2(24.0, 15.0));
        let resp = ui.interact(r, id.with(i), if on { Sense::click() } else { Sense::hover() });
        let fill = if on && resp.hovered() { Color32::from_rgb(0x44, 0x44, 0x44) } else { BORDER };
        ui.painter().rect_filled(r, 4.0, fill);
        let (c, d) = (r.center(), if i == 0 { -2.0 } else { 2.0 });
        let s = Stroke::new(1.6, if on { Color32::WHITE } else { Color32::from_gray(0x55) });
        ui.painter().add(egui::Shape::line(vec![c + vec2(-4.0, -d), c + vec2(0.0, d), c + vec2(4.0, -d)], s));
        if resp.on_hover_text(tips[i]).clicked() {
            hit = if i == 0 { -1 } else { 1 };
        }
    }
    hit
}

#[derive(Clone, Copy)]
enum Ico {
    Plus,
    Copy,
    Trash,
}

/// Kare ikonlu dugme (button ile ayni renkler); adi ipucunda.
fn icon_button(ui: &mut Ui, ico: Ico, tip: &str) -> Response {
    let (rect, resp) = ui.allocate_exact_size(vec2(32.0, 32.0), Sense::click());
    let on = ui.is_enabled();
    let hov = on && resp.hovered();
    let fill = if hov { Color32::from_rgb(0x44, 0x44, 0x44) } else { BORDER };
    let p = ui.painter();
    p.rect_filled(rect, 8.0, fill);
    let s = Stroke::new(1.6, if on { Color32::WHITE } else { Color32::from_gray(0x66) });
    let c = rect.center();
    match ico {
        Ico::Plus => {
            p.line_segment([c + vec2(-6.0, 0.0), c + vec2(6.0, 0.0)], s);
            p.line_segment([c + vec2(0.0, -6.0), c + vec2(0.0, 6.0)], s);
        }
        Ico::Copy => {
            p.rect_stroke(Rect::from_min_size(c + vec2(-2.5, -7.0), vec2(9.0, 10.0)), 1.5, s);
            let front = Rect::from_min_size(c + vec2(-6.5, -3.0), vec2(9.0, 10.0));
            p.rect_filled(front, 1.5, fill);
            p.rect_stroke(front, 1.5, s);
        }
        Ico::Trash => {
            p.line_segment([c + vec2(-7.0, -4.5), c + vec2(7.0, -4.5)], s);
            p.line_segment([c + vec2(-2.5, -7.0), c + vec2(2.5, -7.0)], s);
            p.add(egui::Shape::line(vec![c + vec2(-5.0, -2.5), c + vec2(-4.0, 7.0), c + vec2(4.0, 7.0), c + vec2(5.0, -2.5)], s));
            p.line_segment([c + vec2(-1.5, -0.5), c + vec2(-1.2, 4.5)], s);
            p.line_segment([c + vec2(1.5, -0.5), c + vec2(1.2, 4.5)], s);
        }
    }
    let resp = resp.on_hover_text(tip);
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

/// Dosyayi salt okunur bellege esler: buyuk CJK yazi tipleri (15-20 MB) kopyalanmaz, yalniz kullanilan
/// sayfalari okunur. Pencere kapanana kadar acik kalir.
fn map_file(path: &str) -> Option<&'static [u8]> {
    use windows_sys::Win32::Foundation::{CloseHandle, GENERIC_READ, INVALID_HANDLE_VALUE};
    use windows_sys::Win32::Storage::FileSystem::{CreateFileW, GetFileSizeEx, FILE_SHARE_READ, OPEN_EXISTING};
    use windows_sys::Win32::System::Memory::{CreateFileMappingW, MapViewOfFile, FILE_MAP_READ, PAGE_READONLY};
    unsafe {
        let file = CreateFileW(sys::wide(path).as_ptr(), GENERIC_READ, FILE_SHARE_READ, std::ptr::null(), OPEN_EXISTING, 0, std::ptr::null_mut());
        if file == INVALID_HANDLE_VALUE {
            return None;
        }
        let mut size = 0i64;
        let map = if GetFileSizeEx(file, &mut size) != 0 && size > 0 {
            CreateFileMappingW(file, std::ptr::null(), PAGE_READONLY, 0, 0, std::ptr::null())
        } else {
            std::ptr::null_mut()
        };
        CloseHandle(file);
        if map.is_null() {
            return None;
        }
        let view = MapViewOfFile(map, FILE_MAP_READ, 0, 0, 0);
        CloseHandle(map); // gorunum acik kaldikca esleme yasar
        (!view.Value.is_null()).then(|| std::slice::from_raw_parts(view.Value as *const u8, size as usize))
    }
}

fn load_fonts(ctx: &egui::Context, lang: Lang) {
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
    // Cince/Japonca harfler Segoe'de yok: Windows'un kendi yazi tipleri yedek olarak sona eklenir. Japoncada
    // ortak Han harfleri Japonca bicimiyle cizilsin diye Yu Gothic once gelir.
    static CJK: std::sync::OnceLock<Vec<(&str, &'static [u8])>> = std::sync::OnceLock::new();
    let cjk = CJK.get_or_init(|| {
        [("yahei", "msyh.ttc"), ("yugothic", "YuGothM.ttc")]
            .into_iter()
            .filter_map(|(name, file)| map_file(&format!("{dir}{file}")).map(|b| (name, b)))
            .collect()
    });
    let mut order: Vec<_> = cjk.iter().collect();
    if lang == Lang::Ja {
        order.reverse();
    }
    for (name, bytes) in order {
        // Yu Gothic harfleri Segoe'ye gore yukarida cizer: ayni satira otursun diye asagi kaydirilir
        let dy = if *name == "yugothic" { 0.2 } else { 0.0 };
        let data = egui::FontData::from_static(bytes).tweak(egui::FontTweak { y_offset_factor: dy, ..Default::default() });
        fonts.font_data.insert(name.to_string(), data);
        fonts.families.entry(FontFamily::Proportional).or_default().push(name.to_string());
        fonts.families.entry(FontFamily::Monospace).or_default().push(name.to_string());
    }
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
    // liste kutulari: dugmelerle ayni renk ve yuvarlaklik, ustune gelince camgobegi kenar
    for (w, fill) in [(&mut v.widgets.inactive, BORDER), (&mut v.widgets.hovered, Color32::from_rgb(0x44, 0x44, 0x44)), (&mut v.widgets.active, Color32::from_rgb(0x44, 0x44, 0x44)), (&mut v.widgets.open, Color32::from_rgb(0x44, 0x44, 0x44))] {
        w.rounding = Rounding::same(8.0);
        w.bg_fill = fill;
        w.weak_bg_fill = fill;
    }
    v.widgets.inactive.bg_stroke = Stroke::new(1.0, Color32::from_white_alpha(18));
    v.widgets.hovered.bg_stroke = Stroke::new(1.0, PRIMARY);
    v.widgets.open.bg_stroke = Stroke::new(1.0, PRIMARY);
    v.menu_rounding = Rounding::same(10.0);
    ctx.set_visuals(v);
    ctx.style_mut(|s| s.spacing.button_padding = vec2(12.0, 6.0));
}

// ---------- uygulama ----------

/// Makro adimi yakalanirken slot "step:3" olur (makro: App::macro_sel)
fn step_slot(slot: &str) -> Option<usize> {
    slot.strip_prefix("step:")?.parse().ok()
}

/// Duzenleyicide acik asama: 0 basinca (yalniz Held), 1 asil adimlar, 2 birakinca
fn stage_mut(m: &mut macros::Macro, stage: usize) -> &mut Vec<String> {
    match stage {
        0 => &mut m.start,
        2 => &mut m.release,
        _ => &mut m.steps,
    }
}

/// Saniye kutusu; deger ms tutulur. Virgullu yazim da kabul edilir.
fn seconds(ui: &mut Ui, ms: &mut u64, unit: &str, w: f32) {
    let mut v = *ms as f64 / 1000.0;
    let drag = egui::DragValue::new(&mut v)
        .range(0.0..=macros::WAIT_MAX as f64 / 1000.0)
        .speed(0.01)
        .max_decimals(3)
        .suffix(format!(" {unit}"))
        .custom_parser(|s| s.replace(',', ".").trim_end_matches(|c: char| !c.is_ascii_digit()).trim().parse().ok());
    if ui.add_sized([w, 32.0], drag).changed() {
        *ms = (v * 1000.0).round() as u64;
    }
}

pub struct App {
    cfg: Config,
    dirty: bool,
    tab: usize,
    status: String,
    capture: Option<Capture>,
    presets_open: bool,
    /// (mod, tus, yazilan isim): tusa isim verme penceresi
    label_edit: Option<(usize, String, String)>,
    macro_sel: String,  // ayarlarda acik olan makro
    macro_stage: usize, // onun acik asamasi (stage_mut)
    rec: Option<Capture>, // klavyeden makro kaydi suruyor
    rec_timed: bool,
    macro_name: String, // onun ad kutusundaki yazi
    confirm_close: bool,
    shared: Option<crate::shared::Shared>,
    live: (u32, Option<usize>), // surucunun bildirdigi basili tuslar ve mod
    dpi: Option<u32>,           // surucunun saydigi DPI kademesi (0 tabanli)
    dpi_synced: bool,           // kullanici gostergeyi farenin gercek kademesine esitledi mi
    tex: Option<egui::TextureHandle>,
    side_tex: Option<egui::TextureHandle>,
    anchors: HashMap<u32, [f32; 2]>,
    edit_anchors: bool,
    lang: Lang,
    drv_state: crate::installer::State,
    next_state_check: f64,
    install: Option<std::sync::Arc<Mutex<Option<Result<u32, String>>>>>, // arka planda suren kurulum / kaldirma
    removing: bool,                                                     // suren is WinUSB kaldirma mi
    profiles: crate::profiles::Profiles,
    profile: String,                   // penceredeki ayarin ait oldugu profil (kaydet buraya yazar)
    active_seen: String,               // en son gorulen etkin profil: tepsiden degisirse fark edilsin
    auto: crate::auto::AutoProfiles,   // otomatik profil kurallari (degisince hemen yazilir)
    name_edit: Option<(String, bool, bool)>, // profil adi kutusu acik: (ad, yeni bos profil mi, imlec kutuya gitsin mi)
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
fn side_text(t: &T, s: crate::auto::SideAction) -> &'static str {
    use crate::auto::SideAction::*;
    match s {
        Picker => t.side_picker,
        Favorites => t.side_favorites,
        Next => t.side_next,
    }
}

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
    let track = Rect::from_center_size(r.center(), vec2(r.width(), 4.0));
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

    /// Her dilin yardim sayfasi ayni bolumlere ve ayni yapiya sahip olmali (ceviride bolum dusmesin).
    #[test]
    fn help_has_every_language_with_same_sections() {
        use crate::i18n::Lang;
        let ids = |body: &str, code: &str| -> Vec<String> {
            body.split(&format!("id=\"{code}-")).skip(1).map(|s| s.split('"').next().unwrap().to_string()).collect()
        };
        let tr = super::HELP_BODIES[0];
        let sections = ids(tr, "tr");
        assert_eq!(sections.len(), 7);
        for (l, body) in Lang::ALL.iter().zip(super::HELP_BODIES) {
            let c = l.code();
            assert!(body.contains(&format!("<div data-l=\"{c}\">")), "{c}");
            assert_eq!(ids(body, c), sections, "{c}: bolumler");
            assert_eq!(body.matches(&format!("href=\"#{c}-")).count(), sections.len(), "{c}: icindekiler");
            for tag in ["<h3", "<tr>", "<li>", "<dt>", "<code>", "<ol>", "<table>"] {
                assert_eq!(body.matches(tag).count(), tr.matches(tag).count(), "{c}: {tag} sayisi");
            }
        }
        assert!(include_str!("../assets/help.html").contains("__BODY__"));
    }
}

/// Yardim sayfasinin dil bolumleri, Lang::ALL sirasiyla.
const HELP_BODIES: [&str; 6] = [
    include_str!("../assets/help/tr.html"),
    include_str!("../assets/help/en.html"),
    include_str!("../assets/help/de.html"),
    include_str!("../assets/help/es.html"),
    include_str!("../assets/help/zh.html"),
    include_str!("../assets/help/ja.html"),
];

/// Yardim sayfasini (exe icine gomulu) veri klasorune yazip tarayicida acar.
fn open_help(lang: Lang) {
    let path = config::data_dir().join("help.html");
    let html = include_str!("../assets/help.html")
        .replace("__BODY__", &HELP_BODIES.concat())
        .replace("__LANG__", lang.code())
        .replace("__LOGO__", &format!("data:image/png;base64,{}", base64(sys::LOGO_256)));
    if std::fs::write(&path, html).is_ok() {
        sys::open(&path);
    }
}

impl App {
    fn new(ctx: &egui::Context) -> App {
        let lang = i18n::load();
        load_fonts(ctx, lang);
        style(ctx);
        let t = lang.t();
        let profiles = crate::profiles::Profiles::standard();
        crate::presets::seed(&profiles);
        let profile = profiles.active();
        let (cfg, status) = match profiles.load(&profile) {
            Ok(c) => (c, format!("{}: {}", t.sec_profile, lang.profile_label(&profile))),
            Err(e) => (Config::default(), format!("{} ({e})", t.settings_bad)),
        };
        let mut anchors: HashMap<u32, [f32; 2]> = SPOTS.iter().map(|&(n, _, at)| (n, at)).collect();
        if let Ok(Ok(saved)) = std::fs::read_to_string(layout_path()).map(|t| serde_json::from_str::<HashMap<u32, [f32; 2]>>(&t)) {
            anchors.extend(saved);
        }
        // eski surumun 19 icin varsayilan noktasi (sag/sol tus arasi, yanlis yer) kayitliysa yenisi gecsin
        App {
            cfg, dirty: false, tab: 0, status, capture: None, presets_open: false, label_edit: None, macro_sel: String::new(), macro_stage: 1, rec: None, rec_timed: true, macro_name: String::new(), confirm_close: false, shared: None, live: (0, None), dpi: None, dpi_synced: false,
            tex: drawing_texture(ctx, "blueprint", include_bytes!("../assets/blueprint.png")), side_tex: drawing_texture(ctx, "side", include_bytes!("../assets/side_detail.png")), anchors, edit_anchors: false, lang,
            drv_state: crate::installer::state(), next_state_check: 0.0, install: None, removing: false,
            active_seen: profile.clone(), profile, profiles, name_edit: None, auto: crate::auto::AutoProfiles::load(),
            settings_open: std::env::args().any(|a| a == "--ayarlar"), speed_pending: None, autostart: sys::autostart_enabled(), logo: logo_texture(ctx),
        }
    }

    /// Surucu durumunu 2 sn'de bir yeniler; suren kurulumun sonucunu toplar.
    fn poll_driver_state(&mut self, now: f64) {
        if let Some(slot) = &self.install {
            let done = slot.lock().unwrap().take();
            if let Some(r) = done {
                let t = self.t();
                let (ok, fail) = if self.removing { (t.remove_ok, t.remove_fail) } else { (t.install_ok, t.install_fail) };
                self.status = match r {
                    Ok(0) => ok.into(),
                    Ok(code) => format!("{fail} ({code}, mmo7_log.txt)"),
                    Err(e) => format!("{fail}: {e}"),
                };
                self.install = None;
                self.next_state_check = 0.0;
            }
        }
        if now >= self.next_state_check {
            self.auto = crate::auto::AutoProfiles::load(); // tepsiden acilip kapatilmis olabilir
            // profil tepsiden degistiyse: kaydedilmemis degisiklik yoksa yeni profili goster
            let active = self.profiles.active();
            if active != self.active_seen {
                self.active_seen = active.clone();
                if !self.dirty && active != self.profile {
                    if let Ok(c) = self.profiles.load(&active) {
                        self.cfg = c;
                        self.profile = active;
                        self.status = format!("{}: {}", self.t().profile_switched, self.lang.profile_label(&self.profile));
                    }
                }
            }
        }
        if now >= self.next_state_check {
            self.next_state_check = now + 2.0;
            self.drv_state = crate::installer::state();
        }
    }

    fn start_install(&mut self) {
        self.start_driver_job(false);
    }

    /// WinUSB kurma (--kur) ya da kaldirma (--kaldir-surucu): yonetici izniyle arka planda.
    fn start_driver_job(&mut self, remove: bool) {
        let slot = std::sync::Arc::new(Mutex::new(None));
        let s = slot.clone();
        let arg = if remove { "--kaldir-surucu" } else { "--kur" };
        std::thread::spawn(move || *s.lock().unwrap() = Some(sys::run_elevated(arg)));
        self.install = Some(slot);
        self.removing = remove;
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

    /// Atanmis degerin ekrandaki yazisi: "CTRL+A" ya da "Makro: Kombo"
    fn key_text(&self, v: &str) -> String {
        match v.strip_prefix(macros::MACRO_PREFIX) {
            Some(name) => format!("{}: {name}", self.t().macro_word),
            None => v.to_uppercase(),
        }
    }

    fn t(&self) -> &'static T {
        self.lang.t()
    }

    fn get(&self, mode: usize, slot: &str) -> String {
        if slot == HOTKEY {
            return self.auto.hotkeys.get(&self.profile).cloned().unwrap_or_default();
        }
        if let Some(i) = step_slot(slot) {
            let stage = self.macro_stage;
            let step = self.cfg.macros.get(&self.macro_sel).and_then(|m| [&m.start, &m.steps, &m.release][stage].get(i));
            return step.map_or("", |s| macros::split_step(s).2).to_string();
        }
        let m = &self.cfg.modes[mode];
        if slot == "on_enter" { m.on_enter.clone() } else { m.keys.get(slot).cloned().unwrap_or_default() }
    }

    fn set(&mut self, mode: usize, slot: &str, value: String) {
        if slot == HOTKEY {
            return self.set_hotkey(value);
        }
        if let Some(i) = step_slot(slot) {
            let stage = self.macro_stage;
            if let Some(s) = self.cfg.macros.get_mut(&self.macro_sel).and_then(|m| stage_mut(m, stage).get_mut(i)) {
                let (kind, ms, _) = macros::split_step(s);
                *s = macros::join_step(kind, ms, &value);
                self.dirty = true;
            }
            return;
        }
        let m = &mut self.cfg.modes[mode];
        if slot == "on_enter" {
            m.on_enter = value;
        } else {
            m.labels.remove(slot); // yeni tus: eski isim artik dogru olmayabilir
            if value.is_empty() {
                m.keys.remove(slot);
            } else {
                m.keys.insert(slot.to_string(), value);
            }
        }
        self.dirty = true;
    }

    /// Etkin profilin genel kisayolu; hemen dosyaya yazilir, tepsi kaydeder.
    fn set_hotkey(&mut self, value: String) {
        if !value.is_empty() && crate::auto::hotkey_parts(&value).is_none() {
            self.status = format!("{} ({})", self.t().hotkey_bad, value.to_uppercase());
            return;
        }
        let mut auto = crate::auto::AutoProfiles::load(); // tepsi de yazmis olabilir (otomatik profil tiki)
        if value.is_empty() {
            auto.hotkeys.remove(&self.profile);
        } else {
            auto.hotkeys.insert(self.profile.clone(), value);
        }
        match auto.save() {
            Ok(()) => self.auto = auto,
            Err(e) => self.status = format!("{}: {e}", self.t().save_failed),
        }
    }

    /// Profil DPI kademesi: profil dosyasina (ve etkinse calisma kopyasina) hemen yazilir; surucu uygular.
    fn apply_precision(&mut self, v: f32) {
        self.cfg.precision = v;
        let mut disk = self.profiles.load(&self.profile).unwrap_or_else(|_| self.cfg.clone());
        disk.precision = v;
        if let Err(e) = self.profiles.save(&self.profile, &disk) {
            self.status = format!("{}: {e}", self.t().save_failed);
        }
    }

    fn apply_dpi(&mut self, d: Option<u32>) {
        self.cfg.dpi = d;
        let mut disk = self.profiles.load(&self.profile).unwrap_or_else(|_| self.cfg.clone());
        disk.dpi = d;
        if let Err(e) = self.profiles.save(&self.profile, &disk) {
            self.status = format!("{}: {e}", self.t().save_failed);
        }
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
        match self.profiles.save(&self.profile, &self.cfg) {
            Ok(()) => {
                self.dirty = false;
                self.status = (if sys::driver_running() { t.saved_running } else { t.saved_stopped }).into();
            }
            Err(e) => self.status = format!("{}: {e}", t.save_failed),
        }
    }

    /// Profile gecer: pencerede kaydedilmemis degisiklik varsa once eski profile kaydedilir.
    fn switch_profile(&mut self, name: &str) {
        if self.dirty {
            self.save();
            if self.dirty {
                return; // kaydedilemedi: durum satirinda hata yaziyor
            }
        }
        match self.profiles.activate(name) {
            Ok(c) => {
                self.cfg = c;
                self.profile = name.to_string();
                self.active_seen = self.profile.clone();
                self.status = format!("{}: {name}", self.t().profile_switched);
            }
            Err(e) => self.status = format!("{name} {}: {e}", self.t().unreadable),
        }
    }

    /// .pr0 / .json dosyasini yeni profil olarak ekleyip ona gecer.
    fn import_profile(&mut self, file: &std::path::Path) {
        match self.profiles.import(file) {
            Ok(name) => {
                self.switch_profile(&name);
                self.status = format!("{}: {name}", self.t().profile_added);
            }
            Err(e) => self.status = format!("{} {}: {e}", file.display(), self.t().unreadable),
        }
    }

    /// Profil adi kutusunun "Tamam"i: yeni bos profil ya da penceredeki ayarin kopyasi.
    fn create_profile(&mut self, wanted: &str, empty: bool) {
        if empty && self.dirty {
            self.save(); // yeni bos profile gecmeden once eldeki degisiklikler kaybolmasin
            if self.dirty {
                return;
            }
        }
        let cfg = if empty { Config::default() } else { self.cfg.clone() };
        match self.profiles.create(wanted, &cfg) {
            Ok(name) => {
                self.dirty = false; // degisiklikler yeni profilde; eskisi oldugu gibi kalir
                self.switch_profile(&name);
                self.status = format!("{}: {name}", self.t().profile_added);
            }
            Err(e) => self.status = format!("{}: {e}", self.t().save_failed),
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
        let before = self.live.1;
        self.live = self.shared.as_ref().map_or((0, None), |s| s.get());
        // farede mod degisince o modun sekmesi acilsin; yalniz degisim aninda, elle sekme secmek serbest kalsin
        if let Some(m) = self.live.1.filter(|&m| Some(m) != before && m < self.cfg.modes.len()) {
            if self.capture.is_none() && self.rec.is_none() {
                self.tab = m;
            }
        }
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
        match btn { 3 => t.normal_middle, 4 => t.normal_back, 5 => t.normal_forward, 23 | 24 => t.normal_scroll, 13 => t.normal_precision, 19 => side_text(t, self.auto.side_button), _ => t.empty }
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
            // logo yazisi: "M.M.O." beyaz, "7" camgobegi (orijinal kutudaki gibi noktali yazim)
            let p = ui.painter();
            let g1 = p.layout_no_wrap("M.M.O.".into(), bold(24.0), Color32::WHITE);
            let g2 = p.layout_no_wrap("7".into(), bold(24.0), PRIMARY);
            let (r, _) = ui.allocate_exact_size(vec2(g1.size().x + 2.0 + g2.size().x, 40.0), Sense::hover());
            let y = r.center().y - g1.size().y / 2.0;
            ui.painter().galley(pos2(r.left(), y), g1.clone(), Color32::WHITE);
            ui.painter().galley(pos2(r.left() + g1.size().x + 2.0, y), g2, PRIMARY);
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
                    sys::start_driver();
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
        let mode = format!("{}  ·  {}", self.lang.profile_label(&self.profile).to_uppercase(), self.mode_name(self.tab).to_uppercase());
        p.text(pos2(tb.left() + 10.0, (r2 + tb.bottom()) / 2.0), Align2::LEFT_CENTER, mode, bold(12.0), PRIMARY);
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
        // sigdirilan alan: cizim + resmin disina tasan sag yan tus detayi
        let ([dx, dy], dr) = SIDE_DETAIL;
        let (x0, y0, x1) = (0.0f32.min(dx - dr), 0.0f32.min(dy - dr), IMG[0].max(dx + dr));
        let span = vec2(x1 - x0, IMG[1] - y0);
        let scale = (inner.width() / span.x).min(inner.height() / span.y).max(0.05);
        let all = Rect::from_center_size(inner.center(), span * scale);
        let img = Rect::from_min_size(all.min - vec2(x0, y0) * scale, vec2(IMG[0], IMG[1]) * scale);
        dimension(&painter, pos2(img.left(), img.bottom() + 16.0), pos2(img.right(), img.bottom() + 16.0), "L");
        dimension(&painter, pos2(img.left() - 22.0, img.top()), pos2(img.left() - 22.0, img.bottom()), "H");
        if let Some(tex) = &self.tex {
            painter.image(tex.id(), img, Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), Color32::WHITE);
        }
        let to_screen = |p: [f32; 2]| pos2(img.left() + p[0] * scale, img.top() + p[1] * scale);
        if let Some(tex) = &self.side_tex {
            // resimde gorunmeyen sag yan tus: sag tusun yaninda ayri yuvarlak detay cizimi
            let ([cx, cy], r) = SIDE_DETAIL;
            let rect = Rect::from_min_max(to_screen([cx - r, cy - r]), to_screen([cx + r, cy + r]));
            painter.image(tex.id(), rect, Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), Color32::WHITE);
            // iki kisa satir: tek satir sag tusun cizgisinin ustune tasiyor
            painter.text(rect.right_bottom() + vec2(0.0, 4.0), Align2::RIGHT_TOP, "DETAIL A", FontId::monospace(10.5), DRAW_TEXT);
            painter.text(rect.right_bottom() + vec2(0.0, 18.0), Align2::RIGHT_TOP, "R SIDE", FontId::monospace(10.5), DRAW_TEXT);
        }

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
                let (val, col) = if v.is_empty() { (self.empty_text(btn).to_string(), Color32::from_gray(0x66)) } else { (self.key_text(&v), PRIMARY) };
                match self.cfg.modes[mode].labels.get(&btn.to_string()).filter(|_| !v.is_empty()) {
                    Some(l) => {
                        painter.text(rect.left_bottom() + vec2(12.0, -9.0), Align2::LEFT_BOTTOM, l, FontId::proportional(13.5), PRIMARY);
                        painter.text(rect.right_bottom() + vec2(-12.0, -9.0), Align2::RIGHT_BOTTOM, val, FontId::monospace(12.0), MUTED);
                    }
                    None => {
                        painter.text(rect.left_bottom() + vec2(12.0, -9.0), Align2::LEFT_BOTTOM, val, FontId::monospace(13.0), col);
                    }
                }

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
        let w = 640.0f32.min(screen.width() - 40.0);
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
        let mut disk = self.profiles.load(&self.profile).unwrap_or_else(|_| self.cfg.clone());
        disk.sensitivity = v;
        match self.profiles.save(&self.profile, &disk) {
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
            row(ui, t.language, None, 160.0, |ui| {
                ui.spacing_mut().interact_size.y = 32.0;
                egui::ComboBox::from_id_salt("lang")
                    .width(160.0)
                    .selected_text(egui::RichText::new(self.lang.native()).font(bold(14.0)).color(PRIMARY))
                    .show_ui(ui, |ui| {
                        for l in Lang::ALL {
                            if ui.selectable_label(self.lang == l, egui::RichText::new(l.native()).size(14.0)).clicked() && self.lang != l {
                                lang_pick = Some(l);
                            }
                        }
                    });
            });
            divider(ui);
            row(ui, t.start_with_windows, Some(t.start_hint), 60.0, |ui| {
                flip_autostart = toggle(ui, self.autostart).clicked();
            });
        });
        if let Some(l) = lang_pick {
            self.lang = l;
            i18n::save(l);
            load_fonts(ctx, l); // Cince/Japonca icin yazi tipi sirasi degisir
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
        let mut dpi_pick: Option<Option<u32>> = None;
        let mut precision_pick: Option<f32> = None;
        section(ui, t.sec_mouse, |ui| {
            if !self.dpi_synced && self.dpi.is_some() {
                ui.label(egui::RichText::new(t.dpi_unsynced).size(13.0).color(WARN));
                ui.add_space(8.0);
            }
            row(ui, t.dpi_level, None, 160.0, |ui| {
                // sagdan sola dizilir: kutulari 4..1 sirasiyla degil, ters cevirmemek icin soldan-saga alt duzen
                // toplam 160: alttaki listelerle ayni genislik
                ui.allocate_ui_with_layout(vec2(160.0, 28.0), egui::Layout::left_to_right(egui::Align::Center), |ui| {
                    ui.spacing_mut().item_spacing.x = 6.0;
                    self.dpi_meter(ui, !self.dpi_synced, vec2(35.5, 28.0)); // okunamadiysa tiklayip duzeltilir
                });
            });
            divider(ui);
            row(ui, t.profile_dpi, Some(t.profile_dpi_hint), 170.0, |ui| {
                use crate::shared::DPI_LEVELS;
                let text = |d: Option<u32>| d.map_or(t.dpi_keep.to_string(), |l| format!("{}/{DPI_LEVELS}", l + 1));
                ui.spacing_mut().interact_size.y = 32.0;
                egui::ComboBox::from_id_salt("profile_dpi").width(160.0).selected_text(text(self.cfg.dpi)).show_ui(ui, |ui| {
                    for d in std::iter::once(None).chain((0..DPI_LEVELS).map(Some)) {
                        if ui.selectable_label(self.cfg.dpi == d, text(d)).clicked() && self.cfg.dpi != d {
                            dpi_pick = Some(d);
                        }
                    }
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
            divider(ui);
            row(ui, t.precision, Some(t.precision_hint), 170.0, |ui| {
                ui.spacing_mut().interact_size.y = 32.0;
                let text = |v: f32| format!("{:.0}%", v * 100.0);
                egui::ComboBox::from_id_salt("precision").width(160.0).selected_text(text(self.cfg.precision)).show_ui(ui, |ui| {
                    for v in config::PRECISION_STEPS {
                        if ui.selectable_label(self.cfg.precision == v, text(v)).clicked() && self.cfg.precision != v {
                            precision_pick = Some(v);
                        }
                    }
                });
            });
        });
        if let Some(d) = dpi_pick {
            self.apply_dpi(d);
        }
        if let Some(v) = precision_pick {
            self.apply_precision(v);
        }
        if commit {
            // oynatma 150 ms durunca diske yazilir (update() -> flush_speed); her karede yazilmaz
            self.cfg.sensitivity = speed;
            self.speed_pending = Some(ctx.input(|i| i.time));
        }

        // ---- profil
        let names = self.profiles.list();
        let mut pick: Option<String> = None;
        let mut import: Option<std::path::PathBuf> = None;
        let (mut new_empty, mut save_as, mut delete, mut edit_ok, mut edit_cancel) = (false, false, false, false, false);
        let (mut set_hotkey, mut clear_hotkey) = (false, false);
        let (mut toggle_fav, mut new_side) = (false, None::<crate::auto::SideAction>);
        let is_fav = self.auto.favorites.iter().any(|f| f.eq_ignore_ascii_case(&self.profile));
        let side = self.auto.side_button;
        let hotkey = self.get(0, HOTKEY);
        section(ui, t.sec_profile, |ui| {
            ui.label(egui::RichText::new(t.profile_hint).size(12.5).color(MUTED));
            ui.add_space(12.0);
            ui.horizontal(|ui| {
                ui.spacing_mut().interact_size.y = 32.0; // liste kutusu dugmelerle ayni boyda ve hizada olsun
                ui.spacing_mut().item_spacing.x = 8.0;
                let combo_w = ui.available_width() - 3.0 * (32.0 + 8.0);
                egui::ComboBox::from_id_salt("profile")
                    .width(combo_w)
                    .height(320.0)
                    .selected_text(egui::RichText::new(self.lang.profile_label(&self.profile)).font(bold(14.0)).color(PRIMARY))
                    .show_ui(ui, |ui| {
                        for n in &names {
                            if ui.selectable_label(*n == self.profile, egui::RichText::new(self.lang.profile_label(n)).size(14.0)).clicked() && *n != self.profile {
                                pick = Some(n.clone());
                            }
                        }
                    });
                new_empty = icon_button(ui, Ico::Plus, t.new_profile).clicked();
                save_as = icon_button(ui, Ico::Copy, t.save_as).clicked();
                ui.add_enabled_ui(names.len() > 1, |ui| delete = icon_button(ui, Ico::Trash, t.delete).clicked());
            });
            if let Some((name, _, focus)) = &mut self.name_edit {
                ui.add_space(10.0);
                ui.horizontal(|ui| {
                    ui.label(egui::RichText::new(t.profile_name).size(13.0).color(MUTED));
                    let r = ui.add(egui::TextEdit::singleline(name).desired_width(240.0).font(FontId::proportional(14.0)));
                    if std::mem::take(focus) {
                        r.request_focus();
                    }
                    let enter = r.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
                    edit_ok = button(ui, t.ok, Kind::Primary).clicked() || enter;
                    edit_cancel = button(ui, t.cancel, Kind::Normal).clicked();
                });
            }
            ui.add_space(10.0);
            match button_row(ui, &[t.open_pr0, t.import, t.export, t.open_folder]) {
                Some(0) => import = rfd::FileDialog::new().add_filter(t.profile_filter, &["pr0"]).pick_file(),
                Some(1) => import = rfd::FileDialog::new().add_filter(t.config_filter, &["json"]).pick_file(),
                Some(2) => {
                    if let Some(p) = rfd::FileDialog::new().add_filter(t.config_filter, &["json"]).set_file_name("mmo7_profile.json").save_file() {
                        self.status = match self.cfg.save(&p) {
                            Ok(()) => format!("{}: {}", t.exported, p.display()),
                            Err(e) => format!("{}: {e}", t.export_failed),
                        };
                    }
                }
                Some(_) => sys::open(&self.profiles.dir()),
                None => {}
            }
        });
        // secili profilin kendi ayarlari
        section(ui, &format!("{} · {}", t.sec_this_profile, self.lang.profile_label(&self.profile)), |ui| {
            // solda ad + aciklama, sagda (sagdan sola) dugmeler ve o anki kisayol
            row(ui, t.hotkey, Some(t.hotkey_hint), 240.0, |ui| {
                ui.spacing_mut().interact_size.y = 32.0;
                ui.add_enabled_ui(!hotkey.is_empty(), |ui| clear_hotkey = button(ui, t.clear, Kind::Normal).clicked());
                set_hotkey = button(ui, t.set_key, Kind::Normal).clicked();
                ui.add_space(6.0);
                let (text, col) = if hotkey.is_empty() { (t.hotkey_none.to_string(), MUTED) } else { (hotkey.to_uppercase(), PRIMARY) };
                ui.label(egui::RichText::new(text).font(bold(14.0)).color(col));
            });
            divider(ui);
            row(ui, t.favorite, Some(t.favorite_hint), 60.0, |ui| {
                toggle_fav = toggle(ui, is_fav).clicked();
            });
        });
        section(ui, t.side_button, |ui| {
            row(ui, t.side_button_hint, None, 250.0, |ui| {
                ui.spacing_mut().interact_size.y = 32.0;
                egui::ComboBox::from_id_salt("side_button").width(240.0).selected_text(side_text(t, side)).show_ui(ui, |ui| {
                    use crate::auto::SideAction::*;
                    for s in [Picker, Favorites, Next] {
                        if ui.selectable_label(s == side, side_text(t, s)).clicked() {
                            new_side = Some(s);
                        }
                    }
                });
            });
        });
        if set_hotkey {
            let title = format!("{} · {}", t.hotkey, self.lang.profile_label(&self.profile));
            self.start_capture(0, HOTKEY, title);
        }
        if clear_hotkey {
            self.set_hotkey(String::new());
        }
        if toggle_fav || new_side.is_some_and(|s| s != side) {
            let mut auto = self.auto.clone();
            if toggle_fav {
                match auto.favorites.iter().position(|f| f.eq_ignore_ascii_case(&self.profile)) {
                    Some(i) => drop(auto.favorites.remove(i)),
                    None => auto.favorites.push(self.profile.clone()),
                }
            }
            auto.side_button = new_side.unwrap_or(side);
            match auto.save() {
                Ok(()) => self.auto = auto,
                Err(e) => self.status = format!("{}: {e}", t.save_failed),
            }
        }
        if let Some(n) = pick {
            self.switch_profile(&n);
        }
        if let Some(p) = import {
            self.import_profile(&p);
        }
        if new_empty {
            self.name_edit = Some((String::new(), true, true));
        } else if save_as {
            self.name_edit = Some((self.profile.clone(), false, true)); // ayni ad: sonuna (2) eklenir
        }
        if edit_ok {
            if let Some((name, empty, _)) = self.name_edit.take() {
                self.create_profile(&name, empty);
            }
        } else if edit_cancel {
            self.name_edit = None;
        }
        if delete {
            let sure = rfd::MessageDialog::new()
                .set_title(t.delete)
                .set_description(t.delete_question.replace("{}", self.lang.profile_label(&self.profile)))
                .set_buttons(rfd::MessageButtons::YesNo)
                .show()
                == rfd::MessageDialogResult::Yes;
            if sure {
                match self.profiles.delete(&self.profile) {
                    Ok(_) => {
                        let gone = std::mem::take(&mut self.profile);
                        // ona bagli otomatik kurallar ve kisayol kalmasin (yoksa tepsi bosuna dener, kisayol
                        // tusu yakalamaya devam eder, ayni adla acilan yeni profil bunlari devralir)
                        let mut auto = crate::auto::AutoProfiles::load();
                        if auto.forget_profile(&gone) {
                            match auto.save() {
                                Ok(()) => self.auto = auto,
                                Err(e) => crate::driver::log(&format!("otomatik kurallar yazilamadi: {e}")),
                            }
                        }
                        self.profile = self.profiles.active();
                        self.active_seen = self.profile.clone();
                        self.cfg = self.profiles.load(&self.profile).unwrap_or_default();
                        self.dirty = false;
                        self.status = format!("{}: {gone}", t.profile_deleted);
                    }
                    Err(e) => self.status = format!("{}: {e}", t.save_failed),
                }
            }
        }

        // ---- makrolar: profilin parcasi, digerleri gibi Kaydet ile yazilir
        let mut list = self.cfg.macros.clone();
        if !list.contains_key(&self.macro_sel) {
            self.macro_sel = list.keys().next().cloned().unwrap_or_default();
            self.macro_name = self.macro_sel.clone();
        }
        let mut sel = self.macro_sel.clone();
        let (mut add, mut del, mut rename) = (false, false, false);
        let mut grab: Option<usize> = None;
        let mut record = false;
        section(ui, t.sec_macros, |ui| {
            ui.add(egui::Label::new(egui::RichText::new(t.macros_hint).size(12.0).color(MUTED)).wrap());
            ui.add_space(8.0);
            ui.horizontal(|ui| {
                ui.spacing_mut().interact_size.y = 32.0;
                ui.spacing_mut().item_spacing.x = 8.0;
                let w = ui.available_width() - 80.0;
                let text = if sel.is_empty() { t.macro_none } else { sel.as_str() }.to_string();
                egui::ComboBox::from_id_salt("macro_sel").width(w).selected_text(text).show_ui(ui, |ui| {
                    for n in list.keys() {
                        ui.selectable_value(&mut sel, n.clone(), n);
                    }
                });
                add = icon_button(ui, Ico::Plus, t.macro_new).clicked();
                ui.add_enabled_ui(!sel.is_empty(), |ui| del = icon_button(ui, Ico::Trash, t.macro_delete).clicked());
            });
            // secim bu karede degistiyse duzenleyici bir sonraki karede acilir
            let Some(m) = list.get_mut(&sel).filter(|_| sel == self.macro_sel) else { return };
            divider(ui);
            // iki esit sutun: ustte ad, altinda kutu
            use macros::{Kind as Step, Repeat::*};
            let cap = |ui: &mut Ui, text: &str| {
                ui.label(egui::RichText::new(text).size(12.5).color(MUTED));
                ui.spacing_mut().interact_size.y = 32.0;
            };
            ui.columns(2, |c| {
                cap(&mut c[0], t.macro_name);
                let w = c[0].available_width();
                let edit = egui::TextEdit::singleline(&mut self.macro_name).char_limit(40).margin(vec2(10.0, 8.0)).vertical_align(egui::Align::Center);
                rename = c[0].add_sized([w, 32.0], edit).lost_focus();
                cap(&mut c[1], t.macro_repeat);
                let text = |r| match r { Once => t.repeat_once, Held => t.repeat_held, Toggle => t.repeat_toggle };
                egui::ComboBox::from_id_salt("macro_repeat").width(w).selected_text(text(m.repeat)).show_ui(&mut c[1], |ui| {
                    for r in [Once, Held, Toggle] {
                        ui.selectable_value(&mut m.repeat, r, text(r));
                    }
                });
            });
            ui.add_space(6.0);
            ui.columns(2, |c| {
                cap(&mut c[0], t.macro_times);
                let w = c[0].available_width();
                c[0].add_enabled_ui(m.repeat == Once, |ui| ui.add_sized([w, 32.0], egui::DragValue::new(&mut m.times).range(1..=macros::TIMES_MAX).speed(0.1).suffix(" ×")));
                cap(&mut c[1], t.macro_gap);
                seconds(&mut c[1], &mut m.gap, t.sec_unit, w);
            });
            divider(ui);
            let stages: &[usize] = match m.repeat { Once => &[1, 2], Held => &[0, 1, 2], Toggle => &[1] };
            if !stages.contains(&self.macro_stage) {
                self.macro_stage = 1;
            }
            if stages.len() > 1 {
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 8.0;
                    let w = (ui.available_width() - 8.0 * (stages.len() - 1) as f32) / stages.len() as f32;
                    for &st in stages {
                        let n = stage_mut(m, st).len();
                        let name = match st { 2 => t.stage_release, 1 if m.repeat == Held => t.stage_hold, _ => t.stage_press };
                        let text = if n > 0 { format!("{name} · {n}") } else { name.to_string() };
                        if button_w(ui, &text, if st == self.macro_stage { Kind::Primary } else { Kind::Normal }, Some(w)).clicked() {
                            self.macro_stage = st;
                        }
                    }
                });
                ui.add_space(10.0);
            }
            let steps = stage_mut(m, self.macro_stage);
            let (mut drop_step, mut shift) = (None, None);
            let count = steps.len();
            for (i, s) in steps.iter_mut().enumerate() {
                ui.horizontal(|ui| {
                    ui.spacing_mut().interact_size.y = 32.0;
                    ui.spacing_mut().item_spacing.x = 8.0;
                    let (r, _) = ui.allocate_exact_size(vec2(20.0, 32.0), Sense::hover());
                    ui.painter().text(r.center(), Align2::CENTER_CENTER, format!("{}", i + 1), FontId::monospace(12.5), MUTED);
                    let (mut k, mut ms, v) = macros::split_step(s);
                    let mut v = v.to_string();
                    let text = |k| match k { Step::Tap => t.step_tap, Step::Down => t.step_down, Step::Up => t.step_up, Step::Wait => t.step_wait, Step::Text => t.step_text };
                    // adim turu: tuslar kendi aralarinda degisir; bekleme ve yazinin tek turu var
                    egui::ComboBox::from_id_salt(("step", i)).width(150.0).selected_text(text(k)).show_ui(ui, |ui| {
                        let kinds: &[Step] = match k { Step::Wait => &[Step::Wait], Step::Text => &[Step::Text], _ => &[Step::Tap, Step::Down, Step::Up] };
                        for &o in kinds {
                            if ui.selectable_value(&mut k, o, text(o)).clicked() {
                                ms = macros::TAP_MS;
                            }
                        }
                    });
                    let full = ui.available_width() - 72.0; // oklar + cop kutusu
                    let w = if k == Step::Tap { full - 88.0 } else { full };
                    match k {
                        Step::Wait => seconds(ui, &mut ms, t.sec_unit, full),
                        Step::Text => drop(ui.add_sized([full, 32.0], egui::TextEdit::singleline(&mut v).char_limit(200).margin(vec2(10.0, 8.0)).vertical_align(egui::Align::Center))),
                        _ => {
                            if let Some(n) = macros::MOUSE.iter().position(|m| *m == v) {
                                egui::ComboBox::from_id_salt(("click", i)).width(w).selected_text(t.mouse[n]).show_ui(ui, |ui| {
                                    for (o, name) in macros::MOUSE.iter().zip(t.mouse) {
                                        ui.selectable_value(&mut v, o.to_string(), name);
                                    }
                                });
                            } else {
                                let label = if v.is_empty() { t.pick_action.to_string() } else { v.to_uppercase() };
                                if button_w(ui, &label, Kind::Normal, Some(w)).clicked() {
                                    grab = Some(i);
                                }
                            }
                            if k == Step::Tap {
                                seconds(ui, &mut ms, t.sec_unit, 80.0);
                            }
                        }
                    }
                    *s = macros::join_step(k, ms, &v);
                    match move_arrows(ui, i > 0, i + 1 < count, [t.step_up_tip, t.step_down_tip]) {
                        0 => {}
                        d => shift = Some((i, i.wrapping_add_signed(d))),
                    }
                    if icon_button(ui, Ico::Trash, t.step_remove).clicked() {
                        drop_step = Some(i);
                    }
                });
                ui.add_space(4.0);
            }
            if let Some((a, b)) = shift {
                steps.swap(a, b);
            }
            if let Some(i) = drop_step {
                steps.remove(i);
            }
            ui.add_space(4.0);
            match button_row(ui, &[t.add_key, t.add_click, t.add_wait, t.add_text]) {
                Some(0) => {
                    steps.push(String::new());
                    grab = Some(steps.len() - 1);
                }
                Some(1) => steps.push("mouse1".into()),
                Some(2) => steps.push("wait 100".into()),
                Some(_) => steps.push("text ".into()),
                None => {}
            }
            ui.add_space(8.0);
            record = button_row(ui, &[t.macro_record]).is_some();
        });
        if add {
            sel = (1..).map(|i| format!("{} {i}", t.macro_word)).find(|n| !list.contains_key(n)).unwrap();
            list.insert(sel.clone(), macros::Macro::default());
        } else if del {
            list.remove(&sel);
            let gone = format!("{}{sel}", macros::MACRO_PREFIX);
            for m in &mut self.cfg.modes {
                let config::Mode { keys, labels, .. } = m;
                keys.retain(|b, v| {
                    let keep = *v != gone;
                    if !keep {
                        labels.remove(b);
                    }
                    keep
                });
            }
            sel = list.keys().next().cloned().unwrap_or_default();
        } else if rename && sel == self.macro_sel {
            let new = self.macro_name.trim().to_string();
            if !new.is_empty() && !list.contains_key(&new) {
                if let Some(m) = list.remove(&sel) {
                    list.insert(new.clone(), m);
                    let (old_v, new_v) = (format!("{}{sel}", macros::MACRO_PREFIX), format!("{}{new}", macros::MACRO_PREFIX));
                    self.cfg.modes.iter_mut().flat_map(|m| m.keys.values_mut()).filter(|v| **v == old_v).for_each(|v| *v = new_v.clone());
                    sel = new;
                }
            }
            self.macro_name = sel.clone(); // bos ya da kullanilan ad: eskisi kalir
        }
        if sel != self.macro_sel {
            self.macro_name = sel.clone();
            self.macro_sel = sel;
        }
        if list != self.cfg.macros {
            self.cfg.macros = list;
            self.dirty = true;
        }
        if let Some(i) = grab {
            let title = format!("{} · {}", self.macro_sel, i + 1);
            self.start_capture(0, &format!("step:{i}"), title);
        } else if record {
            *RECORDED.lock().unwrap() = Some(vec![]);
            self.rec = Capture::begin(0, "record", String::new());
            if self.rec.is_none() {
                *RECORDED.lock().unwrap() = None;
                self.status = t.capture_failed.to_string();
            }
        }

        // ---- otomatik profil: program -> profil (+ istege bagli mod). Degisiklik hemen dosyaya yazilir.
        let mut auto = self.auto.clone();
        let mut add_exe = false;
        let mode_count = self.cfg.modes.len();
        section(ui, t.sec_auto, |ui| {
            ui.spacing_mut().interact_size.y = 32.0;
            row(ui, t.auto_enable, Some(t.auto_hint), 44.0, |ui| {
                if toggle(ui, auto.enabled).clicked() {
                    auto.enabled = !auto.enabled;
                }
            });
            ui.add_space(14.0);
            // sag sutunlar: profil 170 | mod 120 | sil 32 (aralar 8); bu liste profil sutununun ustunde durur
            row(ui, t.auto_other, Some(t.auto_other_hint), 338.0, |ui| {
                let shown = if auto.default_profile.is_empty() { t.auto_keep.to_string() } else { self.lang.profile_label(&auto.default_profile).to_string() };
                egui::ComboBox::from_id_salt("auto_default").width(338.0).selected_text(shown).show_ui(ui, |ui| {
                    if ui.selectable_label(auto.default_profile.is_empty(), t.auto_keep).clicked() {
                        auto.default_profile.clear();
                    }
                    for n in &names {
                        if ui.selectable_label(*n == auto.default_profile, self.lang.profile_label(n)).clicked() {
                            auto.default_profile = n.clone();
                        }
                    }
                });
            });
            ui.add_space(14.0);
            if auto.rules.is_empty() {
                ui.label(egui::RichText::new(t.auto_empty).size(12.5).color(MUTED));
            }
            let mut remove = None;
            for (i, r) in auto.rules.iter_mut().enumerate() {
                ui.horizontal(|ui| {
                    ui.set_min_height(34.0);
                    ui.label(egui::RichText::new(&r.exe).font(FontId::monospace(13.0)).color(PRIMARY));
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        ui.spacing_mut().item_spacing.x = 8.0;
                        if icon_button(ui, Ico::Trash, t.delete).clicked() {
                            remove = Some(i);
                        }
                        let mode_text = |m: Option<usize>| m.map_or(t.mouse_mode.to_string(), |m| format!("{} {}", t.mode_word, m + 1));
                        egui::ComboBox::from_id_salt(("auto_mode", i)).width(120.0).selected_text(mode_text(r.mode)).show_ui(ui, |ui| {
                            for m in std::iter::once(None).chain((0..mode_count).map(Some)) {
                                if ui.selectable_label(r.mode == m, mode_text(m)).clicked() {
                                    r.mode = m;
                                }
                            }
                        });
                        egui::ComboBox::from_id_salt(("auto_profile", i)).width(170.0).selected_text(self.lang.profile_label(&r.profile)).show_ui(ui, |ui| {
                            for n in &names {
                                if ui.selectable_label(*n == r.profile, self.lang.profile_label(n)).clicked() {
                                    r.profile = n.clone();
                                }
                            }
                        });
                    });
                });
            }
            if let Some(i) = remove {
                auto.rules.remove(i);
            }
            ui.add_space(8.0);
            match button_row(ui, &[t.auto_add, t.add_presets]) {
                Some(0) => add_exe = true,
                Some(_) => self.presets_open = true,
                None => {}
            }
        });
        if add_exe {
            if let Some(p) = rfd::FileDialog::new().add_filter(t.exe_filter, &["exe"]).pick_file() {
                let exe = p.file_name().map(|f| f.to_string_lossy().into_owned()).unwrap_or_default();
                if !exe.is_empty() && !auto.rules.iter().any(|r| r.exe.eq_ignore_ascii_case(&exe)) {
                    // ilk kural: diger programlarda donulecek profil, o an kullanilan profil olsun
                    if auto.rules.is_empty() && auto.default_profile.is_empty() {
                        auto.default_profile = self.profiles.active();
                    }
                    auto.rules.push(crate::auto::Rule { exe, profile: self.profile.clone(), mode: None });
                }
            }
        }
        if auto != self.auto {
            if let Err(e) = auto.save() {
                self.status = format!("{}: {e}", t.save_failed);
            }
            self.auto = auto;
        }

        // ---- surucu: durum + onarim
        use crate::installer::State;
        let (msg, col) = match self.drv_state {
            _ if self.install.is_some() => (if self.removing { t.removing } else { t.installing }, WARN),
            State::Ready => (t.drv_ready, PRIMARY),
            State::NeedsSetup => (t.drv_needs, WARN),
            State::Missing => (t.drv_missing, DANGER),
        };
        let mut reinstall = false;
        let mut remove = false;
        section(ui, t.sec_driver, |ui| {
            // ustte durum yazisi (tam genislik, sarar), altta dugmeler: dar panelde yazi dugme altinda kalmasin
            ui.horizontal(|ui| {
                let (d, _) = ui.allocate_exact_size(vec2(10.0, 18.0), Sense::hover());
                ui.painter().circle_filled(d.center(), 4.0, col);
                ui.add(egui::Label::new(egui::RichText::new(msg).size(13.5).color(col)).wrap());
            });
            ui.add_space(12.0);
            ui.add_enabled_ui(self.drv_state != State::Missing && self.install.is_none(), |ui| {
                if self.drv_state == State::Ready {
                    match button_row(ui, &[t.reinstall, t.remove_winusb]) {
                        Some(0) => reinstall = true,
                        Some(_) => remove = true,
                        None => {}
                    }
                } else {
                    reinstall = button_row(ui, &[t.auto_install]).is_some();
                }
            });
        });
        if reinstall {
            self.start_install();
        } else if remove {
            self.start_driver_job(true);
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
        let (mut cancel, mut clear, mut name) = (false, false, false);
        let is_btn = cap.slot.parse::<u32>().is_ok();
        let actions = if is_btn { crate::presets::actions(&self.profile) } else { &[][..] };
        let mut picked: Option<(&str, &str)> = None;
        let mut special: Option<String> = None;
        let pulse = (ctx.input(|i| i.time) * 3.0).sin() as f32 * 0.5 + 0.5;
        let names: Vec<&String> = if is_btn { self.cfg.macros.keys().collect() } else { vec![] };
        let rows = 1 + !actions.is_empty() as u32 + !names.is_empty() as u32;
        let height = 230.0 + 38.0 * rows as f32 + if current.is_empty() { 0.0 } else { 20.0 };
        Self::modal(ctx, "capture", vec2(460.0, height), |ui| {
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
                ui.label(egui::RichText::new(format!("{}: {}", t.current, self.key_text(&current))).monospace().color(PRIMARY));
            }
            ui.add_space(6.0);
            if !actions.is_empty() {
                pick_row(ui, t.game_action, |ui, w| {
                    egui::ComboBox::from_id_salt("action").selected_text(t.pick_action).width(w).height(320.0).show_ui(ui, |ui| {
                        for &(label, key) in actions {
                            let label = self.lang.action(label);
                            if ui.selectable_label(false, format!("{label}   {}", key.to_uppercase())).clicked() {
                                picked = Some((label, key));
                            }
                        }
                    });
                });
                ui.add_space(3.0);
            }
            // klavyede olmayan tuslar (F13-F24): yakalanamaz, listeden secilir
            pick_row(ui, t.special_key, |ui, w| {
                egui::ComboBox::from_id_salt("special").selected_text(t.pick_action).width(w).height(320.0).show_ui(ui, |ui| {
                    for n in 13..=24 {
                        if ui.selectable_label(false, format!("F{n}")).clicked() {
                            special = Some(format!("f{n}"));
                        }
                    }
                });
            });
            if !names.is_empty() {
                ui.add_space(3.0);
                pick_row(ui, t.macro_word, |ui, w| {
                    egui::ComboBox::from_id_salt("macro").selected_text(t.pick_action).width(w).height(320.0).show_ui(ui, |ui| {
                        for name in &names {
                            if ui.selectable_label(false, name.as_str()).clicked() {
                                special = Some(format!("{}{name}", macros::MACRO_PREFIX));
                            }
                        }
                    });
                });
            }
            ui.add_space(12.0);
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 8.0;
                let n = if is_btn { 3.0 } else { 2.0 };
                let w = Some((ui.available_width() - 8.0 * (n - 1.0)) / n);
                cancel = button_w(ui, t.cancel, Kind::Normal, w).clicked();
                ui.add_enabled_ui(!current.is_empty(), |ui| {
                    clear = button_w(ui, t.clear, Kind::Normal, w).clicked();
                    if is_btn {
                        name = button_w(ui, t.name_btn, Kind::Normal, w).clicked();
                    }
                });
            });
        });
        if cancel || clear || name || picked.is_some() || special.is_some() {
            let (mode, slot) = (cap.mode, cap.slot.clone());
            self.capture = None; // pencere prosedurunu geri koyar: isim kutusuna yazilabilsin
            if clear {
                self.set(mode, &slot, String::new());
            }
            if let Some(k) = special {
                self.set(mode, &slot, k);
            }
            if let Some((label, key)) = picked {
                self.set(mode, &slot, key.to_string());
                self.cfg.modes[mode].labels.insert(slot.clone(), label.to_string());
            }
            if name {
                let old = self.cfg.modes[mode].labels.get(&slot).cloned().unwrap_or_default();
                self.label_edit = Some((mode, slot, old));
            }
        }
    }

    fn record_modal(&mut self, ctx: &egui::Context) {
        if self.rec.is_none() {
            return;
        }
        ctx.request_repaint_after(std::time::Duration::from_millis(30));
        let t = self.t();
        let steps = {
            let rec = RECORDED.lock().unwrap();
            let rec = rec.as_deref().unwrap_or_default();
            let ev: Vec<_> = rec.iter().map(|(at, d, k)| ((*at - rec[0].0).as_millis() as u64, *d, k.clone())).collect();
            macros::from_events(&ev, self.rec_timed)
        };
        let (mut cancel, mut done) = (false, false);
        Self::modal(ctx, "record", vec2(460.0, 282.0), |ui| {
            ui.label(egui::RichText::new(t.rec_title.to_uppercase()).font(bold(12.0)).color(PRIMARY));
            ui.add_space(4.0);
            ui.label(egui::RichText::new(&self.macro_sel).font(bold(20.0)).color(Color32::WHITE));
            ui.add_space(10.0);
            ui.label(egui::RichText::new(t.rec_hint).size(13.5).color(MUTED));
            ui.add_space(12.0);
            // son birkac adim
            let keys: Vec<String> = steps.iter().map(|s| macros::split_step(s)).filter(|s| s.0 != macros::Kind::Wait).map(|s| s.2.to_uppercase()).collect();
            let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 36.0), Sense::hover());
            ui.painter().rect(r, 8.0, Color32::from_gray(0x0c), Stroke::new(1.0, BORDER));
            ui.painter().with_clip_rect(r).text(r.center(), Align2::CENTER_CENTER, keys[keys.len().saturating_sub(8)..].join("  "), FontId::monospace(13.0), PRIMARY);
            ui.add_space(12.0);
            pick_row(ui, t.rec_timed, |ui, _| {
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if toggle(ui, self.rec_timed).clicked() {
                        self.rec_timed = !self.rec_timed;
                    }
                });
            });
            ui.add_space(12.0);
            match button_row(ui, &[t.cancel, t.rec_done]) {
                Some(0) => cancel = true,
                Some(_) => done = true,
                None => {}
            }
        });
        if cancel || done {
            self.rec = None; // pencere prosedurunu geri koyar
            *RECORDED.lock().unwrap() = None;
            let stage = self.macro_stage;
            if let Some(m) = self.cfg.macros.get_mut(&self.macro_sel).filter(|_| done && !steps.is_empty()) {
                stage_mut(m, stage).extend(steps);
                self.dirty = true;
            }
        }
    }

    fn label_modal(&mut self, ctx: &egui::Context) {
        let Some((mode, slot, mut text)) = self.label_edit.take() else { return };
        let t = self.t();
        let title = format!("{} · {}", self.mode_name(mode), self.lang.button(slot.parse().unwrap_or(0)));
        let (mut ok, mut cancel) = (false, false);
        Self::modal(ctx, "label", vec2(460.0, 250.0), |ui| {
            ui.label(egui::RichText::new(t.button_name.to_uppercase()).font(bold(12.0)).color(PRIMARY));
            ui.add_space(4.0);
            ui.label(egui::RichText::new(title).font(bold(20.0)).color(Color32::WHITE));
            ui.add_space(14.0);
            let r = ui.add(egui::TextEdit::singleline(&mut text).desired_width(300.0).char_limit(24).font(FontId::proportional(15.0)));
            r.request_focus();
            ok = ui.input(|i| i.key_pressed(egui::Key::Enter));
            cancel = ui.input(|i| i.key_pressed(egui::Key::Escape));
            ui.add_space(8.0);
            ui.label(egui::RichText::new(t.name_hint).size(12.5).color(MUTED));
            ui.add_space(14.0);
            ui.horizontal(|ui| {
                ui.add_space((ui.available_width() - 180.0).max(0.0) / 2.0);
                ok |= button(ui, t.ok, Kind::Primary).clicked();
                cancel |= button(ui, t.cancel, Kind::Normal).clicked();
            });
        });
        if ok {
            let labels = &mut self.cfg.modes[mode].labels;
            match text.trim() {
                "" => labels.remove(&slot),
                s => labels.insert(slot, s.to_string()),
            };
            self.dirty = true;
        } else if !cancel {
            self.label_edit = Some((mode, slot, text));
        }
    }

    fn presets_modal(&mut self, ctx: &egui::Context) {
        if !self.presets_open {
            return;
        }
        let t = self.t();
        let mut auto = self.auto.clone();
        let (mut close, mut changed) = (false, None);
        Self::modal(ctx, "presets", vec2(560.0, 600.0), |ui| {
            ui.label(egui::RichText::new(t.add_presets.trim_end_matches('…').to_uppercase()).font(bold(14.0)).color(PRIMARY));
            ui.add_space(6.0);
            ui.label(egui::RichText::new(t.presets_hint).size(13.0).color(MUTED));
            ui.add_space(12.0);
            egui::ScrollArea::vertical().max_height(410.0).show(ui, |ui| {
                ui.with_layout(egui::Layout::top_down(egui::Align::Min), |ui| {
                    for (name, exes) in crate::presets::names() {
                        let mut on = crate::presets::is_enabled(&auto, name);
                        ui.horizontal(|ui| {
                            if ui.checkbox(&mut on, egui::RichText::new(name).size(14.5)).changed() {
                                changed = Some((name, on));
                            }
                            ui.add(egui::Label::new(egui::RichText::new(exes.join(", ")).monospace().size(11.0).color(Color32::from_gray(0x77))).truncate());
                        });
                        ui.add_space(4.0);
                    }
                });
            });
            ui.add_space(14.0);
            close = button(ui, t.close, Kind::Primary).clicked() || ui.input(|i| i.key_pressed(egui::Key::Escape));
        });
        if let Some((name, on)) = changed {
            match crate::presets::set_enabled(&self.profiles, &mut auto, name, on) {
                Ok(kept) if !kept.is_empty() => self.status = format!("{}: {}", t.preset_kept, kept.join(", ")),
                Ok(_) => {}
                Err(e) => self.status = format!("{}: {e}", t.save_failed),
            }
        }
        if auto != self.auto {
            if let Err(e) = auto.save() {
                self.status = format!("{}: {e}", t.save_failed);
            }
            self.auto = auto;
        }
        self.presets_open = !close;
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
        let blocked = self.capture.is_some() || self.rec.is_some() || self.confirm_close || self.settings_open || self.label_edit.is_some();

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
        self.record_modal(ctx);
        self.label_modal(ctx);
        self.presets_modal(ctx);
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
    let Some(_lock) = sys::take_settings_lock() else {
        sys::bring_to_front(&Lang::ALL.map(|l| l.t().window_title));
        return Ok(());
    };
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

// ---------- profil secme penceresi (sag yan tus) ----------

struct Picker {
    lang: Lang,
    rows: Vec<(String, bool)>, // ad, favori mi (favoriler ustte)
    active: String,
    asked_focus: bool,
    was_down: bool, // acilista basili tus tiklama sayilmasin
    idle: std::time::Instant,
}

impl eframe::App for Picker {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        use std::time::{Duration, Instant};
        if !std::mem::replace(&mut self.asked_focus, true) {
            ctx.send_viewport_cmd(egui::ViewportCommand::Focus);
        }
        let esc = ctx.input(|i| i.key_pressed(egui::Key::Escape));
        // pencere odak alamayabilir (oyun ondeyken Windows izin vermez): odak kaybina degil, pencere disina yeni
        // bir tiklamaya bakilir. Ayrica Esc, secim, sag yan tusa yeniden basma; imlec hic gelmezse 10 sn sonra.
        let (inside, down) = unsafe {
            let h = FindWindowW(std::ptr::null(), sys::wide(sys::PICKER_TITLE).as_ptr());
            let (mut r, mut c) = (std::mem::zeroed::<RECT>(), POINT { x: 0, y: 0 });
            let inside = !h.is_null() && GetWindowRect(h, &mut r) != 0 && GetCursorPos(&mut c) != 0 && c.x >= r.left && c.x < r.right && c.y >= r.top && c.y < r.bottom;
            (inside, (GetAsyncKeyState(VK_LBUTTON as i32) | GetAsyncKeyState(VK_RBUTTON as i32)) as u16 & 0x8000 != 0)
        };
        if inside {
            self.idle = Instant::now();
        }
        let outside_click = down && !self.was_down && !inside;
        self.was_down = down;
        if esc || outside_click || self.idle.elapsed() > Duration::from_secs(10) {
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
        }
        ctx.request_repaint_after(Duration::from_millis(50));
        let t = self.lang.t();
        let mut pick = None;
        let frame = egui::Frame::none().fill(CARD).stroke(Stroke::new(1.0, PRIMARY)).inner_margin(10.0);
        egui::CentralPanel::default().frame(frame).show(ctx, |ui| {
            ui.label(egui::RichText::new(t.picker_title.to_uppercase()).font(bold(12.0)).color(PRIMARY));
            ui.add_space(6.0);
            egui::ScrollArea::vertical().show(ui, |ui| {
                for (k, (name, fav)) in self.rows.iter().enumerate() {
                    if k > 0 && self.rows[k - 1].1 && !fav {
                        ui.separator();
                    }
                    let on = name.eq_ignore_ascii_case(&self.active);
                    let (rect, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 30.0), Sense::click());
                    let hov = resp.hovered();
                    if hov || on {
                        ui.painter().rect_filled(rect, 4.0, if hov { CARD_HOVER } else { BORDER });
                    }
                    if *fav {
                        ui.painter().text(rect.left_center() + vec2(8.0, 0.0), Align2::LEFT_CENTER, "★", FontId::proportional(13.0), PRIMARY);
                    }
                    let col = if on { PRIMARY } else { TEXT };
                    ui.painter().text(rect.left_center() + vec2(28.0, 0.0), Align2::LEFT_CENTER, self.lang.profile_label(name), FontId::proportional(14.0), col);
                    if hov {
                        ctx.set_cursor_icon(CursorIcon::PointingHand);
                    }
                    if resp.clicked() {
                        pick = Some(name.clone());
                    }
                }
            });
        });
        if let Some(n) = pick {
            match crate::profiles::Profiles::standard().activate(&n) {
                Ok(_) => crate::driver::log(&format!("profil secme penceresi: {n}")),
                Err(e) => crate::driver::log(&format!("profil secme penceresi: {n} acilamadi: {e}")),
            }
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
        }
    }
}

/// Imlecin altinda acilir, calisma alanindan tasmaz. Mantiksal nokta (sistem DPI'i ile).
fn picker_pos(w: f32, h: f32) -> Pos2 {
    use windows_sys::Win32::Graphics::Gdi::{GetMonitorInfoW, MonitorFromPoint, MONITORINFO, MONITOR_DEFAULTTONEAREST};
    unsafe {
        let mut p = POINT { x: 0, y: 0 };
        GetCursorPos(&mut p);
        let s = windows_sys::Win32::UI::HiDpi::GetDpiForSystem().max(96) as f32 / 96.0;
        let mut mi: MONITORINFO = std::mem::zeroed();
        mi.cbSize = std::mem::size_of::<MONITORINFO>() as u32;
        let wa = if GetMonitorInfoW(MonitorFromPoint(p, MONITOR_DEFAULTTONEAREST), &mut mi) != 0 { mi.rcWork } else { RECT { left: 0, top: 0, right: p.x + 600, bottom: p.y + 600 } };
        let x = (p.x as f32 / s - w / 2.0).min(wa.right as f32 / s - w).max(wa.left as f32 / s);
        let y = (p.y as f32 / s + 14.0).min(wa.bottom as f32 / s - h).max(wa.top as f32 / s);
        pos2(x, y)
    }
}

pub fn run_picker() -> Result<(), String> {
    let lang = i18n::load();
    let profiles = crate::profiles::Profiles::standard();
    let favs = crate::auto::AutoProfiles::load().favorites;
    let is_fav = |n: &String| favs.iter().any(|f| f.eq_ignore_ascii_case(n));
    let names = profiles.list();
    let mut rows: Vec<(String, bool)> = names.iter().filter(|n| is_fav(n)).map(|n| (n.clone(), true)).collect();
    rows.extend(names.iter().filter(|n| !is_fav(n)).map(|n| (n.clone(), false)));
    let seps = if rows.first().is_some_and(|r| r.1) && rows.iter().any(|r| !r.1) { 10.0 } else { 0.0 };
    let (w, h) = (280.0, (52.0 + rows.len() as f32 * 34.0 + seps).min(520.0));
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title(sys::PICKER_TITLE)
            .with_decorations(false)
            .with_always_on_top()
            .with_taskbar(false)
            .with_resizable(false)
            .with_inner_size([w, h])
            .with_position(picker_pos(w, h))
            .with_active(true),
        ..Default::default()
    };
    let active = profiles.active();
    eframe::run_native(
        sys::PICKER_TITLE,
        options,
        Box::new(move |cc| {
            load_fonts(&cc.egui_ctx, lang);
            style(&cc.egui_ctx);
            Ok(Box::new(Picker { lang, rows, active, asked_focus: false, was_down: true, idle: std::time::Instant::now() }))
        }),
    )
    .map_err(|e| e.to_string())
}
