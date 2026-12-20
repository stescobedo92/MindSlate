//! Rasterize the checked-in vector mark reproducibly at build time.
use resvg::{tiny_skia, usvg};
use std::{env, path::PathBuf};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    println!("cargo:rerun-if-changed=assets/mindslate.svg");
    let dir = PathBuf::from(env::var_os("OUT_DIR").unwrap());
    let tree = usvg::Tree::from_str(
        include_str!("assets/mindslate.svg"),
        &usvg::Options::default(),
    )?;
    let mut pix = tiny_skia::Pixmap::new(256, 256).unwrap();
    resvg::render(&tree, tiny_skia::Transform::identity(), &mut pix.as_mut());
    let path = dir.join("mindslate.ico");
    let bitmap = image::load_from_memory(&pix.encode_png()?)?;
    bitmap.save(&path)?;
    if env::var("CARGO_CFG_TARGET_OS")? == "windows" {
        winresource::WindowsResource::new()
            .set_icon(path.to_str().ok_or("Invalid icon path")?)
            .set("ProductName", "MindSlate")
            .set("FileDescription", "MindSlate text editor")
            .compile()?;
    }
    Ok(())
}
