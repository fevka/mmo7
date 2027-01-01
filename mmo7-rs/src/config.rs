//! Ayar dosyasi (mmo7_keys.json) ve tus adlari -> fiziksel tarama kodlari.

use crate::macros::{Macro, MACRO_PREFIX};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::PathBuf;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Mode {
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub on_enter: String,
    /// fare tus numarasi ("6") -> kombinasyon ("ctrl+alt+num1")
    #[serde(default)]
    pub keys: BTreeMap<String, String>,
    /// fare tus numarasi -> kullanicinin tusa verdigi isim ("Harita"); yalniz ayar penceresinde gosterilir
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub labels: BTreeMap<String, String>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Config {
    /// Farenin o anki modunu bildiren, hep basili duran tus numaralari (mod 1, 2, 3)
    #[serde(default)]
    pub mode_bits: Vec<u32>,
    pub modes: Vec<Mode>,
    /// Imlec hizi carpani (1.0 = farenin kendi hizi). Farenin DPI tusuyla birlikte calisir.
    #[serde(default = "one")]
    pub sensitivity: f32,
    /// Yalniz calisma kopyasinda: hangi profilin kopyasi oldugu. Ad ile icerik tek dosyada, tek seferde
    /// yazilir; ayri dosyada tutulsa iki yazma arasinda birbirini tutmayabilirdi.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub profile: String,
    /// Bu profile gecilince farenin DPI kademesi (0 tabanli); None: kademeye dokunulmaz
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub dpi: Option<u32>,
    /// Hassas nisan (13) basili tutulurken imlec hizinin carpani; tusa kisayol atanmissa kullanilmaz
    #[serde(default = "precision_default")]
    pub precision: f32,
    /// ad -> makro; tusa "macro:ad" yazilarak atanir
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub macros: BTreeMap<String, Macro>,
}

pub const PRECISION_STEPS: [f32; 19] = [0.05, 0.1, 0.15, 0.2, 0.25, 0.3, 0.35, 0.4, 0.45, 0.5, 0.55, 0.6, 0.65, 0.7, 0.75, 0.8, 0.85, 0.9, 0.95];

fn precision_default() -> f32 {
    0.4
}

/// Tekerlek yukari/asagi icin sanal tus numaralari (fare 22 tus bildirir; bunlar ayarda tus gibi atanir)
pub const WHEEL_UP: u32 = 23;
pub const WHEEL_DOWN: u32 = 24;

fn one() -> f32 {
    1.0
}

pub const SENS_MIN: f32 = 0.25;
pub const SENS_MAX: f32 = 3.0;

impl Default for Config {
    fn default() -> Self {
        Config {
            mode_bits: vec![16, 17, 18],
            modes: (1..=3)
                .map(|i| Mode { name: format!("Mode {i}"), on_enter: String::new(), keys: BTreeMap::new(), labels: BTreeMap::new() })
                .collect(),
            sensitivity: 1.0,
            profile: String::new(),
            dpi: None,
            precision: precision_default(),
            macros: BTreeMap::new(),
        }
    }
}

/// Tus adi -> tarama kodu (set 1). 0xE0xx = genisletilmis tus. Klavye duzeninden bagimsiz,
/// eski Mad Catz surucusunun gonderdigi fiziksel tuslarla ayni.
pub fn scan_table() -> &'static [(&'static str, u16)] {
    &[
        ("q", 0x10), ("w", 0x11), ("e", 0x12), ("r", 0x13), ("t", 0x14), ("y", 0x15), ("u", 0x16),
        ("i", 0x17), ("o", 0x18), ("p", 0x19), ("a", 0x1E), ("s", 0x1F), ("d", 0x20), ("f", 0x21),
        ("g", 0x22), ("h", 0x23), ("j", 0x24), ("k", 0x25), ("l", 0x26), ("z", 0x2C), ("x", 0x2D),
        ("c", 0x2E), ("v", 0x2F), ("b", 0x30), ("n", 0x31), ("m", 0x32),
        ("1", 0x02), ("2", 0x03), ("3", 0x04), ("4", 0x05), ("5", 0x06), ("6", 0x07), ("7", 0x08),
        ("8", 0x09), ("9", 0x0A), ("0", 0x0B),
        ("-", 0x0C), ("=", 0x0D), ("[", 0x1A), ("]", 0x1B), ("\\", 0x2B), (";", 0x27), ("'", 0x28),
        ("`", 0x29), (",", 0x33), (".", 0x34), ("/", 0x35), ("<", 0x56),
        ("esc", 0x01), ("backspace", 0x0E), ("tab", 0x0F), ("enter", 0x1C), ("space", 0x39),
        ("ctrl", 0x1D), ("shift", 0x2A), ("alt", 0x38), ("rshift", 0x36), ("rctrl", 0xE01D), ("ralt", 0xE038),
        ("f1", 0x3B), ("f2", 0x3C), ("f3", 0x3D), ("f4", 0x3E), ("f5", 0x3F), ("f6", 0x40), ("f7", 0x41),
        ("f8", 0x42), ("f9", 0x43), ("f10", 0x44), ("f11", 0x57), ("f12", 0x58),
        ("f13", 0x64), ("f14", 0x65), ("f15", 0x66), ("f16", 0x67), ("f17", 0x68), ("f18", 0x69),
        ("f19", 0x6A), ("f20", 0x6B), ("f21", 0x6C), ("f22", 0x6D), ("f23", 0x6E), ("f24", 0x76),
        ("num7", 0x47), ("num8", 0x48), ("num9", 0x49), ("num4", 0x4B), ("num5", 0x4C), ("num6", 0x4D),
        ("num1", 0x4F), ("num2", 0x50), ("num3", 0x51), ("num0", 0x52), ("num.", 0x53),
        ("num-", 0x4A), ("numplus", 0x4E), ("num*", 0x37), ("num/", 0xE035), ("numenter", 0xE01C),
        ("home", 0xE047), ("up", 0xE048), ("pageup", 0xE049), ("left", 0xE04B), ("right", 0xE04D),
        ("end", 0xE04F), ("down", 0xE050), ("pagedown", 0xE051), ("insert", 0xE052), ("delete", 0xE053),
    ]
}

