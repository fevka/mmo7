//! Hazir oyun ve program profilleri. Ilk calismada profil klasorune yazilir (kullanici silerse geri gelmez).
//! "Hazir profiller" penceresinde isaretlenen oyunlara otomatik profil kurali eklenir. Her oyunun eylem
//! listesi (Harita = TAB gibi) tus atarken secilebilir ve atanan tusa isim olarak yazilir.

use crate::auto::{AutoProfiles, Rule};
use crate::config::Config;
use crate::i18n::Lang;
use crate::profiles::Profiles;

/// Her moddaki 9 tus sirasi: Tus 1-3, Hat yukari/asagi/sol/sag, basparmak saat yonu/tersi.
/// Tekerlek tiki, Geri, Ileri, Precision Aim ve ActionLock'lar bos kalir (farenin kendi isini yapar).
const BUTTONS: [u32; 9] = [6, 7, 8, 9, 10, 11, 12, 14, 15];

/// WoW: Cyborg-MMO7-Reborn eklentisinin bekledigi Ctrl+Alt kisayollari (orijinal Mad Catz WoW profili).
const WOW: &str = include_str!("../assets/presets/wow_eklenti.json");
const WOW_NAME: &str = "World of Warcraft";
const WOW_EXES: &[&str] = &["Wow.exe", "WowClassic.exe"];

/// Ilk calismada yazildigini isaretler; surum artarsa yeni eklenen hazir profiller de yazilir.
const SEED_MARK: &str = ".hazir_profiller_1";

type Actions = &'static [(&'static str, &'static str)];

