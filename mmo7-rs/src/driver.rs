//! Surucu dongusu: fareyi okur, hareketi/tiklari Windows'a verir, ekstra tuslari kisayollara cevirir.
//! Fare cikarilip takilirsa yeniden baglanir; ayar dosyasi degisince yeniden yukler.

use crate::config::{combo_scans, Config};
use crate::macros::{Plan, Player, Repeat, MACRO_PREFIX};
use crate::{input, usb};
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant, SystemTime};

#[derive(Clone, Debug, PartialEq)]
pub enum Status {
    Waiting(String),
    Running { mode: usize, name: String },
}

/// Yuklenmis bir mod: giriste basilacaklar + tus numarasi -> tarama kodlari
struct LoadedMode {
    name: String,
    on_enter: Vec<u16>,
    keys: HashMap<u32, Action>,
}

enum Action {
    Keys(Vec<u16>),
    Macro(Arc<Plan>, Repeat),
}

fn compile(cfg: &Config) -> Result<(Vec<u32>, Vec<LoadedMode>), String> {
    cfg.validate()?;
    let modes = cfg
        .modes
        .iter()
        .map(|m| LoadedMode {
            name: m.name.clone(),
            on_enter: combo_scans(&m.on_enter).unwrap_or_default(),
            keys: m
                .keys
                .iter()
                .filter_map(|(b, k)| {
                    let action = match k.strip_prefix(MACRO_PREFIX) {
                        Some(name) => {
                            let m = cfg.macros.get(name)?;
                            Action::Macro(Arc::new(Plan::new(m)), m.repeat)
                        }
                        None => Action::Keys(combo_scans(k).ok().filter(|v| !v.is_empty())?),
                    };
                    Some((b.parse().ok()?, action))
                })
                .collect(),
        })
        .collect();
    Ok((cfg.mode_bits.clone(), modes))
}

/// Imlec hizi carpani. Kucuk hareketler kaybolmasin diye virgullu kalan bir sonraki harekete tasinir.
struct Scaler {
    k: f32,
    rx: f32,
    ry: f32,
}

impl Scaler {
    fn new(k: f32) -> Scaler {
        Scaler { k, rx: 0.0, ry: 0.0 }
    }

    fn apply(&mut self, dx: i32, dy: i32) -> (i32, i32) {
        if self.k == 1.0 {
            return (dx, dy);
        }
        self.rx += dx as f32 * self.k;
        self.ry += dy as f32 * self.k;
        let (x, y) = (self.rx.trunc(), self.ry.trunc());
        self.rx -= x;
        self.ry -= y;
        (x as i32, y as i32)
    }
}

/// 0x74 yazmacinin ust 4 biti fare kademesidir ve 1'den baslar (gozlenen: 0x1000..0x4000 = 1..4).
/// 0 tabanli kademeye cevirir; aralik disiysa None.
fn dpi_from_reg(raw: u16) -> Option<u32> {
    let n = (raw >> 12) as u32;
    (1..=crate::shared::DPI_LEVELS).contains(&n).then(|| n - 1)
}

/// 0 tabanli kademe -> 0x74 yazmac degeri (dpi_from_reg'in tersi).
fn dpi_to_reg(level: u32) -> u16 {
    ((level + 1) << 12) as u16
}

/// Profilin DPI kademesini fareye yazar (orijinal yazilim gibi; kalici kayit/commit yapilmaz). Yazildiysa true.
fn set_dpi(dev: &mut usb::Mmo7, shared: Option<&crate::shared::Shared>, level: u32) -> bool {
    match dev.write_reg(0x74, dpi_to_reg(level)) {
        Ok(()) => {
            if let Some(s) = shared {
                s.sync_dpi(level);
            }
            log(&format!("profil DPI kademesi fareye yazildi: {}", level + 1));
            true
        }
        Err(e) => {
            log(&format!("profil DPI kademesi yazilamadi: {e}"));
            false
        }
    }
}

