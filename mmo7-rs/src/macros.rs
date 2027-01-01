//! Makrolar: adimlar, kayit ve oynatma. Mad Catz yazilimindaki gibi uc asama: basinca, basiliyken, birakinca.

use crate::config::{combo_scans, scan_of};
use crate::input;
use serde::{Deserialize, Serialize};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};

/// Tusun degeri bununla basliyorsa kisayol degil, makro adidir
pub const MACRO_PREFIX: &str = "macro:";
/// Tus basisi oyunlarin gorecegi kadar surer; adimlar arasinda da ayni kadar ara verilir.
pub const TAP_MS: u64 = 20;
pub const WAIT_MAX: u64 = 600_000;
pub const TIMES_MAX: u32 = 1000;
/// Makroda kullanilabilen fare eylemleri, listede gosterildigi sirayla (input::MOUSE_SCAN + sira + 1)
pub const MOUSE: [&str; 7] = ["mouse1", "mouse2", "mouse3", "mouse4", "mouse5", "wheelup", "wheeldown"];

#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Repeat {
    /// basinca `times` kez
    #[default]
    Once,
    /// tus basili oldugu surece
    Held,
    /// bas: baslar, tekrar bas: durur
    Toggle,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Macro {
    pub repeat: Repeat,
    pub times: u32,
    /// iki tekrar arasindaki bekleme (ms)
    pub gap: u64,
    /// yalniz Held: tekrar baslamadan once bir kez
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub start: Vec<String>,
    /// "ctrl+c" bas-birak, "tap 500 w" 500 ms basili tut, "down shift" basili tut, "up shift" birak,
    /// "wait 100" bekle (ms), "text merhaba" yazi yaz. Tus yerine MOUSE adlari da olur.
    pub steps: Vec<String>,
    /// tus birakilinca bir kez (Toggle'da kullanilmaz)
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub release: Vec<String>,
}

impl Default for Macro {
    fn default() -> Self {
        Macro { repeat: Repeat::Once, times: 1, gap: 0, start: vec![], steps: vec![], release: vec![] }
    }
}

