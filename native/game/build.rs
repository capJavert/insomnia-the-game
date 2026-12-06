// Stages the web build's assets plus native-only assets (fonts) into
// target/game-assets, which cargo-vita packs into the VPK root (app0:/) and
// desktop builds read directly. Also generates the Vita bubble icon and
// LiveArea images (sce_sys/) from the menu logo; template.xml is in ../assets.
use std::fs::{self, File};
use std::io::{BufReader, BufWriter};
use std::path::Path;

const SOURCES: &[&str] = &["../../static/assets", "../assets"];
const LOGO: &str = "../../static/assets/menu/logo.png";

// The Vita wants 8-bit indexed PNGs: the 128x128 bubble icon, and for the
// LiveArea an 840x500 background and a 280x158 startup gate image.
// (width, height, margin around the logo); a None margin means no logo.
const ICON: (u32, u32, Option<u32>) = (128, 128, Some(8));
const LIVEAREA_BG: (u32, u32, Option<u32>) = (840, 500, None);
const LIVEAREA_GATE: (u32, u32, Option<u32>) = (280, 158, Some(12));
const PALETTE_SIZE: usize = 256;

type Rgb = [u8; 3];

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

/// Decodes a PNG into RGBA8 rows.
fn read_rgba(path: &Path) -> (u32, u32, Vec<u8>) {
    let mut decoder = png::Decoder::new(BufReader::new(File::open(path).unwrap()));
    decoder.set_transformations(png::Transformations::normalize_to_color8() | png::Transformations::ALPHA);
    let mut reader = decoder.read_info().unwrap();
    let mut buffer = vec![0; reader.output_buffer_size().unwrap()];
    let info = reader.next_frame(&mut buffer).unwrap();
    assert_eq!(info.color_type, png::ColorType::Rgba, "{}: expected RGBA after normalizing", path.display());
    buffer.truncate(info.buffer_size());
    (info.width, info.height, buffer)
}

/// Area-average downscale with premultiplied alpha, i.e. composited onto black.
fn scale_onto_black(width: u32, height: u32, rgba: &[u8], out_width: u32, out_height: u32) -> Vec<Rgb> {
    let (sx, sy) = (width as f64 / out_width as f64, height as f64 / out_height as f64);
    let mut out = Vec::with_capacity((out_width * out_height) as usize);
    for oy in 0..out_height {
        let (y0, y1) = (oy as f64 * sy, (oy + 1) as f64 * sy);
        for ox in 0..out_width {
            let (x0, x1) = (ox as f64 * sx, (ox + 1) as f64 * sx);
            let (mut acc, mut area) = ([0.0f64; 3], 0.0);
            for py in y0 as u32..(y1.ceil() as u32).min(height) {
                let wy = (py as f64 + 1.0).min(y1) - (py as f64).max(y0);
                for px in x0 as u32..(x1.ceil() as u32).min(width) {
                    let wx = (px as f64 + 1.0).min(x1) - (px as f64).max(x0);
                    let i = ((py * width + px) * 4) as usize;
                    let weight = wx * wy * rgba[i + 3] as f64 / 255.0;
                    for (ch, value) in acc.iter_mut().enumerate() {
                        *value += rgba[i + ch] as f64 * weight;
                    }
                    area += wx * wy;
                }
            }
            out.push(acc.map(|v| (v / area).round() as u8));
        }
    }
    out
}

/// Median cut: splits the color set along its widest channel until there are
/// `count` boxes, each becoming the average of its colors.
fn median_cut(colors: &[Rgb], count: usize) -> Vec<Rgb> {
    let spread = |b: &[Rgb], ch: usize| b.iter().map(|c| c[ch]).max().unwrap() - b.iter().map(|c| c[ch]).min().unwrap();
    let mut boxes = vec![colors.to_vec()];
    while boxes.len() < count {
        let Some(widest) = (0..boxes.len())
            .filter(|&i| boxes[i].len() > 1)
            .max_by_key(|&i| (0..3).map(|ch| spread(&boxes[i], ch)).max().unwrap())
        else {
            break;
        };
        let mut split = boxes.swap_remove(widest);
        let channel = (0..3).max_by_key(|&ch| spread(&split, ch)).unwrap();
        split.sort_by_key(|c| c[channel]);
        let upper = split.split_off(split.len() / 2);
        boxes.push(split);
        boxes.push(upper);
    }
    boxes
        .iter()
        .map(|b| [0, 1, 2].map(|ch| (b.iter().map(|c| c[ch] as u32).sum::<u32>() as f64 / b.len() as f64).round() as u8))
        .collect()
}

/// Writes a black image of the given size, with the logo scaled to fit
/// inside `margin` and centered if a margin is given.
fn write_logo_image(logo: &Path, target: &Path, (size_w, size_h, margin): (u32, u32, Option<u32>)) {
    let mut canvas = vec![[0u8; 3]; (size_w * size_h) as usize];
    if let Some(margin) = margin {
        let (width, height, rgba) = read_rgba(logo);
        let (fit_w, fit_h) = (size_w - 2 * margin, size_h - 2 * margin);
        let scale = (fit_w as f64 / width as f64).min(fit_h as f64 / height as f64);
        let (out_width, out_height) = ((width as f64 * scale).round() as u32, (height as f64 * scale).round() as u32);
        let scaled = scale_onto_black(width, height, &rgba, out_width, out_height);
        let (left, top) = ((size_w - out_width) / 2, (size_h - out_height) / 2);
        for y in 0..out_height {
            for x in 0..out_width {
                canvas[((top + y) * size_w + left + x) as usize] = scaled[(y * out_width + x) as usize];
            }
        }
    }

    let mut unique = canvas.clone();
    unique.sort();
    unique.dedup();
    let palette = if unique.len() <= PALETTE_SIZE { unique } else { median_cut(&unique, PALETTE_SIZE) };
    let distance = |a: &Rgb, b: &Rgb| (0..3).map(|ch| (a[ch] as i32 - b[ch] as i32).pow(2)).sum::<i32>();
    let indices: Vec<u8> = canvas
        .iter()
        .map(|color| (0..palette.len()).min_by_key(|&i| distance(color, &palette[i])).unwrap() as u8)
        .collect();

    fs::create_dir_all(target.parent().unwrap()).unwrap();
    let mut encoder = png::Encoder::new(BufWriter::new(File::create(target).unwrap()), size_w, size_h);
    encoder.set_color(png::ColorType::Indexed);
    encoder.set_depth(png::BitDepth::Eight);
    encoder.set_palette(palette.concat());
    encoder.write_header().unwrap().write_image_data(&indices).unwrap();
}

fn main() {
    let manifest = Path::new(env!("CARGO_MANIFEST_DIR"));
    let vita = std::env::var("TARGET").unwrap().contains("vita");
    let out = manifest.join(if vita { "../target/game-assets-vita" } else { "../target/game-assets" });
    fs::create_dir_all(out.parent().unwrap()).unwrap();
    let lock = File::create(out.with_extension("lock")).unwrap();
    lock.lock().unwrap();
    if out.exists() {
        fs::remove_dir_all(&out).unwrap();
    }

    for src in SOURCES {
        let src = manifest.join(src);
        println!("cargo:rerun-if-changed={}", src.display());
        copy_dir(&src, &out);
    }

    let logo = manifest.join(LOGO);
    write_logo_image(&logo, &out.join("sce_sys/icon0.png"), ICON);
    write_logo_image(&logo, &out.join("sce_sys/livearea/contents/bg.png"), LIVEAREA_BG);
    write_logo_image(&logo, &out.join("sce_sys/livearea/contents/startup.png"), LIVEAREA_GATE);
}
