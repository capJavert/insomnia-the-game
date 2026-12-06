// Stages the web build's assets plus native-only assets (fonts) into
// target/game-assets, which cargo-vita packs into the VPK root (app0:/) and
// desktop builds read directly.
use std::{fs, path::Path};

const SOURCES: &[&str] = &["../../static/assets", "../assets"];

fn copy_dir(src: &Path, dst: &Path) {
    fs::create_dir_all(dst).unwrap();
    for entry in fs::read_dir(src).unwrap() {
        let entry = entry.unwrap();
        if entry.file_name().to_string_lossy().starts_with('.') {
            continue;
        }
        let path = entry.path();
        let target = dst.join(entry.file_name());
        if path.is_dir() {
            copy_dir(&path, &target);
        } else {
            fs::copy(&path, &target).unwrap_or_else(|e| panic!("copy {}: {e}", path.display()));
        }
    }
}

fn main() {
    let manifest = Path::new(env!("CARGO_MANIFEST_DIR"));
    let out = manifest.join("../target/game-assets");

    for src in SOURCES {
        let src = manifest.join(src);
        println!("cargo:rerun-if-changed={}", src.display());
        copy_dir(&src, &out);
    }
}
