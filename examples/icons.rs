#[path = "../src/icon.rs"]
mod icon;
use std::fs;
fn main() {
    fs::create_dir_all("target/Mist.iconset").unwrap();
    let mut ico = vec![0, 0, 1, 0, 4, 0];
    let mut frames = Vec::new();
    for size in [16, 32, 128, 256, 512] {
        for scale in [1, 2] {
            let n = size * scale;
            let mut bytes = vec![];
            {
                let mut enc = png::Encoder::new(&mut bytes, n, n);
                enc.set_color(png::ColorType::Rgba);
                enc.set_depth(png::BitDepth::Eight);
                enc.write_header()
                    .unwrap()
                    .write_image_data(&icon::pixels(n))
                    .unwrap();
            }
            let suffix = if scale == 1 { "" } else { "@2x" };
            fs::write(
                format!("target/Mist.iconset/icon_{size}x{size}{suffix}.png"),
                &bytes,
            )
            .unwrap();
            if scale == 1 && size <= 256 {
                ico.extend([n as u8, n as u8, 0, 0, 1, 0, 32, 0]);
                ico.extend((bytes.len() as u32).to_le_bytes());
                ico.extend((70 + frames.len() as u32).to_le_bytes());
                frames.extend(bytes);
            }
        }
    }
    ico.extend(frames);
    fs::write("target/Mist.ico", ico).unwrap();
}