/// DPI kademesini fareden okuyup paylasilan bellege yazar. Okunabildiyse true.
fn sync_dpi_from_mouse(dev: &mut usb::Mmo7, shared: Option<&crate::shared::Shared>) -> bool {
    match (dev.read_reg(0x74).map(|raw| (raw, dpi_from_reg(raw))), shared) {
        (Ok((raw, Some(level))), Some(s)) => {
            s.sync_dpi(level);
            log(&format!("DPI kademesi fareden: {} (ham {raw:#06x})", level + 1));
            true
        }
        (Ok((raw, None)), _) => {
            log(&format!("DPI yazmaci beklenmedik deger: {raw:#06x}"));
            false
        }
        (Err(e), _) => {
            log(&format!("DPI fareden okunamadi: {e}"));
            false
        }
        _ => false,
    }
}

/// Profil tusu: kisayol atanmamissa her basista siradaki profile gecilir.
pub const PROFILE_BUTTON: u32 = 19;
/// Hassas nisan tusu: kisayol atanmamissa basili tutuldukca imlec yavaslar (eski yazilimdaki sniper)
pub const PRECISION_BUTTON: u32 = 13;

/// Siradaki profil (listenin sonundan basa doner).
fn next_name<'a>(names: &'a [String], current: &str) -> Option<&'a String> {
    let i = names.iter().position(|n| n.eq_ignore_ascii_case(current)).map_or(0, |i| (i + 1) % names.len().max(1));
    names.get(i)
}

/// Gezilecek profiller: favoriler (sirasi profil listesindeki gibi); favori yoksa hepsi.
fn cycle_list(names: Vec<String>, favorites: &[String]) -> Vec<String> {
    let favs: Vec<String> = names.iter().filter(|n| favorites.iter().any(|f| f.eq_ignore_ascii_case(n))).cloned().collect();
    if favs.is_empty() { names } else { favs }
}

/// Sag yan tus (kisayolsuz): ayara gore secme penceresi ya da siradaki profil.
fn side_button() {
    use crate::auto::{AutoProfiles, SideAction};
    let auto = AutoProfiles::load();
    match auto.side_button {
        SideAction::Picker => crate::sys::toggle_picker(),
        SideAction::Favorites => next_profile(&auto.favorites),
        SideAction::Next => next_profile(&[]),
    }
}

/// Siradaki profili etkinlestirir; surucu bir sonraki raporda okur (tepsi menusu 500 ms icinde gorur).
fn next_profile(favorites: &[String]) {
    let p = crate::profiles::Profiles::standard();
    let names = cycle_list(p.list(), favorites);
    let Some(name) = next_name(&names, &p.active()).cloned() else { return };
    match p.activate(&name) {
        Ok(_) => {
            log(&format!("profil tusu: {name}"));
            reload_config();
        }
        Err(e) => log(&format!("profil tusu: {name} acilamadi: {e}")),
    }
}

/// Fare o anki modunu mod tuslarindan biri hep basili olarak bildirir.
pub fn mode_of(buttons: u32, mode_bits: &[u32], current: usize) -> usize {
    mode_bits.iter().position(|&n| buttons & (1 << (n - 1)) != 0).unwrap_or(current)
}

// Tepsinin istegi tek atomik degerde: calisma kopyasi yeniden okunsun mu + mod istegi. Surucu ikisini ayni
// fare raporunda, once profili sonra modu uygular; ayri tutulsalar yeni mod eski profille islenebilirdi.
const RELOAD_BIT: u64 = 1 << 63;
const MODE_NONE: u64 = 0; // mod istegi yok
const MODE_CLEAR: u64 = 1; // zorlamayi birak, faredeki moda don; m + 2: m modunu zorla
static REQUEST: AtomicU64 = AtomicU64::new(0);

fn request(reload: bool, mode: Option<Option<usize>>) {
    let code = match mode {
        None => MODE_NONE,
        Some(None) => MODE_CLEAR,
        Some(Some(m)) => m as u64 + 2,
    };
    let _ = REQUEST.fetch_update(Ordering::SeqCst, Ordering::SeqCst, |old| {
        let mode = if code == MODE_NONE { old & !RELOAD_BIT } else { code };
        Some(mode | (old & RELOAD_BIT) | if reload { RELOAD_BIT } else { 0 })
    });
}

