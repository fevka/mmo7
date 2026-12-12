//! Profiller: %APPDATA%\MMO7\profiles\<ad>.json. Klasore birakilan eski Mad Catz profilleri (<ad>.pr0) de
//! profil sayilir; kaydedilince yanina <ad>.json yazilir ve o kullanilir. Etkin profilin adi calisma kopyasinin icinde ("profile"); active_profile.txt eski surumler icin yedek.
//! Surucu yalniz calisma kopyasini (mmo7_keys.json) okur; profil degisince o dosya yazilir ve surucu
//! degisikligi kendisi gorur. Tepsi ve ayar penceresi ayri surecler: ikisi de bu dosyalar uzerinden konusur.

use crate::config::Config;
use std::path::{Path, PathBuf};

/// Ilk profilin adi (testlerde ve Profiles::at ile). Gercek kurulumda kullanicinin dilinde olusturulur.
pub const DEFAULT_NAME: &str = "Varsayılan";

pub struct Profiles {
    dir: PathBuf,
    working: PathBuf,
    active_file: PathBuf,
    /// Hic profil yokken olusturulan ilk profilin adi
    first: String,
}

impl Profiles {
    pub fn standard() -> Profiles {
        Profiles { first: crate::i18n::load().default_profile().into(), ..Profiles::at(&crate::config::data_dir()) }
    }

    pub fn at(data: &Path) -> Profiles {
        Profiles { dir: data.join("profiles"), working: data.join("mmo7_keys.json"), active_file: data.join("active_profile.txt"), first: DEFAULT_NAME.into() }
    }

    fn path(&self, name: &str) -> PathBuf {
        self.dir.join(format!("{name}.json"))
    }

    fn pr0_path(&self, name: &str) -> PathBuf {
        self.dir.join(format!("{name}.pr0"))
    }

    fn exists(&self, name: &str) -> bool {
        self.path(name).exists() || self.pr0_path(name).exists()
    }

    /// Profil klasoru (kullanici dosya birakabilsin diye yoksa olusturulur).
    pub fn dir(&self) -> PathBuf {
        let _ = std::fs::create_dir_all(&self.dir);
        self.dir.clone()
    }

    /// Profil adlari (alfabetik). Hic profil yoksa mevcut ayardan "Varsayilan" olusturulur.
    pub fn list(&self) -> Vec<String> {
        let mut names: Vec<String> = std::fs::read_dir(&self.dir)
            .map(|rd| {
                rd.filter_map(|e| e.ok().map(|e| e.path()))
                    .filter(|p| p.extension().is_some_and(|x| x.eq_ignore_ascii_case("json") || x.eq_ignore_ascii_case("pr0")))
                    .filter_map(|p| p.file_stem().map(|s| s.to_string_lossy().into_owned()))
                    .collect()
            })
            .unwrap_or_default();
        names.sort_by_key(|n| n.to_lowercase());
        names.dedup_by(|a, b| a.eq_ignore_ascii_case(b)); // ayni adli .pr0 ve .json tek profil
        if names.is_empty() {
            let mut cfg = Config::load(&self.working).unwrap_or_default();
            cfg.profile.clear();
            if cfg.save(&self.path(&self.first)).is_ok() {
                let _ = std::fs::write(&self.active_file, &self.first);
                names.push(self.first.clone());
            }
        }
        names.sort_by_key(|n| n.to_lowercase());
        names
    }

    /// Etkin profil; kayitli ad artik yoksa listedeki ilk profil.
    pub fn active(&self) -> String {
        let names = self.list();
        let saved = Config::load(&self.working)
            .map(|c| c.profile)
            .ok()
            .filter(|p| !p.is_empty())
            .unwrap_or_else(|| std::fs::read_to_string(&self.active_file).unwrap_or_default());
        let saved = saved.trim();
        names.iter().find(|n| n.eq_ignore_ascii_case(saved)).or(names.first()).cloned().unwrap_or_else(|| self.first.clone())
    }

    pub fn load(&self, name: &str) -> Result<Config, String> {
        let json = self.path(name);
        if json.exists() || !self.pr0_path(name).exists() { Config::load(&json) } else { crate::pr0::load(&self.pr0_path(name)) }
    }

    /// Profili etkin yapar: surucunun okudugu calisma kopyasi bu profille degisir.
    pub fn activate(&self, name: &str) -> Result<Config, String> {
        let cfg = self.load(name)?;
        self.write_working(name, &cfg)?;
        Ok(cfg)
    }

    /// Calisma kopyasi adiyla birlikte tek dosyada, yerine koyarak (tek adim) yazilir.
    fn write_working(&self, name: &str, cfg: &Config) -> Result<(), String> {
        let mut w = cfg.clone();
        w.profile = name.to_string();
        w.save(&self.working)?;
        let _ = std::fs::write(&self.active_file, name); // eski surumler bunu okur; asil kayit yukarida
        Ok(())
    }

    /// Profili kaydeder; etkin profilse surucu de hemen kullanir.
    pub fn save(&self, name: &str, cfg: &Config) -> Result<(), String> {
        cfg.save(&self.path(name))?;
        if self.active().eq_ignore_ascii_case(name) {
            self.write_working(name, cfg)?;
        }
        Ok(())
    }

    /// Yeni profil. Ad dosya adina uygun hale getirilir, varsa sonuna (2), (3)... eklenir. Donus: kullanilan ad.
    pub fn create(&self, wanted: &str, cfg: &Config) -> Result<String, String> {
        let base = clean(wanted);
        let name = (1..).map(|i| if i == 1 { base.clone() } else { format!("{base} ({i})") }).find(|n| !self.exists(n)).unwrap();
        cfg.save(&self.path(&name))?;
        Ok(name)
    }

