//! Rasterize the checked-in vector mark reproducibly at build time.
use resvg::{tiny_skia, usvg};
use std::{env, fs, path::PathBuf};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    println!("cargo:rerun-if-changed=assets/mindslate.svg");
    let dir = PathBuf::from(env::var_os("OUT_DIR").unwrap());
    let tree = usvg::Tree::from_str(
        include_str!("assets/mindslate.svg"),
        &usvg::Options::default(),
    )?;
    let rasterize = |size| {
        let mut pix = tiny_skia::Pixmap::new(size, size).expect("Valid icon dimensions");
        let scale = size as f32 / tree.size().width();
        resvg::render(
            &tree,
            tiny_skia::Transform::from_scale(scale, scale),
            &mut pix.as_mut(),
        );
        pix
    };
    let target = env::var("CARGO_CFG_TARGET_OS")?;
    if target == "windows" {
        let path = dir.join("mindslate.ico");
        let bitmap = image::load_from_memory(&rasterize(256).encode_png()?)?;
        bitmap.save(&path)?;
        winresource::WindowsResource::new()
            .set_icon(path.to_str().ok_or("Invalid icon path")?)
            .set("ProductName", "MindSlate")
            .set("FileDescription", "MindSlate text editor")
            .compile()?;
    } else if target == "macos" {
        let icons = dir.join("MindSlate.iconset");
        fs::create_dir_all(&icons)?;
        for size in [16, 32, 128, 256, 512] {
            for (factor, suffix) in [(1, ""), (2, "@2x")] {
                let path = icons.join(format!("icon_{size}x{size}{suffix}.png"));
                rasterize(size * factor).save_png(path)?;
            }
        }
    }
    Ok(())
}
