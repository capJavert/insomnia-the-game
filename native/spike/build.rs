// Copies only the files the spike needs into target/spike-assets, which
// cargo-vita packs into the VPK root (app0:/) and desktop builds read directly.
use std::{fs, path::Path};

const FILES: &[(&str, &str)] = &[
    ("../../static/assets/backgrounds/background-mid-lvl1.png", "backgrounds/background-mid-lvl1.png"),
    ("../../static/assets/backgrounds/background-mid-lvl2.png", "backgrounds/background-mid-lvl2.png"),
    ("../../static/assets/backgrounds/background-mid-lvl3.png", "backgrounds/background-mid-lvl3.png"),
    ("../../static/assets/backgrounds/background-mid-lvl4.png", "backgrounds/background-mid-lvl4.png"),
    ("../../static/assets/backgrounds/background-mid-lvl5.png", "backgrounds/background-mid-lvl5.png"),
    ("../../static/assets/moon.png", "moon.png"),
    ("../../static/assets/sun.png", "sun.png"),
    ("../../static/assets/sounds/background-rain.mp3", "sounds/background-rain.mp3"),
    ("../../static/assets/sounds/orb-collect.mp3", "sounds/orb-collect.mp3"),
    ("../assets/fonts/IMFePIrm28P.ttf", "fonts/IMFePIrm28P.ttf"),
    ("../assets/fonts/OFL.txt", "fonts/OFL.txt"),
];

fn main() {
    let manifest = Path::new(env!("CARGO_MANIFEST_DIR"));
    let vita = std::env::var("TARGET").unwrap().contains("vita");
    let out = manifest.join(if vita { "../target/spike-assets-vita" } else { "../target/spike-assets" });
    fs::create_dir_all(out.parent().unwrap()).unwrap();
    let lock = fs::File::create(out.with_extension("lock")).unwrap();
    lock.lock().unwrap();
    if out.exists() {
        fs::remove_dir_all(&out).unwrap();
    }

    for (src, dst) in FILES {
        let src = manifest.join(src);
        let dst = out.join(dst);
        println!("cargo:rerun-if-changed={}", src.display());
        fs::create_dir_all(dst.parent().unwrap()).unwrap();
        fs::copy(&src, &dst).unwrap_or_else(|e| panic!("copy {}: {e}", src.display()));
    }
}