pub fn scan_of(name: &str) -> Option<u16> {
    let n = name.trim().to_lowercase();
    scan_table().iter().find(|(k, _)| *k == n).map(|&(_, v)| v)
}

pub fn name_of(scan: u16) -> Option<&'static str> {
    scan_table().iter().find(|&&(_, v)| v == scan).map(|&(k, _)| k)
}

/// "ctrl+alt+num1" -> tarama kodlari. "+" ayirici; o yuzden hicbir tus adinda "+" yok (numplus).
pub fn combo_scans(combo: &str) -> Result<Vec<u16>, String> {
    if combo.trim().is_empty() {
        return Ok(vec![]);
    }
    combo.split('+').map(|p| scan_of(p).ok_or_else(|| format!("bilinmeyen tus adi: {p:?}"))).collect()
}

impl Config {
    /// Her adin gecerli oldugunu dogrular; bozuk ayar kaydedilmesin/yuklenmesin.
    pub fn validate(&self) -> Result<(), String> {
        if self.modes.is_empty() {
            return Err("ayarda hic mod yok".into());
        }
        if !(SENS_MIN..=SENS_MAX).contains(&self.sensitivity) {
            return Err(format!("hiz {} ile {} arasinda olmali", SENS_MIN, SENS_MAX));
        }
        if !(0.05..=1.0).contains(&self.precision) {
            return Err("hassas nisan hizi 0.05 ile 1.00 arasinda olmali".into());
        }
        if self.dpi.is_some_and(|l| l >= crate::shared::DPI_LEVELS) {
            return Err(format!("DPI kademesi 1 ile {} arasinda olmali", crate::shared::DPI_LEVELS));
        }
        for (name, m) in &self.macros {
            m.validate().map_err(|e| format!("makro {name}: {e}"))?;
        }
        for m in &self.modes {
            combo_scans(&m.on_enter).map_err(|e| format!("{}: {e}", m.name))?;
            for (b, k) in &m.keys {
                b.parse::<u32>().map_err(|_| format!("{}: gecersiz tus numarasi {b:?}", m.name))?;
                match k.strip_prefix(MACRO_PREFIX) {
                    Some(name) if self.macros.contains_key(name) => {}
                    Some(name) => return Err(format!("{} / tus {b}: makro yok: {name}", m.name)),
                    None => drop(combo_scans(k).map_err(|e| format!("{} / tus {b}: {e}", m.name))?),
                }
            }
        }
        Ok(())
    }

