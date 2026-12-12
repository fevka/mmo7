//! Mad Catz .pr0 profilini (genelde UTF-16) Config'e cevirir.

use crate::config::{Config, Mode};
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
    let re_usage = Regex::new(r"usage=0x([0-9A-Fa-f]+) page=0x00000007 value=0x00000001").unwrap();
    let re_hid = Regex::new(r"buttonhid=0x000900([0-9A-Fa-f]{2})").unwrap();
    let re_assign = Regex::new(r"(?s)\[button=0x000900([0-9A-Fa-f]{2}) role=(\w+).*?command=([0-9a-fA-F-]+)").unwrap();
    let re_enter = Regex::new(r"shiftcommand=([0-9a-fA-F-]+)").unwrap();
    let re_name = Regex::new(r"name='([^']*)'").unwrap();
    let re_fallback = Regex::new(r"^\S+ fallback=([0-9a-fA-F-]+)").unwrap();

    // komutlar: ilk eylem blogunda basilan tuslar, sirasiyla
    let mut commands: HashMap<String, String> = HashMap::new();
    for chunk in text.split("[actioncommand=").skip(1) {
        let guid = chunk.split_whitespace().next().unwrap_or("").to_string();
        let first = chunk.split("[actionblock").nth(1).unwrap_or("");
        let names: Option<Vec<String>> = re_usage
            .captures_iter(first)
            .map(|c| hid_name(u32::from_str_radix(&c[1], 16).ok()?))
            .collect();
        let names = names.ok_or_else(|| format!("{guid}: desteklenmeyen tus"))?;
        commands.insert(guid, names.join("+"));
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
                keys.insert(u32::from_str_radix(&c[1], 16).unwrap().to_string(), cmd(&c[3])?);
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
                    Some(c) => cmd(&c[1])?,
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
        sensitivity: 1.0,
        profile: String::new(),
        dpi: None,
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