/// Tepsi calisma kopyasini degistirdi: surucu bir sonraki raporda okusun (500 ms beklemesin).
pub fn reload_config() {
    request(true, None);
}

/// Some(m): faredeki mod tusuna basilana kadar m modu kullanilsin. None: faredeki moda don.
pub fn force_mode(m: Option<usize>) {
    request(false, Some(m));
}

/// Profil degisti ve mod istegi: surucu ikisini birlikte uygular.
pub fn switch_profile(m: Option<usize>) {
    request(true, Some(m));
}

/// Bekleyen istek: (profil yeniden okunsun mu, mod kodu).
fn take_request() -> (bool, u64) {
    let r = REQUEST.swap(0, Ordering::SeqCst);
    (r & RELOAD_BIT != 0, r & !RELOAD_BIT)
}

/// Zorlanan mod: (mod, zorlandigi andaki faredeki mod). Faredeki mod degisince zorlama biter.
fn apply_force(over: &mut Option<(usize, usize)>, hw: usize, code: u64) -> usize {
    match code {
        MODE_NONE => {}
        MODE_CLEAR => *over = None,
        m => *over = Some(((m - 2) as usize, hw)),
    }
    if over.is_some_and(|(_, at)| at != hw) {
        *over = None; // kullanici faredeki mod tusuna basti
    }
    over.map_or(hw, |(m, _)| m)
}

fn mtime(p: &PathBuf) -> Option<SystemTime> {
    std::fs::metadata(p).and_then(|m| m.modified()).ok()
}

pub fn run(config: PathBuf, stop: Arc<AtomicBool>, status: impl Fn(Status)) {
    // oyun CPU'yu doldurdugunda fare/tus olaylari sirada beklemesin
    unsafe {
        use windows_sys::Win32::System::Threading::{GetCurrentThread, SetThreadPriority, THREAD_PRIORITY_HIGHEST};
        SetThreadPriority(GetCurrentThread(), THREAD_PRIORITY_HIGHEST);
    }
    let shared = crate::shared::Shared::create();
    let mut last_err = String::new();
    while !stop.load(Ordering::Relaxed) {
        let r = session(&config, &stop, &status, shared.as_ref());
        if let Some(s) = &shared {
            s.set(0, None);
        }
        match r {
            Ok(()) => return,
            Err(e) => {
                if e != last_err {
                    log(&e);
                    last_err = e.clone();
                }
                status(Status::Waiting(e));
                std::thread::sleep(Duration::from_secs(2));
            }
        }
    }
}

pub fn log(msg: &str) {
    use std::io::Write;
    let line = format!("{:?} {msg}\n", SystemTime::now().duration_since(SystemTime::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0));
    eprint!("{line}");
    let path = crate::config::data_dir().join("mmo7_log.txt");
    // 1 MB'i gecince eskisi mmo7_log.old.txt olur (bir onceki eski silinir): log sinirsiz buyumesin
    if std::fs::metadata(&path).is_ok_and(|m| m.len() > 1 << 20) {
        let _ = std::fs::rename(&path, path.with_file_name("mmo7_log.old.txt"));
    }
    if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(&path) {
        let _ = f.write_all(line.as_bytes());
    }
}

const PAUSED: &str = "fare birakildi: WinUSB kaldiriliyor";

