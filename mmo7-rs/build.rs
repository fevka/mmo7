//! Logo -> exe simgesi (.ico) ve programin icine gomulen kucuk PNG'ler.

use std::path::PathBuf;

fn main() {
    println!("cargo:rerun-if-changed=assets/logo.png");
    println!("cargo:rerun-if-changed=build.rs");
    let out = PathBuf::from(std::env::var("OUT_DIR").unwrap());
    let logo = image::open("assets/logo.png").expect("assets/logo.png okunamadi");

    // exe simgesi: Windows'un kullandigi boyutlar
    let mut dir = ico::IconDir::new(ico::ResourceType::Icon);
    for s in [16, 24, 32, 48, 64, 128, 256] {
        let img = logo.resize_exact(s, s, image::imageops::FilterType::Lanczos3).to_rgba8();
        let icon = ico::IconImage::from_rgba_data(s, s, img.into_raw());
        dir.add_entry(ico::IconDirEntry::encode(&icon).unwrap());
    }
    let ico_path = out.join("app.ico");
    dir.write(std::fs::File::create(&ico_path).unwrap()).unwrap();

    // pencere/tepsi simgesi ve "Hakkinda" icin kucuk PNG'ler (exe'yi sismirmesin)
    for s in [64u32, 256] {
        logo.resize_exact(s, s, image::imageops::FilterType::Lanczos3).save(out.join(format!("logo_{s}.png"))).unwrap();
    }

    let rc = out.join("app.rc");
    std::fs::write(&rc, format!("1 ICON \"{}\"\n", ico_path.display().to_string().replace('\\', "\\\\"))).unwrap();
    embed_resource::compile(&rc, embed_resource::NONE).manifest_optional().unwrap();
}
