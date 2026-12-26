// The Rust compositor's own shape code, alone: see bench/compositor/cursor-shapes.sh.
#[allow(dead_code)]
#[path = "cursor"]
mod cursor {
    pub mod raster;
    pub mod shapes;
}
use cursor::shapes::{generate, Shape};

fn premultiplied(c: u32) -> [u8; 4] {
    let a = (c >> 24) as f32 / 255.0;
    let channel = |v: u32| ((v & 255) as f32 / 255.0 * a * 255.0).round() as u8;
    [channel(c), channel(c >> 8), channel(c >> 16), (c >> 24) as u8]
}

fn main() {
    let mut out = Vec::new();
    let started = std::time::Instant::now();
    for size in [4, 7, 8, 11, 12, 16, 20, 24, 31, 32, 48, 64, 65, 96, 256] {
        for (color, rim) in [(0xfffcfcfcu32, 0xff222222u32), (0xff111111, 0xfff9f9f9), (0x80ff4000, 0x80f9f9f9)] {
            for shape in Shape::ALL {
                let hot = shape.hotspot(size);
                out.extend([hot.x as u8, hot.y as u8]);
                out.extend(generate(shape, size, premultiplied(color), premultiplied(rim)));
            }
        }
    }
    println!("{} ms", started.elapsed().as_millis());
    std::fs::write(std::env::args().nth(1).unwrap(), out).unwrap();
}