fn session(config: &PathBuf, stop: &AtomicBool, status: &impl Fn(Status), shared: Option<&crate::shared::Shared>) -> Result<(), String> {
    let cfg = Config::load(config).unwrap_or_else(|e| {
        log(&format!("ayar okunamadi ({e}), bos ayar kullaniliyor"));
        Config::default()
    });
    let (mut mode_bits, mut modes) = compile(&cfg)?;
    let mut speed = Scaler::new(cfg.sensitivity);
    let (mut base, mut precision, mut aim) = (cfg.sensitivity, cfg.precision, false);
    if crate::sys::pause_requested() {
        return Err(PAUSED.into());
    }
    let mut dev = usb::Mmo7::open()?;
    log("MMO 7 baglandi");
    sync_dpi_from_mouse(&mut dev, shared);
    // profilin DPI'i yalniz profil ya da bu ayar degisince yazilir; her kayitta degil (kullanici DPI
    // tusuyla kademeyi degistirmis olabilir). Yazilamazsa 500 ms arayla toplam 4 kez denenir.
    let mut dpi_target = (cfg.profile.clone(), cfg.dpi);
    let mut dpi_applied: (String, Option<u32>) = (String::new(), None);
    let mut dpi_tries = 0u32;
    let mut loaded_profile = cfg.profile.clone();

    let mut stamp = mtime(config);
    let mut next_check = Instant::now();
    let mut mode: Option<usize> = None;
    let mut hw_mode: Option<usize> = None; // faredeki mod tusunun sectigi mod
    let mut forced: Option<(usize, usize)> = None;
    let mut prev = 0u32;
    let mut held: HashMap<u32, Vec<u16>> = HashMap::new(); // basildigi andaki kisayol (mod degisse de dogru birakilsin)
    let mut held_mouse: Vec<u32> = vec![];
    let mut players: HashMap<u32, Player> = HashMap::new(); // oynayan makrolar
    let (mut rate_t, mut rate_n, mut rate_best) = (Instant::now(), 0u32, 0u32);

    let result = (|| -> Result<(), String> {
        macro_rules! reload {
            () => {{
                stamp = mtime(config);
                match Config::load(config).and_then(|c| compile(&c).map(|r| (r, c))) {
                    Ok(((b, m), c)) => {
                        let s = c.sensitivity;
                        // mod yeniden secilir: yeni profilin giris tusu (WoW'da eklentiye hangi modda
                        // olundugunu soyleyen kisayol) ayni modda da gonderilsin. Hiz/DPI kaydinda gonderilmez;
                        // yalniz profil ya da o anki modun giris tusu degisince.
                        let enter_changed = mode.is_some_and(|i| modes.get(i).map(|x| &x.on_enter) != m.get(i).map(|x| &x.on_enter));
                        if c.profile != loaded_profile || enter_changed {
                            mode = None;
                        }
                        loaded_profile = c.profile.clone();
                        (mode_bits, modes) = (b, m);
                        players.clear(); // ac/kapa makrosu, tusu degisince durdurulamaz kalmasin
                        (base, precision) = (s, c.precision);
                        speed = Scaler::new(if aim { s * precision } else { s });
                        if (c.profile.clone(), c.dpi) != dpi_target {
                            dpi_target = (c.profile.clone(), c.dpi);
                            dpi_tries = 0;
                        }
                        log(&format!("ayarlar yeniden yuklendi (hiz {s:.2})"));
                        true
                    }
                    Err(e) => {
                        log(&format!("ayar dosyasi okunamadi, eskisi kullaniliyor: {e}"));
                        false
                    }
                }
            }};
        }
        while !stop.load(Ordering::Relaxed) {
            // ayar penceresinin kaydettigi degisiklikler
            if Instant::now() >= next_check {
                next_check = Instant::now() + Duration::from_millis(500);
                if mtime(config) != stamp {
                    reload!();
                }
                if dpi_target != dpi_applied && dpi_tries < 4 {
                    dpi_tries += 1;
                    if dpi_target.1.map_or(true, |l| set_dpi(&mut dev, shared, l)) {
                        dpi_applied = dpi_target.clone();
                    }
                }
            }
            if crate::sys::pause_requested() {
                return Err(PAUSED.into()); // fare kapanir: WinUSB kaldirilabilsin
            }
            let r = match dev.read()? {
                usb::Read::Report(r) => r,
                usb::Read::Timeout => continue,
            };
            let Some(rep) = usb::parse(&r) else { continue };
            // tepsinin istegi: once profil, sonra mod; ikisi de bu rapordan itibaren gecerli
            let (want_reload, mut mode_code) = take_request();
            if want_reload && !reload!() {
                mode_code = MODE_NONE; // yeni profil okunamadi: istenen mod eski profile uygulanmasin
            }
            if rep.dx != 0 || rep.dy != 0 {
                // fare saniyede kac rapor gonderiyor (hareket halinde); en yuksegi loga
                rate_n += 1;
                if rate_t.elapsed() >= Duration::from_secs(1) {
                    if rate_n > rate_best * 11 / 10 {
                        rate_best = rate_n;
                        log(&format!("fare rapor hizi: {rate_n}/sn"));
                    }
                    (rate_t, rate_n) = (Instant::now(), 0);
                }
                let (dx, dy) = speed.apply(rep.dx, rep.dy);
                if dx != 0 || dy != 0 {
                    input::move_by(dx, dy);
                }
            } else {
                (rate_t, rate_n) = (Instant::now(), 0);
            }
            let hw = mode_of(rep.buttons, &mode_bits, hw_mode.unwrap_or(0));
            hw_mode = Some(hw);
            let new_mode = apply_force(&mut forced, hw, mode_code).min(modes.len() - 1);
            if mode != Some(new_mode) {
                mode = Some(new_mode);
                input::tap(&modes[new_mode].on_enter);
                log(&format!("mod {} ({}), giris tusu gonderildi: {:x?}", new_mode + 1, modes[new_mode].name, modes[new_mode].on_enter));
                status(Status::Running { mode: new_mode, name: modes[new_mode].name.clone() });
            }
            if let Some(s) = shared {
                s.set(rep.buttons, mode);
            }
            let keys = &modes[new_mode].keys;
            if rep.wheel != 0 {
                // tekerlege kisayol atanmissa her tik icin bir kez basilir, yoksa normal kaydirma
                let b = if rep.wheel > 0 { crate::config::WHEEL_UP } else { crate::config::WHEEL_DOWN };
                match keys.get(&b) {
                    Some(Action::Keys(k)) => (0..rep.wheel.unsigned_abs()).for_each(|_| input::tap(k)),
                    // tekerlegin birakilisi yok: makro her zaman bir kez oynar
                    Some(Action::Macro(plan, _)) => {
                        if !players.get(&b).is_some_and(Player::running) {
                            let p = Player::start(plan.clone(), Repeat::Once);
                            p.button_up();
                            players.insert(b, p);
                        }
                    }
                    None => input::wheel(rep.wheel),
                }
            }
            let changed = rep.buttons ^ prev;
            let mut cycle = false;
            for n in 1..=22u32 {
                let bit = 1 << (n - 1);
                if changed & bit == 0 || mode_bits.contains(&n) {
                    continue;
                }
                let down = rep.buttons & bit != 0;
                // acik ac/kapa makrosu: tus hangi modda ne yaparsa yapsin bu basis onu durdurur
                if down && players.get(&n).is_some_and(|p| p.repeat == Repeat::Toggle && p.running()) {
                    players[&n].button_up();
                    continue;
                }
                if let Some(p) = players.get(&n).filter(|p| !down && p.repeat != Repeat::Toggle) {
                    p.button_up();
                }
                // hiz (DPI) tusu: fare hizi kendi icinde degistirir. Birakilinca kademeyi fareden okuruz;
                // okunamazsa basislari sayariz.
                // held: baska modda kisayolla basildiysa birakma asagida yapilsin (yoksa tus basili kalir)
                if n == crate::shared::DPI_BUTTON && !keys.contains_key(&n) && !held.contains_key(&n) {
                    if !down && !sync_dpi_from_mouse(&mut dev, shared) {
                        if let Some(s) = shared {
                            let l = crate::shared::next_level(s.dpi().map_or(0, |(l, _)| l));
                            s.set_dpi(l);
                            log(&format!("DPI kademesi (sayim) {}/{}", l + 1, crate::shared::DPI_LEVELS));
                        }
                    }
                    continue;
                }
                // birakis, basildigi andaki davranisa gore: arada kisayollu moda gecilse de imlec yavas kalmasin
                if n == PRECISION_BUTTON && (if down { !keys.contains_key(&n) } else { aim }) {
                    aim = down;
                    speed.k = if aim { base * precision } else { base };
                    continue;
                }
                if n == PROFILE_BUTTON && !keys.contains_key(&n) && !held.contains_key(&n) {
                    cycle |= down;
                    continue;
                }
                if down {
                    if let Some(Action::Keys(k)) = keys.get(&n) {
                        input::press(k);
                        held.insert(n, k.clone());
                    } else if let Some(Action::Macro(plan, repeat)) = keys.get(&n) {
                        if !players.get(&n).is_some_and(Player::running) {
                            players.insert(n, Player::start(plan.clone(), *repeat));
                        }
                    } else if input::mouse_button(n).is_some() {
                        input::button(n, true);
                        held_mouse.push(n);
                    }
                } else if let Some(k) = held.remove(&n) {
                    input::release(&k);
                } else if let Some(i) = held_mouse.iter().position(|&b| b == n) {
                    held_mouse.remove(i);
                    input::button(n, false);
                }
            }
            prev = rep.buttons;
            if cycle {
                side_button();
            }
        }
        Ok(())
    })();

    // basili kalan bir sey olmasin
    players.clear();
    held_mouse.iter().for_each(|&n| input::button(n, false));
    held.values().for_each(|k| input::release(k));
    result
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn profile_button_cycles() {
        let names: Vec<String> = ["A", "B", "C"].map(String::from).to_vec();
        assert_eq!(next_name(&names, "a").unwrap(), "B");
        assert_eq!(next_name(&names, "C").unwrap(), "A"); // sondan basa
        assert_eq!(next_name(&names, "yok").unwrap(), "A");
        assert!(next_name(&[], "A").is_none());
        // favoriler: listedeki sirayla; favori yoksa hepsi
        assert_eq!(cycle_list(names.clone(), &["c".into(), "A".into()]), vec!["A".to_string(), "C".to_string()]);
        assert_eq!(cycle_list(names.clone(), &["yok".into()]), names);
    }

    #[test]
    fn mode_detection() {
        let bits = [16, 17, 18];
        assert_eq!(mode_of(1 << 15, &bits, 2), 0);
        assert_eq!(mode_of(1 << 16, &bits, 0), 1);
        assert_eq!(mode_of(1 << 17, &bits, 0), 2);
        assert_eq!(mode_of(0, &bits, 2), 2); // gecis aninda hicbiri basili degil
    }

    #[test]
    fn forced_mode_until_mouse_mode_changes() {
        let mut over = None;
        let mut step = |hw| apply_force(&mut over, hw, take_request().1);
        assert_eq!(step(0), 0);
        force_mode(Some(2));
        assert_eq!(step(0), 2);
        assert_eq!(step(0), 2); // fare ayni modda: zorlama surer
        assert_eq!(step(1), 1); // mod tusuna basildi: faredeki mod
        assert_eq!(step(1), 1);
        force_mode(Some(2));
        assert_eq!(step(1), 2);
        force_mode(None);
        assert_eq!(step(1), 1); // kural modsuz: faredeki moda don
        // profil + mod tek istek: ikisi birlikte alinir; sonradan gelen yeniden okuma modu silmez
        switch_profile(Some(1));
        reload_config();
        assert_eq!(take_request(), (true, 3));
        force_mode(Some(0));
        reload_config();
        assert_eq!(take_request(), (true, 2));
        assert_eq!(take_request(), (false, MODE_NONE));
    }

    #[test]
    fn dpi_register_is_one_based() {
        // kayittan: fare 1→2→3→4→1 donerken yazmac 0x1000, 0x2000, 0x3000, 0x4000, 0x1000
        assert_eq!(dpi_from_reg(0x1000), Some(0));
        for l in 0..crate::shared::DPI_LEVELS {
            assert_eq!(dpi_from_reg(dpi_to_reg(l)), Some(l)); // yazilan deger okununca ayni kademe
        }
        assert_eq!(dpi_from_reg(0x4000), Some(3));
        assert_eq!(dpi_from_reg(0x0000), None);
        assert_eq!(dpi_from_reg(0x5000), None);
    }

    #[test]
    fn speed_keeps_small_moves() {
        let mut s = Scaler::new(0.5);
        let moved: i32 = (0..10).map(|_| s.apply(1, 0).0).sum();
        assert_eq!(moved, 5); // 10 x 0.5, hicbiri kaybolmadan
        let mut f = Scaler::new(2.0);
        assert_eq!(f.apply(3, -2), (6, -4));
        assert_eq!(Scaler::new(1.0).apply(7, -1), (7, -1));
    }
}
