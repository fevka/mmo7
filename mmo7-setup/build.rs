//! Kurulum exe'si: uygulamanin simgesi + yonetici izni isteyen manifest. mmo7.exe icine gomulur,
//! bu yuzden once mmo7-rs release derlenmeli.

use std::path::PathBuf;

fn main() {
    let app = "../mmo7-rs/target/release/mmo7.exe";
    println!("cargo:rerun-if-changed={app}");
    println!("cargo:rerun-if-changed=../mmo7-rs/assets/logo.png");
    println!("cargo:rerun-if-changed=build.rs");
    assert!(std::path::Path::new(app).exists(), "once mmo7-rs icinde `cargo build --release` calistir");

    let out = PathBuf::from(std::env::var("OUT_DIR").unwrap());
    let logo = image::open("../mmo7-rs/assets/logo.png").expect("logo okunamadi");
    let mut dir = ico::IconDir::new(ico::ResourceType::Icon);
    for s in [16, 32, 48, 256] {
        let img = logo.resize_exact(s, s, image::imageops::FilterType::Lanczos3).to_rgba8();
        dir.add_entry(ico::IconDirEntry::encode(&ico::IconImage::from_rgba_data(s, s, img.into_raw())).unwrap());
    }
    // pencerede gosterilen logo (1 MB kaynak yerine 128 px)
    logo.resize_exact(128, 128, image::imageops::FilterType::Lanczos3).save(out.join("logo_128.png")).unwrap();
    let ico_path = out.join("setup.ico");
    dir.write(std::fs::File::create(&ico_path).unwrap()).unwrap();

    let rc = out.join("setup.rc");
    std::fs::write(&rc, format!("1 ICON \"{}\"\n", ico_path.display().to_string().replace('\\', "\\\\"))).unwrap();
    embed_resource::compile(&rc, embed_resource::NONE).manifest_optional().unwrap();
    // yonetici izni: yalniz kurulum exe'sine (test exe'si yonetici istemeden calissin)
    if std::env::var("CARGO_CFG_TARGET_ENV").as_deref() == Ok("msvc") && std::env::var("MMO7_SETUP_TEST").is_err() {
        println!("cargo:rustc-link-arg-bins=/MANIFEST:EMBED");
        println!("cargo:rustc-link-arg-bins=/MANIFESTUAC:level='requireAdministrator' uiAccess='false'");
        // DLL'ler yalniz System32'den: indirilenler klasorune birakilan sahte DLL yonetici olarak yuklenmesin
        println!("cargo:rustc-link-arg-bins=/DEPENDENTLOADFLAG:0x800");
    }
    println!("cargo:rerun-if-env-changed=MMO7_SETUP_TEST");
}