    pub fn load(path: &std::path::Path) -> Result<Config, String> {
        let text = std::fs::read_to_string(path).map_err(|e| e.to_string())?;
        let c: Config = serde_json::from_str(&text).map_err(|e| e.to_string())?;
        c.validate()?;
        Ok(c)
    }

    /// Gecici dosyaya yazip yerine koyar: surucu yarim yazilmis dosya okumasin.
    pub fn save(&self, path: &std::path::Path) -> Result<(), String> {
        self.validate()?;
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
        }
        // surece ve ana ozel ad: ayar penceresi ile tepsi ayni anda yazarsa biri digerinin gecici dosyasini
        // tasiyip yarim birakmasin; yerine koyma (rename) tek adimdir, son yazan kazanir
        let nanos = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos()).unwrap_or(0);
        let tmp = path.with_extension(format!("json.{}.{nanos}.tmp", std::process::id()));
        let text = serde_json::to_string_pretty(self).map_err(|e| e.to_string())?;
        std::fs::write(&tmp, text).map_err(|e| e.to_string())?;
        std::fs::rename(&tmp, path).map_err(|e| e.to_string())
    }
}

/// %APPDATA%\MMO7
pub fn data_dir() -> PathBuf {
    std::env::var_os("APPDATA").map(PathBuf::from).unwrap_or_else(|| PathBuf::from(".")).join("MMO7")
}

pub fn config_path() -> PathBuf {
    data_dir().join("mmo7_keys.json")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn macro_references() {
        let mut c = Config::default();
        c.modes[0].keys.insert("6".into(), "macro:Kombo".into());
        assert!(c.validate().is_err()); // olmayan makro
        c.macros.insert("Kombo".into(), serde_json::from_str(r#"{"repeat":"held","steps":["1","wait 50"]}"#).unwrap());
        assert!(c.validate().is_ok());
        let back: Config = serde_json::from_str(&serde_json::to_string(&c).unwrap()).unwrap();
        assert_eq!(back, c);
    }

    #[test]
    fn old_config_gets_default_precision() {
        let c: Config = serde_json::from_str(r#"{"modes":[{"name":"Mode 1","keys":{}}]}"#).unwrap();
        assert_eq!(c.precision, 0.4);
        assert!(c.validate().is_ok());
        assert!(Config { precision: 2.0, ..Config::default() }.validate().is_err());
    }

    #[test]
    fn parallel_saves_do_not_collide() {
        let path = std::env::temp_dir().join(format!("mmo7_parallel_{}.json", std::process::id()));
        let writers: Vec<_> = (0..4)
            .map(|i| {
                let path = path.clone();
                std::thread::spawn(move || {
                    let mut c = Config::default();
                    c.modes[0].on_enter = format!("f{}", i + 1);
                    (0..50).try_for_each(|_| c.save(&path))
                })
            })
            .collect();
        for w in writers {
            w.join().unwrap().unwrap(); // ayni gecici dosya adi olsaydi rename "dosya yok" ile duserdi
        }
        assert!(Config::load(&path).is_ok());
        let _ = std::fs::remove_file(&path);
    }

    #[test]
    fn combos() {
        assert_eq!(combo_scans("ctrl+alt+num0").unwrap(), vec![0x1D, 0x38, 0x52]);
        assert_eq!(combo_scans("ctrl+alt+end").unwrap(), vec![0x1D, 0x38, 0xE04F]);
        assert_eq!(combo_scans("ctrl+alt+-").unwrap(), vec![0x1D, 0x38, 0x0C]);
        assert_eq!(combo_scans("ctrl+alt+\\").unwrap(), vec![0x1D, 0x38, 0x2B]);
        assert_eq!(combo_scans("ctrl+numplus").unwrap(), vec![0x1D, 0x4E]);
        assert_eq!(combo_scans("").unwrap(), Vec::<u16>::new());
        assert!(combo_scans("ctrl+bogus").is_err());
        assert_eq!(name_of(0xE04F), Some("end"));
    }

    #[test]
    fn reads_python_config_format() {
        let c: Config = serde_json::from_str(
            r#"{"mode_bits":[16,17,18],"modes":[{"name":"Mode 1","on_enter":"ctrl+alt+e","keys":{"4":"ctrl+alt+num0"}}]}"#,
        )
        .unwrap();
        assert!(c.validate().is_ok());
        assert_eq!(c.modes[0].keys["4"], "ctrl+alt+num0");
    }
}
