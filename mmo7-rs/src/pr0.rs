//! Mad Catz .pr0 profilini (genelde UTF-16) Config'e cevirir.

use crate::config::{Config, Mode};
use crate::macros::{from_events, Macro, Repeat, MACRO_PREFIX};
use regex::Regex;
use std::collections::{BTreeMap, HashMap};

/// HID klavye kullanim kodu -> tus adi (config::scan_table adlari)
fn hid_name(u: u32) -> Option<String> {
    Some(match u {
        0x04..=0x1D => ((b'a' + (u - 0x04) as u8) as char).to_string(),
        0x1E..=0x27 => ((u - 0x1D) % 10).to_string(),
        0x3A..=0x45 => format!("f{}", u - 0x39),
        0x68..=0x73 => format!("f{}", u - 0x5B),
        0x59..=0x61 => format!("num{}", u - 0x58),
        _ => match u {
            0x28 => "enter", 0x29 => "esc", 0x2A => "backspace", 0x2B => "tab", 0x2C => "space", 0x2D => "-",
            0x2E => "=", 0x2F => "[", 0x30 => "]", 0x31 => "\\", 0x33 => ";", 0x34 => "'", 0x35 => "`",
            0x36 => ",", 0x37 => ".", 0x38 => "/", 0x64 => "<",
            0x49 => "insert", 0x4A => "home", 0x4B => "pageup", 0x4C => "delete", 0x4D => "end", 0x4E => "pagedown",
            0x4F => "right", 0x50 => "left", 0x51 => "down", 0x52 => "up",
            0x54 => "num/", 0x55 => "num*", 0x56 => "num-", 0x57 => "numplus", 0x58 => "numenter", 0x62 => "num0",
            0x63 => "num.",
            0xE0 => "ctrl", 0xE1 => "shift", 0xE2 => "alt", 0xE4 => "rctrl", 0xE5 => "rshift", 0xE6 => "ralt",
            _ => return None,
        }
        .to_string(),
    })
}

pub fn decode(raw: &[u8]) -> String {
    if raw.len() >= 2 && raw[..2] == [0xFF, 0xFE] {
        let w: Vec<u16> = raw[2..].chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]])).collect();
        String::from_utf16_lossy(&w)
    } else if raw.len() >= 2 && raw[..2] == [0xFE, 0xFF] {
        let w: Vec<u16> = raw[2..].chunks_exact(2).map(|c| u16::from_be_bytes([c[0], c[1]])).collect();
        String::from_utf16_lossy(&w)
    } else {
        String::from_utf8_lossy(raw).into_owned()
    }
}

struct Shift {
    name: String,
    sel: Vec<u32>,
    fallback: Option<String>,
    keys: BTreeMap<String, String>,
    on_enter: String,
}

