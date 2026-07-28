use std::env;
use std::fs;
use std::path::{Path, PathBuf};

use resvg::{tiny_skia, usvg};

const ICON_IDS: [&str; 11] = [
    "antigravity",
    "claude",
    "codex",
    "copilot",
    "cursor",
    "devin",
    "grok",
    "opencode",
    "openrouter",
    "openusage",
    "zai",
];
const OUTPUT_SIZE: u32 = 128;

fn main() {
    let manifest_dir =
        PathBuf::from(env::var_os("CARGO_MANIFEST_DIR").expect("CARGO_MANIFEST_DIR is not set"));
    let output_dir = PathBuf::from(env::var_os("OUT_DIR").expect("OUT_DIR is not set"));
    let source_dir = manifest_dir.join("../../Sources/OpenUsage/Resources/ProviderIcons");

    for provider_id in ICON_IDS {
        let source = source_dir.join(format!("{provider_id}.svg"));
        let destination = output_dir.join(format!("{provider_id}.png"));
        println!("cargo:rerun-if-changed={}", source.display());
        rasterize(&source, &destination);
    }
}

fn rasterize(source: &Path, destination: &Path) {
    let svg = fs::read(source).unwrap_or_else(|error| {
        panic!("could not read provider icon {}: {error}", source.display())
    });
    let options = usvg::Options {
        resources_dir: source.parent().map(Path::to_path_buf),
        ..usvg::Options::default()
    };
    let tree = usvg::Tree::from_data(&svg, &options).unwrap_or_else(|error| {
        panic!(
            "could not parse provider icon {}: {error}",
            source.display()
        )
    });
    let size = tree.size();
    let scale = OUTPUT_SIZE as f32 / size.width().max(size.height());
    let offset_x = (OUTPUT_SIZE as f32 - size.width() * scale) / 2.0;
    let offset_y = (OUTPUT_SIZE as f32 - size.height() * scale) / 2.0;
    let transform = tiny_skia::Transform::from_row(scale, 0.0, 0.0, scale, offset_x, offset_y);
    let mut pixmap = tiny_skia::Pixmap::new(OUTPUT_SIZE, OUTPUT_SIZE)
        .expect("provider icon output dimensions must be valid");
    resvg::render(&tree, transform, &mut pixmap.as_mut());
    pixmap.save_png(destination).unwrap_or_else(|error| {
        panic!(
            "could not write rasterized provider icon {}: {error}",
            destination.display()
        )
    });
}