    /// .pr0 (eski Mad Catz) ya da .json dosyasini dosya adiyla yeni profil olarak ekler. Donus: profil adi.
    pub fn import(&self, file: &Path) -> Result<String, String> {
        let pr0 = file.extension().is_some_and(|x| x.eq_ignore_ascii_case("pr0"));
        let cfg = if pr0 { crate::pr0::load(file)? } else { Config::load(file)? };
        let stem = file.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
        self.create(&stem, &cfg)
    }

    /// Profili siler; etkin olan silindiyse kalanlarin ilki etkin olur. Son profil silinemez.
    pub fn delete(&self, name: &str) -> Result<String, String> {
        if self.list().len() <= 1 {
            return Err("son profil silinemez".into());
        }
        let was_active = self.active().eq_ignore_ascii_case(name);
        for f in [self.path(name), self.pr0_path(name)] {
            if f.exists() {
                std::fs::remove_file(f).map_err(|e| e.to_string())?;
            }
        }
        let next = if was_active { self.list().remove(0) } else { self.active() };
        if was_active {
            self.activate(&next)?;
        }
        Ok(next)
    }
}

/// Dosya adinda kullanilamayan karakterleri atar.
fn clean(s: &str) -> String {
    let s: String = s.chars().filter(|c| !c.is_control() && !r#"\/:*?"<>|"#.contains(*c)).take(60).collect();
    let s = s.trim().trim_end_matches('.').trim();
    if s.is_empty() { "Profil".into() } else { s.into() }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp(tag: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("mmo7_profiles_{tag}_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    #[test]
    fn first_run_makes_default_from_working_copy() {
        let d = temp("first");
        let mut cfg = Config::default();
        cfg.modes[0].on_enter = "ctrl+alt+e".into();
        cfg.save(&d.join("mmo7_keys.json")).unwrap();
        let p = Profiles::at(&d);
        assert_eq!(p.list(), vec![DEFAULT_NAME.to_string()]);
        assert_eq!(p.active(), DEFAULT_NAME);
        assert_eq!(p.load(DEFAULT_NAME).unwrap(), cfg);
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn create_activate_save_delete() {
        let d = temp("flow");
        let p = Profiles::at(&d);
        p.list();
        let mut wow = Config::default();
        wow.modes[1].keys.insert("6".into(), "ctrl+alt+num1".into());
        let name = p.create("WoW: Savaşçı?", &wow).unwrap();
        assert_eq!(name, "WoW Savaşçı");
        assert_eq!(p.create("WoW Savaşçı", &wow).unwrap(), "WoW Savaşçı (2)");
        assert_eq!(p.list().len(), 3);

        // etkinlestirince calisma kopyasi o profil olur; profilin adi da ayni dosyada
        let working = |n: &str, c: &Config| Config { profile: n.to_string(), ..c.clone() };
        p.activate(&name).unwrap();
        assert_eq!(p.active(), name);
        assert_eq!(Config::load(&d.join("mmo7_keys.json")).unwrap(), working(&name, &wow));
        std::fs::remove_file(d.join("active_profile.txt")).unwrap(); // ad yalniz calisma kopyasindan da okunur
        assert_eq!(p.active(), name);
        assert_eq!(p.load(&name).unwrap(), wow, "profil dosyasina ad yazilmaz");

        // etkin olmayan profili kaydetmek calisma kopyasini degistirmez
        let other = Config::default();
        p.save(DEFAULT_NAME, &other).unwrap();
        assert_eq!(Config::load(&d.join("mmo7_keys.json")).unwrap(), working(&name, &wow));

        // etkin profil silinince kalanlarin ilki etkin olur ve calisma kopyasi ona doner
        assert_eq!(p.delete(&name).unwrap(), DEFAULT_NAME);
        assert_eq!(p.active(), DEFAULT_NAME);
        assert_eq!(Config::load(&d.join("mmo7_keys.json")).unwrap(), working(DEFAULT_NAME, &other));
        p.delete("WoW Savaşçı (2)").unwrap();
        assert!(p.delete(DEFAULT_NAME).is_err()); // son profil
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn dropped_files_are_profiles() {
        let d = temp("drop");
        let p = Profiles::at(&d);
        p.list();
        // kullanicinin klasore biraktigi .json ve ayni adli .pr0: tek profil, .json kullanilir
        let mut cfg = Config::default();
        cfg.modes[2].on_enter = "f5".into();
        cfg.save(&p.dir().join("Oyun.json")).unwrap();
        std::fs::write(p.dir().join("oyun.pr0"), b"bozuk").unwrap();
        assert_eq!(p.list(), vec!["Oyun".to_string(), DEFAULT_NAME.to_string()]);
        assert_eq!(p.load("Oyun").unwrap(), cfg);
        assert_eq!(p.create("Oyun", &cfg).unwrap(), "Oyun (2)");
        // yalniz .pr0 varsa o okunur (bozuk dosya: hata, cokme yok)
        std::fs::write(p.dir().join("Eski.pr0"), b"bozuk").unwrap();
        assert!(p.list().contains(&"Eski".to_string()));
        assert!(p.load("Eski").is_err());
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn names_are_cleaned() {
        assert_eq!(clean("  a/b\\c.  "), "abc");
        assert_eq!(clean("???"), "Profil");
    }
}