pub fn convert(text: &str) -> Result<Config, String> {
    let re_usage = Regex::new(r"usage=0x([0-9A-Fa-f]+) page=0x00000007( value=0x00000001)?").unwrap();
    let re_cmd_name = Regex::new(r"^\S+ name=(?:'([^']*)'|([^\s\]]+))").unwrap();
    let re_hid = Regex::new(r"buttonhid=0x000900([0-9A-Fa-f]{2})").unwrap();
    let re_assign = Regex::new(r"(?s)\[button=0x000900([0-9A-Fa-f]{2}) role=(\w+).*?command=([0-9a-fA-F-]+)").unwrap();
    let re_enter = Regex::new(r"shiftcommand=([0-9a-fA-F-]+)").unwrap();
    let re_name = Regex::new(r"name='([^']*)'").unwrap();
    let re_fallback = Regex::new(r"^\S+ fallback=([0-9a-fA-F-]+)").unwrap();

    // komutlar: (ilk blokta basilan tuslar "ctrl+a", tusa atanacak deger: ayni kisayol ya da "macro:ad")
    let mut commands: HashMap<String, (String, String)> = HashMap::new();
    let mut macros: BTreeMap<String, Macro> = BTreeMap::new();
    for chunk in text.split("[actioncommand=").skip(1) {
        let guid = chunk.split_whitespace().next().unwrap_or("").to_string();
        let mut blocks = chunk.split("[actionblock").skip(1);
        let mut events = |want: &str| -> Result<Vec<(bool, String)>, String> {
            let b = blocks.next().filter(|b| want.is_empty() || b.split(']').next().is_some_and(|h| h.contains(want))).unwrap_or("");
            re_usage
                .captures_iter(b)
                .map(|c| Some((c.get(2).is_some(), hid_name(u32::from_str_radix(&c[1], 16).ok()?)?)))
                .collect::<Option<_>>()
                .ok_or_else(|| format!("{guid}: desteklenmeyen tus"))
        };
        let (first, repeat, release) = (events("")?, events("type=repeat")?, events("type=release")?);
        let joined = first.iter().filter(|e| e.0).map(|e| e.1.clone()).collect::<Vec<_>>().join("+");
        // hepsi basilip sonra (ya da fare tusu kalkinca) birakiliyorsa duz kisayol; digerleri makro
        let chord = !first.windows(2).any(|w| !w[0].0 && w[1].0) && repeat.is_empty() && !release.iter().any(|e| e.0);
        let value = if chord {
            joined.clone()
        } else {
            let base = re_cmd_name.captures(chunk).and_then(|c| c.get(1).or(c.get(2))).map_or("Macro", |m| m.as_str()).to_string();
            let name = (1..).map(|i| if i == 1 { base.clone() } else { format!("{base} ({i})") }).find(|n| !macros.contains_key(n)).unwrap();
            // profildeki bekleme sureleri okunmaz: ornegi elimizde yok
            let steps = |e: &[(bool, String)]| from_events(&e.iter().map(|(d, k)| (0, *d, k.clone())).collect::<Vec<_>>(), false);
            let (start, steps, release) = (steps(&first), steps(&repeat), steps(&release));
            let m = if repeat.is_empty() {
                Macro { steps: start, release, ..Default::default() }
            } else {
                Macro { repeat: Repeat::Held, start, steps, release, ..Default::default() }
            };
            macros.insert(name.clone(), m);
            format!("{MACRO_PREFIX}{name}")
        };
        commands.insert(guid, (joined, value));
    }

    let mut shifts: HashMap<String, Shift> = HashMap::new();
    for chunk in text.split("[shift=").skip(1) {
        let chunk = chunk.split("[member=").next().unwrap_or(chunk);
        let guid = chunk.split_whitespace().next().unwrap_or("").to_string();
        let head = chunk.split("[assignments").next().unwrap_or("");
        let cmd = |g: &str| commands.get(g).cloned().ok_or_else(|| format!("profilde olmayan komut {g}"));
        let mut keys = BTreeMap::new();
        for c in re_assign.captures_iter(chunk) {
            if &c[2] != "unprogrammed" {
                keys.insert(u32::from_str_radix(&c[1], 16).unwrap().to_string(), cmd(&c[3])?.1);
            }
        }
        shifts.insert(
            guid,
            Shift {
                name: re_name.captures(chunk).map(|c| c[1].to_string()).unwrap_or_default(),
                sel: re_hid.captures_iter(head).map(|c| u32::from_str_radix(&c[1], 16).unwrap()).collect(),
                fallback: re_fallback.captures(chunk).map(|c| c[1].to_string()),
                keys,
                on_enter: match re_enter.captures(chunk) {
                    Some(c) => cmd(&c[1])?.0,
                    None => String::new(),
                },
            },
        );
    }

    // modlar: secimi tek bir mod tusu olanlar ("Shift" butonlu varyantlar atlanir)
    let mut modes: Vec<(u32, Mode)> = shifts
        .values()
        .filter(|s| s.sel.len() == 1)
        .map(|s| {
            // kendi atamasi olmayan tuslar fallback modundan gelir
            let mut keys = s.fallback.as_ref().and_then(|f| shifts.get(f)).map(|f| f.keys.clone()).unwrap_or_default();
            keys.extend(s.keys.clone());
            (s.sel[0], Mode { name: s.name.clone(), on_enter: s.on_enter.clone(), keys, labels: Default::default() })
        })
        .collect();
    modes.sort_by_key(|(b, _)| *b);
    if modes.is_empty() {
        return Err("profilde mod bulunamadi; dosya bir Mad Catz .pr0 profili mi?".into());
    }
    let cfg = Config {
        mode_bits: modes.iter().map(|(b, _)| *b).collect(),
        modes: modes.into_iter().map(|(_, m)| m).collect(),
        macros,
        ..Config::default()
    };
    cfg.validate()?;
    Ok(cfg)
}