impl Macro {
    pub fn validate(&self) -> Result<(), String> {
        if !(1..=TIMES_MAX).contains(&self.times) || self.gap > WAIT_MAX {
            return Err("tekrar ayari gecersiz".into());
        }
        [&self.start, &self.steps, &self.release].into_iter().flatten().try_for_each(|s| parse_step(s).map(drop))
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Kind {
    Tap,
    Down,
    Up,
    Wait,
    Text,
}

/// Adimin parcalari: (tur, sure ms, tus ya da yazi). Duzenleyici bunlari degistirip join_step ile geri yazar.
pub fn split_step(s: &str) -> (Kind, u64, &str) {
    let Some((word, rest)) = s.split_once(' ') else { return (Kind::Tap, TAP_MS, s) };
    match word {
        "down" => (Kind::Down, 0, rest),
        "up" => (Kind::Up, 0, rest),
        "wait" => (Kind::Wait, rest.parse().unwrap_or(u64::MAX), ""),
        "text" => (Kind::Text, 0, rest),
        "tap" => match rest.split_once(' ') {
            Some((ms, k)) => (Kind::Tap, ms.parse().unwrap_or(u64::MAX), k),
            None => (Kind::Tap, u64::MAX, rest),
        },
        _ => (Kind::Tap, TAP_MS, s),
    }
}

pub fn join_step(kind: Kind, ms: u64, val: &str) -> String {
    match kind {
        Kind::Tap if ms == TAP_MS => val.to_string(),
        Kind::Tap => format!("tap {ms} {val}"),
        Kind::Down => format!("down {val}"),
        Kind::Up => format!("up {val}"),
        Kind::Wait => format!("wait {ms}"),
        Kind::Text => format!("text {val}"),
    }
}

#[derive(Clone, Debug, PartialEq)]
pub enum Step {
    Tap(Vec<u16>, u64),
    Down(Vec<u16>),
    Up(Vec<u16>),
    Wait(u64),
    Text(String),
}

fn scans(val: &str) -> Result<Vec<u16>, String> {
    if let Some(i) = MOUSE.iter().position(|m| *m == val) {
        return Ok(vec![input::MOUSE_SCAN + i as u16 + 1]);
    }
    combo_scans(val)
}

pub fn parse_step(s: &str) -> Result<Step, String> {
    let (kind, ms, val) = split_step(s);
    if ms > WAIT_MAX {
        return Err(format!("gecersiz sure: {s:?}"));
    }
    Ok(match kind {
        Kind::Tap => Step::Tap(scans(val)?, ms),
        Kind::Down => Step::Down(scans(val)?),
        Kind::Up => Step::Up(scans(val)?),
        Kind::Wait => Step::Wait(ms),
        Kind::Text => Step::Text(val.to_string()),
    })
}

/// Bas/birak olaylari (ms, basildi mi, tus) -> adimlar. Pes pese bas+birak tek adim olur; `timed` ise basili
/// tutma ve araliklar da yazilir.
pub fn from_events(events: &[(u64, bool, String)], timed: bool) -> Vec<String> {
    let mut out = vec![];
    let mut i = 0;
    while let Some((at, down, key)) = events.get(i) {
        let mut end = *at;
        match events.get(i + 1) {
            Some((up_at, false, k)) if *down && k == key => {
                let held = if timed { (up_at - at).max(TAP_MS) } else { TAP_MS };
                out.push(join_step(Kind::Tap, held, key));
                (end, i) = (*up_at, i + 1);
            }
            _ => out.push(join_step(if *down { Kind::Down } else { Kind::Up }, 0, key)),
        }
        i += 1;
        // oynatici her adimdan sonra zaten TAP_MS bekler
        let gap = events.get(i).map_or(0, |e| e.0.saturating_sub(end)).saturating_sub(TAP_MS);
        if timed && gap > 0 {
            out.push(join_step(Kind::Wait, gap.min(WAIT_MAX), ""));
        }
    }
    out
}

/// Oynatilmaya hazir makro
pub struct Plan {
    times: u32,
    gap: u64,
    start: Vec<Step>,
    steps: Vec<Step>,
    release: Vec<Step>,
}

impl Plan {
    pub fn new(m: &Macro) -> Plan {
        let p = |v: &[String]| v.iter().filter_map(|s| parse_step(s).ok()).collect();
        Plan { times: m.times, gap: m.gap, start: p(&m.start), steps: p(&m.steps), release: p(&m.release) }
    }
}

/// Oynaticinin urettigi girdi (testte kaydedilir, gercekte Windows'a gider)
pub enum Out<'a> {
    Key(bool, &'a [u16]),
    Text(&'a str),
}

/// Calisan makro. Kendi is parcaciginda oynar: beklemeler fareyi dondurmasin. Drop edilince hemen durur
/// ve basili biraktigi tuslari kaldirir.
pub struct Player {
    abort: Arc<AtomicBool>,
    up: Arc<AtomicBool>,
    thread: Option<std::thread::JoinHandle<()>>,
    pub repeat: Repeat,
}

impl Player {
    pub fn start(plan: Arc<Plan>, repeat: Repeat) -> Player {
        let (abort, up) = (Arc::new(AtomicBool::new(false)), Arc::new(AtomicBool::new(false)));
        let (a, u) = (abort.clone(), up.clone());
        let thread = std::thread::spawn(move || {
            play(&plan, repeat, &a, &u, &mut |o| match o {
                Out::Key(true, k) => input::press(k),
                Out::Key(false, k) => input::release(k),
                Out::Text(s) => input::text(s),
            })
        });
        Player { abort, up, thread: Some(thread), repeat }
    }

    /// Fare tusu birakildi (ya da ac/kapa makrosunda ikinci basis): tekrar biter, "birakinca" adimlari oynar
    pub fn button_up(&self) {
        self.up.store(true, Ordering::Relaxed);
    }

    pub fn running(&self) -> bool {
        self.thread.as_ref().is_some_and(|t| !t.is_finished())
    }
}

impl Drop for Player {
    fn drop(&mut self) {
        self.abort.store(true, Ordering::Relaxed);
        if let Some(t) = self.thread.take() {
            let _ = t.join(); // en fazla birkac ms: beklemeler abort'a bakar
        }
    }
}

/// `stop` olursa erken doner (false)
fn nap(ms: u64, stop: &dyn Fn() -> bool) -> bool {
    let end = Instant::now() + Duration::from_millis(ms);
    while !stop() {
        let left = end.saturating_duration_since(Instant::now());
        if left.is_zero() {
            return true;
        }
        std::thread::sleep(left.min(Duration::from_millis(5)));
    }
    false
}

fn run(steps: &[Step], stop: &dyn Fn() -> bool, down: &mut Vec<u16>, out: &mut dyn FnMut(Out)) -> bool {
    for s in steps {
        if stop() {
            return false;
        }
        match s {
            Step::Wait(ms) => {
                if !nap(*ms, stop) {
                    return false;
                }
                continue;
            }
            Step::Tap(k, ms) => {
                out(Out::Key(true, k));
                nap(*ms, stop);
                out(Out::Key(false, k));
            }
            Step::Down(k) => {
                let new: Vec<u16> = k.iter().copied().filter(|s| !down.contains(s)).collect();
                out(Out::Key(true, &new));
                down.extend(new);
            }
            Step::Up(k) => {
                let (up, rest): (Vec<u16>, Vec<u16>) = down.iter().partition(|s| k.contains(s));
                *down = rest;
                out(Out::Key(false, &up));
            }
            Step::Text(t) => out(Out::Text(t)),
        }
        nap(TAP_MS, stop);
    }
    !stop()
}

fn play(p: &Plan, repeat: Repeat, abort: &AtomicBool, up: &AtomicBool, out: &mut dyn FnMut(Out)) {
    let aborted = || abort.load(Ordering::Relaxed);
    let ended = || aborted() || up.load(Ordering::Relaxed);
    let gap = p.gap.max(TAP_MS); // bos ya da beklemesiz makro islemciyi doldurmasin
    let mut down: Vec<u16> = vec![];
    if repeat == Repeat::Once {
        // tus erken birakilsa da sonuna kadar oynar
        for i in 0..p.times {
            if (i > 0 && !nap(gap, &aborted)) || !run(&p.steps, &aborted, &mut down, out) {
                break;
            }
        }
    } else if repeat == Repeat::Toggle || run(&p.start, &ended, &mut down, out) {
        while run(&p.steps, &ended, &mut down, out) && nap(gap, &ended) {}
    }
    let after = repeat != Repeat::Toggle && !p.release.is_empty();
    while after && !ended() {
        std::thread::sleep(Duration::from_millis(5));
    }
    if !down.is_empty() {
        out(Out::Key(false, &std::mem::take(&mut down)));
    }
    if after {
        run(&p.release, &aborted, &mut down, out);
        if !down.is_empty() {
            out(Out::Key(false, &down));
        }
    }
}

/// Kayitta gorulen tusun adi; listede olmayan tus kaydedilmez
pub fn known(name: &str) -> bool {
    scan_of(name).is_some()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn strs(v: &[&str]) -> Vec<String> {
        v.iter().map(|s| s.to_string()).collect()
    }

    #[test]
    fn steps_parse_and_round_trip() {
        assert_eq!(parse_step("ctrl+c").unwrap(), Step::Tap(vec![0x1D, 0x2E], TAP_MS));
        assert_eq!(parse_step("down").unwrap(), Step::Tap(combo_scans("down").unwrap(), TAP_MS)); // ok tusu
        assert_eq!(parse_step("tap 1500 c").unwrap(), Step::Tap(vec![0x2E], 1500));
        assert_eq!(parse_step("down ctrl").unwrap(), Step::Down(vec![0x1D]));
        assert_eq!(parse_step("mouse2").unwrap(), Step::Tap(vec![input::MOUSE_SCAN + 2], TAP_MS));
        assert_eq!(parse_step("text a b+c").unwrap(), Step::Text("a b+c".into()));
        for bad in ["wait 600001", "wait x", "down yok", "tap x c", "tap 5"] {
            assert!(parse_step(bad).is_err(), "{bad}");
        }
        for s in ["ctrl+c", "tap 1500 c", "down ctrl", "up ctrl", "wait 250", "text a b", "up", ""] {
            let (k, ms, v) = split_step(s);
            assert_eq!(join_step(k, ms, v), s);
        }
    }

    #[test]
    fn recording_keeps_timing() {
        let ev = |ms, d, k: &str| (ms, d, k.to_string());
        let e = [ev(0, true, "shift"), ev(100, true, "a"), ev(350, false, "a"), ev(360, false, "shift"), ev(860, true, "b"), ev(865, false, "b")];
        assert_eq!(from_events(&e, true), strs(&["down shift", "wait 80", "tap 250 a", "up shift", "wait 480", "b"]));
        assert_eq!(from_events(&e, false), strs(&["down shift", "a", "up shift", "b"]));
    }

    /// Makroyu oynatir; n. ciktida fare tusu birakilir (0: bastan birakilmis)
    fn log(m: &Macro, up_at: usize) -> String {
        let (abort, up, mut v) = (AtomicBool::new(false), AtomicBool::new(up_at == 0), vec![]);
        play(&Plan::new(m), m.repeat, &abort, &up, &mut |o| {
            v.push(match o {
                Out::Key(d, k) => format!("{}{}", if d { '+' } else { '-' }, k.iter().map(|k| crate::config::name_of(*k).unwrap()).collect::<String>()),
                Out::Text(t) => t.to_string(),
            });
            if v.len() == up_at {
                up.store(true, Ordering::Relaxed);
            }
        });
        v.join(" ")
    }

    #[test]
    fn stages_play_in_order() {
        let m = |repeat| Macro { repeat, start: strs(&["s"]), steps: strs(&["down w", "a"]), release: strs(&["r"]), ..Default::default() };
        // bir kez: erken birakilsa da sonuna kadar; basili kalan w, birakinca adimlarindan once kalkar
        assert_eq!(log(&m(Repeat::Once), 0), "+w +a -a -w +r -r");
        assert_eq!(log(&Macro { times: 2, release: vec![], ..m(Repeat::Once) }, 0), "+w +a -a + +a -a -w");
        // basiliyken: once baslangic, sonra birakilana kadar tekrar
        assert_eq!(log(&m(Repeat::Held), 8), "+s -s +w +a -a + +a -a -w +r -r");
        // ac/kapa: baslangic ve birakinca asamalari yok
        assert_eq!(log(&m(Repeat::Toggle), 3), "+w +a -a -w");
        assert_eq!(log(&Macro { steps: strs(&["text gg"]), ..Default::default() }, 0), "gg");
    }
}
