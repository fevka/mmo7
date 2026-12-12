//! Surucu dongusu: fareyi okur, hareketi/tiklari Windows'a verir, ekstra tuslari kisayollara cevirir.
//! Fare cikarilip takilirsa yeniden baglanir; ayar dosyasi degisince yeniden yukler.

use crate::config::{combo_scans, Config};
use crate::{input, usb};
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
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
    keys: HashMap<u32, Vec<u16>>,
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
                .filter_map(|(b, k)| Some((b.parse().ok()?, combo_scans(k).ok()?)))
                .filter(|(_, v): &(u32, Vec<u16>)| !v.is_empty())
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

/// Fare o anki modunu mod tuslarindan biri hep basili olarak bildirir.
pub fn mode_of(buttons: u32, mode_bits: &[u32], current: usize) -> usize {
    mode_bits.iter().position(|&n| buttons & (1 << (n - 1)) != 0).unwrap_or(current)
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
    if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(crate::config::data_dir().join("mmo7_log.txt")) {
        let _ = f.write_all(line.as_bytes());
    }
}

fn session(config: &PathBuf, stop: &AtomicBool, status: &impl Fn(Status), shared: Option<&crate::shared::Shared>) -> Result<(), String> {
    let cfg = Config::load(config).unwrap_or_else(|e| {
        log(&format!("ayar okunamadi ({e}), bos ayar kullaniliyor"));
        Config::default()
    });
    let (mut mode_bits, mut modes) = compile(&cfg)?;
    let mut speed = Scaler::new(cfg.sensitivity);
    let mut dev = usb::Mmo7::open()?;
    log("MMO 7 baglandi");
    sync_dpi_from_mouse(&mut dev, shared);

    let mut stamp = mtime(config);
    let mut next_check = Instant::now();
    let mut mode: Option<usize> = None;
    let mut prev = 0u32;
    let mut held: HashMap<u32, Vec<u16>> = HashMap::new(); // basildigi andaki kisayol (mod degisse de dogru birakilsin)
    let mut held_mouse: Vec<u32> = vec![];
    let (mut rate_t, mut rate_n, mut rate_best) = (Instant::now(), 0u32, 0u32);

    let result = (|| -> Result<(), String> {
        while !stop.load(Ordering::Relaxed) {
            if Instant::now() >= next_check {
                next_check = Instant::now() + Duration::from_millis(500);
                let st = mtime(config);
                if st != stamp {
                    stamp = st;
                    match Config::load(config).and_then(|c| compile(&c).map(|r| (r, c.sensitivity))) {
                        Ok(((b, m), s)) => {
                            (mode_bits, modes) = (b, m);
                            speed = Scaler::new(s);
                            mode = mode.map(|i| i.min(modes.len() - 1));
                            log(&format!("ayarlar yeniden yuklendi (hiz {s:.2})"));
                        }
                        Err(e) => log(&format!("ayar dosyasi okunamadi, eskisi kullaniliyor: {e}")),
                    }
                }
            }
            let r = match dev.read()? {
                usb::Read::Report(r) => r,
                usb::Read::Timeout => continue,
            };
            let Some(rep) = usb::parse(&r) else { continue };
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
            if rep.wheel != 0 {
                input::wheel(rep.wheel);
            }
            let new_mode = mode_of(rep.buttons, &mode_bits, mode.unwrap_or(0)).min(modes.len() - 1);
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
            let changed = rep.buttons ^ prev;
            for n in 1..=22u32 {
                let bit = 1 << (n - 1);
                if changed & bit == 0 || mode_bits.contains(&n) {
                    continue;
                }
                let down = rep.buttons & bit != 0;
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
                if down {
                    if let Some(k) = keys.get(&n) {
                        input::press(k);
                        held.insert(n, k.clone());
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
        }
        Ok(())
    })();

    // basili kalan bir sey olmasin
    held_mouse.iter().for_each(|&n| input::button(n, false));
    held.values().for_each(|k| input::release(k));
    result
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mode_detection() {
        let bits = [16, 17, 18];
        assert_eq!(mode_of(1 << 15, &bits, 2), 0);
        assert_eq!(mode_of(1 << 16, &bits, 0), 1);
        assert_eq!(mode_of(1 << 17, &bits, 0), 2);
        assert_eq!(mode_of(0, &bits, 2), 2); // gecis aninda hicbiri basili degil
    }

    #[test]
    fn dpi_register_is_one_based() {
        // kayittan: fare 1→2→3→4→1 donerken yazmac 0x1000, 0x2000, 0x3000, 0x4000, 0x1000
        assert_eq!(dpi_from_reg(0x1000), Some(0));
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