pub fn load(path: &std::path::Path) -> Result<Config, String> {
    convert(&decode(&std::fs::read(path).map_err(|e| e.to_string())?))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn key_sequence_becomes_macro() {
        let key = |u: u32, down: bool| format!("[action device=keyboard usage=0x{u:08X} page=0x00000007{}]", if down { " value=0x00000001" } else { "" });
        let text = format!(
            "[actioncommand=aa-1 name=Seri [actionblock=macro {}{}{}{}{}{}] [actionblock type=repeat] [actionblock=macro type=release]]\n\
             [shift=bb-1 name='Mode 1' [buttonhid=0x00090010] [assignments [button=0x00090006 role=x command=aa-1]]]",
            key(0xE1, true), key(0x04, true), key(0x04, false), key(0xE1, false), key(0x05, true), key(0x05, false)
        );
        let c = convert(&text).unwrap();
        assert_eq!(c.modes[0].keys["6"], "macro:Seri");
        assert_eq!(c.macros["Seri"], Macro { steps: ["down shift", "a", "up shift", "b"].map(String::from).to_vec(), ..Default::default() });
        let held = text.replace("type=repeat]", &format!("type=repeat {}{}]", key(0x06, true), key(0x06, false)));
        let m = &convert(&held).unwrap().macros["Seri"];
        assert_eq!((m.repeat, &m.steps[..], m.start.len()), (Repeat::Held, &["c".to_string()][..], 4));
    }

    #[test]
    fn hid_names() {
        assert_eq!(hid_name(0x04).as_deref(), Some("a"));
        assert_eq!(hid_name(0x1E).as_deref(), Some("1"));
        assert_eq!(hid_name(0x27).as_deref(), Some("0"));
        assert_eq!(hid_name(0x45).as_deref(), Some("f12"));
        assert_eq!(hid_name(0x68).as_deref(), Some("f13"));
        assert_eq!(hid_name(0x59).as_deref(), Some("num1"));
        assert_eq!(hid_name(0x62).as_deref(), Some("num0"));
        for u in [0x04, 0x27, 0x3A, 0x68, 0x73, 0x59, 0x62, 0x4D, 0x2F, 0x57, 0xE6] {
            assert!(crate::config::scan_of(&hid_name(u).unwrap()).is_some(), "{u:#x}");
        }
    }

    /// Kullanicinin gercek WoW profili, Python surumunun urettigi ayarla birebir ayni olmali.
    #[test]
    fn real_profile_matches_python_output() {
        let pr0 = std::path::Path::new(r"D:\Mmo7Wow.pr0");
        let py = std::path::Path::new(concat!(env!("CARGO_MANIFEST_DIR"), r"\testdata\mmo7_keys.json"));
        if !pr0.exists() || !py.exists() {
            return; // baska makinede atla
        }
        let ours = load(pr0).unwrap();
        let theirs: Config = serde_json::from_str(&std::fs::read_to_string(py).unwrap()).unwrap();
        assert_eq!(ours, theirs);
    }
}