struct Preset {
    name: &'static str,
    exes: &'static [&'static str],
    /// (eylemin Ingilizce adi, oyundaki varsayilan tusu); ad Lang::action ile cevrilir
    actions: Actions,
    modes: [[&'static str; 9]; 3],
}

const E: [&str; 9] = [""; 9];

#[rustfmt::skip]
const PRESETS: &[Preset] = &[
    // ---- MMO
    Preset { name: "Final Fantasy XIV", exes: &["ffxiv_dx11.exe"],
        actions: &[("Map", "m"), ("Character", "c"), ("Inventory", "i"), ("Quest log", "j"), ("Duty finder", "u"),
                   ("Select target", "tab"), ("Main menu", "esc")],
        modes: [["1", "2", "3", "4", "5", "6", "7", "8", "9"],
                ["0", "-", "=", "ctrl+1", "ctrl+2", "ctrl+3", "ctrl+4", "ctrl+5", "ctrl+6"],
                ["ctrl+7", "ctrl+8", "ctrl+9", "ctrl+0", "ctrl+-", "ctrl+=", "shift+1", "shift+2", "shift+3"]] },
    Preset { name: "Guild Wars 2", exes: &["Gw2-64.exe"],
        actions: &[("Heal skill", "6"), ("Elite skill", "0"), ("Profession 1", "f1"), ("Profession 2", "f2"), ("Profession 3", "f3"), ("Profession 4", "f4"),
                   ("Profession 5", "f5"), ("Dodge", "v"), ("Interact", "f"), ("Take target", "t"), ("Map", "m"), ("Hero", "h"),
                   ("Inventory", "i"), ("Guild", "g"), ("Friends", "y"), ("Group finder", "l")],
        modes: [["1", "2", "3", "4", "5", "6", "7", "8", "9"],
                ["0", "f1", "f2", "f3", "f4", "f5", "v", "f", "t"],
                ["m", "h", "i", "g", "y", "l", "", "", ""]] },
    Preset { name: "Elder Scrolls Online", exes: &["eso64.exe"],
        actions: &[("Ultimate", "r"), ("Quickslot", "q"), ("Synergy", "x"), ("Interact", "e"), ("Map", "m"),
                   ("Inventory", "i"), ("Skills", "k"), ("Journal", "j"), ("Character", "c")],
        modes: [["1", "2", "3", "4", "5", "r", "q", "x", "e"],
                ["m", "i", "k", "j", "c", "", "", "", ""],
                E] },
    Preset { name: "Throne and Liberty", exes: &["TL.exe"],
        actions: &[],
        modes: [["1", "2", "3", "4", "5", "6", "7", "8", "9"],
                ["0", "-", "=", "", "", "", "", "", ""],
                E] },
    Preset { name: "New World", exes: &["NewWorld.exe"],
        actions: &[("Skill 1", "q"), ("Skill 2", "r"), ("Skill 3", "f"), ("Weapon 1", "1"), ("Weapon 2", "2"),
                   ("Interact", "e"), ("Inventory", "tab"), ("Map", "m")],
        modes: [["q", "r", "f", "1", "2", "3", "4", "5", "6"],
                ["e", "tab", "m", "", "", "", "", "", ""],
                E] },
    Preset { name: "Black Desert", exes: &["BlackDesert64.exe"],
        actions: &[("Inventory", "i"), ("Map", "m")],
        modes: [["1", "2", "3", "4", "5", "6", "7", "8", "9"],
                ["0", "-", "=", "i", "m", "", "", "", ""],
                E] },
    Preset { name: "Albion Online", exes: &["Albion-Online.exe"],
        actions: &[("Weapon 1", "q"), ("Weapon 2", "w"), ("Weapon 3", "e"), ("Armor", "r"), ("Helmet", "d"), ("Shoes", "f"),
                   ("Food", "1"), ("Potion", "2"), ("Mount", "a")],
        modes: [["q", "w", "e", "r", "d", "f", "1", "2", "a"], E, E] },
    Preset { name: "RuneScape", exes: &["rs2client.exe"],
        actions: &[],
        modes: [["1", "2", "3", "4", "5", "6", "7", "8", "9"],
                ["0", "-", "=", "", "", "", "", "", ""],
                E] },
    Preset { name: "Old School RuneScape", exes: &["osclient.exe", "RuneLite.exe"],
        actions: &[],
        modes: [["f1", "f2", "f3", "f4", "f5", "f6", "f7", "f8", "esc"], E, E] },
    // ---- Aksiyon RPG
    Preset { name: "Diablo IV", exes: &["Diablo IV.exe"],
        actions: &[("Skill 1", "1"), ("Skill 2", "2"), ("Skill 3", "3"), ("Skill 4", "4"), ("Potion", "q"),
                   ("Dodge", "space"), ("Town portal", "t"), ("Map", "tab"), ("Character", "c")],
        modes: [["1", "2", "3", "4", "q", "space", "t", "tab", "c"], E, E] },
    Preset { name: "Path of Exile 2", exes: &["PathOfExile.exe", "PathOfExile_x64.exe", "PathOfExileSteam.exe", "PathOfExile_x64Steam.exe"],
        actions: &[("Skill Q", "q"), ("Skill W", "w"), ("Skill E", "e"), ("Skill R", "r"), ("Skill T", "t"),
                   ("Life flask", "1"), ("Mana flask", "2"), ("Dodge", "space"), ("Inventory", "i"), ("Map", "tab"),
                   ("Character", "c"), ("Passive tree", "p"), ("Swap weapons", "x")],
        modes: [["q", "w", "e", "r", "t", "1", "2", "space", "i"],
                ["tab", "c", "p", "x", "", "", "", "", ""],
                E] },
    Preset { name: "Lost Ark", exes: &["LOSTARK.exe"],
        actions: &[("Awakening", "v"), ("Identity 1", "z"), ("Identity 2", "x"), ("Dodge", "space"), ("Battle item 1", "1"),
                   ("Battle item 2", "2"), ("Battle item 3", "3"), ("Battle item 4", "4"), ("Inventory", "i")],
        modes: [["q", "w", "e", "r", "a", "s", "d", "f", "v"],
                ["z", "x", "space", "1", "2", "3", "4", "", ""],
                E] },
    // ---- Programlar
    Preset { name: "Tarayıcı", exes: &["chrome.exe", "msedge.exe", "firefox.exe", "brave.exe", "opera.exe"],
        actions: &[("New tab", "ctrl+t"), ("Close tab", "ctrl+w"), ("Reopen closed tab", "ctrl+shift+t"),
                   ("Previous tab", "ctrl+shift+tab"), ("Next tab", "ctrl+tab"), ("Back", "alt+left"), ("Forward", "alt+right"),
                   ("Zoom in", "ctrl+="), ("Zoom out", "ctrl+-"), ("Refresh", "f5"), ("Find", "ctrl+f"), ("Full screen", "f11")],
        modes: [["ctrl+t", "ctrl+w", "ctrl+shift+t", "ctrl+shift+tab", "ctrl+tab", "alt+left", "alt+right", "ctrl+=", "ctrl+-"], E, E] },
    Preset { name: "Photoshop", exes: &["Photoshop.exe"],
        actions: &[("Undo", "ctrl+z"), ("Redo", "ctrl+shift+z"), ("Hand tool", "space"), ("Brush", "b"), ("Eraser", "e"),
                   ("Move", "v"), ("Selection", "m"), ("Bigger brush", "]"), ("Smaller brush", "["), ("Save", "ctrl+s"),
                   ("Transform", "ctrl+t"), ("Deselect", "ctrl+d")],
        modes: [["ctrl+z", "ctrl+shift+z", "space", "b", "e", "v", "m", "]", "["], E, E] },
    Preset { name: "Visual Studio Code", exes: &["Code.exe"],
        actions: &[("Save", "ctrl+s"), ("Undo", "ctrl+z"), ("Command palette", "ctrl+shift+p"), ("Move line up", "alt+up"),
                   ("Move line down", "alt+down"), ("Previous tab", "ctrl+pageup"), ("Next tab", "ctrl+pagedown"),
                   ("Zoom in", "ctrl+="), ("Zoom out", "ctrl+-"), ("Open file", "ctrl+p"), ("Toggle comment", "ctrl+/"),
                   ("Terminal", "ctrl+`")],
        modes: [["ctrl+s", "ctrl+z", "ctrl+shift+p", "alt+up", "alt+down", "ctrl+pageup", "ctrl+pagedown", "ctrl+=", "ctrl+-"], E, E] },
    Preset { name: "Blender", exes: &["blender.exe"],
        actions: &[("Undo", "ctrl+z"), ("Redo", "ctrl+shift+z"), ("Edit mode", "tab"), ("Move", "g"), ("Scale", "s"),
                   ("Rotate", "r"), ("Frame selected", "num."), ("Zoom in", "numplus"), ("Zoom out", "num-"),
                   ("Front view", "num1"), ("Side view", "num3"), ("Top view", "num7")],
        modes: [["ctrl+z", "ctrl+shift+z", "tab", "g", "s", "r", "num.", "numplus", "num-"], E, E] },
    Preset { name: "Office", exes: &["WINWORD.EXE", "EXCEL.EXE", "POWERPNT.EXE"],
        actions: &[("Copy", "ctrl+c"), ("Paste", "ctrl+v"), ("Undo", "ctrl+z"), ("Save", "ctrl+s"), ("Find", "ctrl+f"),
                   ("Cut", "ctrl+x"), ("Redo", "ctrl+y"), ("Bold", "ctrl+b"), ("Print", "ctrl+p")],
        modes: [["ctrl+c", "ctrl+v", "ctrl+z", "ctrl+s", "ctrl+f", "ctrl+x", "ctrl+y", "", ""], E, E] },
];

fn config(p: &Preset, lang: Lang) -> Config {
    let mut cfg = Config::default();
    for (mode, keys) in cfg.modes.iter_mut().zip(&p.modes) {
        for (b, k) in BUTTONS.iter().zip(keys).filter(|(_, k)| !k.is_empty()) {
            mode.keys.insert(b.to_string(), k.to_string());
            if let Some((label, _)) = p.actions.iter().find(|a| a.1 == *k) {
                mode.labels.insert(b.to_string(), lang.action(label).to_string());
            }
        }
    }
    cfg
}

/// Hazir profillerin adlari ve programlari, listede gosterilecek sirayla.
pub fn names() -> Vec<(&'static str, &'static [&'static str])> {
    std::iter::once((WOW_NAME, WOW_EXES)).chain(PRESETS.iter().map(|p| (p.name, p.exes))).collect()
}

fn preset_config(name: &str) -> Option<Config> {
    if name.eq_ignore_ascii_case(WOW_NAME) {
        return Some(serde_json::from_str(WOW).expect("gomulu WoW profili"));
    }
    PRESETS.iter().find(|p| p.name.eq_ignore_ascii_case(name)).map(|p| config(p, crate::i18n::load()))
}

/// Profil adi hazir bir oyunsa onun eylem listesi (tus atama penceresinde secilir).
pub fn actions(profile: &str) -> Actions {
    PRESETS.iter().find(|p| p.name.eq_ignore_ascii_case(profile)).map_or(&[], |p| p.actions)
}

/// Ilk calismada hazir profilleri profil klasorune yazar (ayni adli profil varsa ona dokunmaz).
pub fn seed(profiles: &Profiles) {
    fix_old_wow(profiles);
    let mark = profiles.dir().join(SEED_MARK);
    if mark.exists() {
        return;
    }
    let have = profiles.list(); // ilk calisma: once "Varsayilan" olussun, etkin profil o kalsin
    for (name, _) in names() {
        if !have.iter().any(|h| h.eq_ignore_ascii_case(name)) {
            if let Err(e) = profiles.save(name, &preset_config(name).unwrap()) {
                crate::driver::log(&format!("hazir profil {name}: {e}"));
                return; // isaret konmasin, sonraki acilista yeniden denensin
            }
        }
    }
    let _ = std::fs::write(mark, "");
}

/// Ilk surumun yazdigi WoW profili: Mad Catz'in orijinal profili, eklentiyle uyusmuyordu (mod 3 "[" ile).
const OLD_WOW: &str = include_str!("../testdata/mmo7_keys.json");

/// shortcut: ilk surumun yazdigi WoW profilinde yalniz hala o surumun degerini tasiyan tuslar dogrusuyla
/// degistirilir; kullanicinin degistirdigi tuslara dokunulmaz. O surum kisa sure kullanildi, birkac surum
/// sonra bu duzeltme silinebilir.
fn fix_old_wow(profiles: &Profiles) {
    let Ok(mut cur) = profiles.load(WOW_NAME) else { return };
    let old: Config = serde_json::from_str(OLD_WOW).expect("gomulu eski WoW profili");
    let new = preset_config(WOW_NAME).unwrap();
    let mut changed = false;
    for ((c, o), n) in cur.modes.iter_mut().zip(&old.modes).zip(&new.modes) {
        if c.on_enter == o.on_enter && o.on_enter != n.on_enter {
            c.on_enter = n.on_enter.clone();
            changed = true;
        }
        let buttons: std::collections::BTreeSet<String> = o.keys.keys().chain(n.keys.keys()).cloned().collect();
        for b in buttons {
            if c.keys.get(&b) == o.keys.get(&b) && o.keys.get(&b) != n.keys.get(&b) {
                match n.keys.get(&b) {
                    Some(v) => c.keys.insert(b.clone(), v.clone()),
                    None => c.keys.remove(&b),
                };
                c.labels.remove(&b);
                changed = true;
            }
        }
    }
    if changed {
        match profiles.save(WOW_NAME, &cur) {
            Ok(()) => crate::driver::log("WoW profili eklentiyle eslesecek sekilde duzeltildi"),
            Err(e) => crate::driver::log(&format!("WoW profili duzeltilemedi: {e}")),
        }
    }
}

/// Oyunun programlarindan biri icin kural var mi.
pub fn is_enabled(auto: &AutoProfiles, name: &str) -> bool {
    let exes = names().into_iter().find(|n| n.0 == name).map_or(&[][..], |n| n.1);
    auto.rules.iter().any(|r| r.profile.eq_ignore_ascii_case(name) && exes.iter().any(|e| r.exe.eq_ignore_ascii_case(e)))
}

/// Acik: profil yoksa yazilir, programlari icin kural eklenir. Kapali: programlarinin kurallari silinir.
/// Kullanicinin ayni programa kurdugu kural degismez; o programlar doner (cagiran bildirir).
/// Kurallari kaydetmek cagirana kalir.
pub fn set_enabled(profiles: &Profiles, auto: &mut AutoProfiles, name: &str, on: bool) -> Result<Vec<&'static str>, String> {
    let Some((name, exes)) = names().into_iter().find(|n| n.0 == name) else { return Ok(vec![]) };
    if !on {
        // kullanicinin ayni programa baska profille kurdugu kural kalir
        auto.rules.retain(|r| !(r.profile.eq_ignore_ascii_case(name) && exes.iter().any(|e| r.exe.eq_ignore_ascii_case(e))));
        return Ok(vec![]);
    }
    if !profiles.list().iter().any(|h| h.eq_ignore_ascii_case(name)) {
        profiles.save(name, &preset_config(name).unwrap())?;
    }
    // diger programlarda donulecek profil: o an kullanilan profil
    if auto.default_profile.is_empty() {
        auto.default_profile = profiles.active();
    }
    let mut kept = vec![];
    for &exe in exes {
        match auto.rules.iter().find(|r| r.exe.eq_ignore_ascii_case(exe)) {
            Some(r) if !r.profile.eq_ignore_ascii_case(name) => kept.push(exe),
            Some(_) => {}
            None => auto.rules.push(Rule { exe: exe.to_string(), profile: name.to_string(), mode: None }),
        }
    }
    Ok(kept)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_preset_is_valid() {
        for (name, _) in names() {
            let cfg = preset_config(name).unwrap();
            cfg.validate().unwrap_or_else(|e| panic!("{name}: {e}"));
            assert!(cfg.modes.iter().any(|m| !m.keys.is_empty()), "{name}: bos");
        }
        for p in PRESETS {
            for (label, key) in p.actions {
                crate::config::combo_scans(key).unwrap_or_else(|e| panic!("{} / {label}: {e}", p.name));
            }
        }
        let mut names: Vec<_> = names().iter().map(|a| a.0.to_lowercase()).collect();
        let mut exes: Vec<_> = super::names().iter().flat_map(|a| a.1.iter().map(|e| e.to_lowercase())).collect();
        let (n, x) = (names.len(), exes.len());
        names.sort();
        names.dedup();
        exes.sort();
        exes.dedup();
        assert_eq!((names.len(), exes.len()), (n, x), "ayni ad ya da exe iki kez");
        // eylem listesindeki tusa atanan dugme o eylemin adini alir
        let poe = PRESETS.iter().find(|p| p.name == "Path of Exile 2").unwrap();
        assert_eq!(config(poe, Lang::En).modes[1].labels.get("6").map(String::as_str), Some("Map"));
        assert_eq!(config(poe, Lang::Tr).modes[1].labels.get("6").map(String::as_str), Some("Harita"));
        // her eylemin adi her dilde cevrilmis olmali
        for p in PRESETS {
            for (label, _) in p.actions {
                for l in Lang::ALL.into_iter().filter(|&l| l != Lang::En) {
                    let local = l.t().actions.iter().find(|a| a.0 == *label).map(|a| a.1);
                    assert!(local.is_some_and(|s| !s.is_empty()), "{l:?}: \"{label}\" cevrilmemis");
                }
            }
        }
        assert_eq!(actions("path of exile 2").len(), 13);
    }

    /// WoW profilinin gonderdigi her kisayol eklentinin (enUS) tus listesinde olmali, hicbiri iki kez
    /// kullanilmamali. Turkce Q klavyede "[" ve "-" Ğ ve * yazdigi icin WoW onlari hic gormez.
    #[test]
    fn wow_matches_addon_keys() {
        let lua = std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/../addon/Cyborg-MMO7-Reborn/data/LocalizationData.lua")).unwrap();
        // Modes ve DefaultKeyBindings tablolarinin ilk ("enUS") listeleri
        let addon: Vec<String> = lua
            .split("[\"enUS\"] = {")
            .skip(1)
            .take(2)
            .flat_map(|t| t.split('}').next().unwrap().split('"').skip(1).step_by(2).map(String::from).collect::<Vec<_>>())
            .collect();
        assert_eq!(addon.len(), 3 + 45, "eklenti tablolari okunamadi");
        let to_wow = |c: &str| {
            let key = c.strip_prefix("ctrl+alt+").unwrap_or_else(|| panic!("{c}: ctrl+alt+ ile baslamali")).to_uppercase();
            let key = match key.strip_prefix("NUM") {
                Some(d) if d.len() == 1 => format!("NUMPAD{d}"),
                _ => key,
            };
            format!("ALT-CTRL-{key}")
        };
        let cfg = preset_config(WOW_NAME).unwrap();
        let mut sent = vec![];
        for (i, m) in cfg.modes.iter().enumerate() {
            assert_eq!(to_wow(&m.on_enter), addon[i], "mod {} giris tusu", i + 1);
            for k in m.keys.values() {
                assert!(!k.ends_with('[') && !k.ends_with('-'), "{k}: Turkce klavyede WoW'a ulasmaz");
                assert!(addon[3..].contains(&to_wow(k)), "{k}: eklentide yok");
                sent.push(k.clone());
            }
        }
        let n = sent.len();
        sent.sort();
        sent.dedup();
        assert_eq!(sent.len(), n, "ayni kisayol iki tusta");
    }

    #[test]
    fn old_wow_preset_is_fixed() {
        let d = std::env::temp_dir().join(format!("mmo7_wowfix_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        let p = Profiles::at(&d);
        seed(&p);
        let new = preset_config(WOW_NAME).unwrap();
        // ilk surumun yazdigi profil, kullanici bir tusunu degistirmis
        let mut old: Config = serde_json::from_str(OLD_WOW).unwrap();
        old.modes[0].keys.insert("4".into(), "f9".into());
        p.save(WOW_NAME, &old).unwrap();
        seed(&p); // isaret var: yalniz duzeltme calisir
        let fixed = p.load(WOW_NAME).unwrap();
        assert_eq!(fixed.modes[0].keys["4"], "f9", "kullanicinin tusu korunur");
        let mut expect = new.clone();
        expect.modes[0].keys.insert("4".into(), "f9".into());
        assert_eq!(fixed, expect, "geri kalan her sey eklentiyle eslesir");
        // dogru profil degismez
        p.save(WOW_NAME, &new).unwrap();
        seed(&p);
        assert_eq!(p.load(WOW_NAME).unwrap(), new);
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn seed_once_then_toggle_rules() {
        let d = std::env::temp_dir().join(format!("mmo7_presets_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        let p = Profiles::at(&d);
        seed(&p);
        assert_eq!(p.list().len(), names().len() + 1);
        assert_eq!(p.active(), crate::profiles::DEFAULT_NAME, "etkin profil degismez");
        // kullanicinin sildigi hazir profil geri gelmez
        p.delete("Diablo IV").unwrap();
        seed(&p);
        assert!(!p.list().contains(&"Diablo IV".to_string()));

        let mut auto = AutoProfiles::default();
        auto.rules.push(Rule { exe: "wow.exe".into(), profile: "Benim".into(), mode: Some(1) });
        assert!(!is_enabled(&auto, WOW_NAME), "kullanicinin baska profile giden kurali hazir profil sayilmaz");
        set_enabled(&p, &mut auto, WOW_NAME, false).unwrap();
        assert_eq!(auto.rules.len(), 1, "isaret kaldirilinca kullanicinin kurali silinmez");
        set_enabled(&p, &mut auto, "Diablo IV", true).unwrap();
        assert!(p.list().contains(&"Diablo IV".to_string()), "silinen profil secilince geri yazilir");
        assert_eq!(auto.default_profile, crate::profiles::DEFAULT_NAME);
        set_enabled(&p, &mut auto, "Path of Exile 2", true).unwrap();
        assert_eq!(auto.rules.len(), 1 + 1 + 4);
        set_enabled(&p, &mut auto, "Path of Exile 2", false).unwrap();
        assert!(!is_enabled(&auto, "Path of Exile 2"));
        // kullanicinin wow.exe kurali korunur
        assert_eq!(auto.rules[0], Rule { exe: "wow.exe".into(), profile: "Benim".into(), mode: Some(1) });
        assert_eq!(set_enabled(&p, &mut auto, WOW_NAME, true).unwrap(), vec!["Wow.exe"], "cakisma bildirilir");
        assert_eq!(auto.rules[0], Rule { exe: "wow.exe".into(), profile: "Benim".into(), mode: Some(1) }, "kendi kurali degismez");
        assert!(is_enabled(&auto, WOW_NAME), "WowClassic.exe hazir profile gider");
        let _ = std::fs::remove_dir_all(&d);
    }
}
