//! Draws frames of transitions with scootbg's own code and prints their sums.
#![allow(dead_code)]
mod color;
mod transition;

use transition::field::{Field, Light, Src};

fn main() {
    for line in std::io::stdin().lines() {
        let mut line = line.unwrap();
        let timed = line.starts_with("time ");
        if timed {
            line = format!("1920 1080 {} - - - - 1", &line[5..]);
            (0..61).for_each(|n| line += &format!(" {}", f64::from(n) / 61.0));
        }
        let w: Vec<&str> = line.split(' ').collect();
        let opt = |i: usize| (w[i] != "-").then_some(w[i]);
        let dims: (u32, u32) = (w[0].parse().unwrap(), w[1].parse().unwrap());
        let kind = transition::Kind::from_name(w[2]);
        let spec = transition::assemble(kind, None, None, opt(3), opt(4), opt(5), opt(6), |x| x.to_owned()).unwrap();
        let mut seed: u64 = w[7].parse().unwrap();
        let mut image = |blocks: u64| {
            let mut out = Vec::new();
            let colors: Vec<[u8; 3]> = (0..blocks * blocks).map(|_| {
                seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
                [(seed >> 40) as u8, (seed >> 48) as u8, (seed >> 56) as u8]
            }).collect();
            for y in 0..u64::from(dims.1) {
                for x in 0..u64::from(dims.0) {
                    let c = colors[(y * blocks / u64::from(dims.1) * blocks + x * blocks / u64::from(dims.0)) as usize];
                    out.extend([c[0].wrapping_add((x * 3) as u8), c[1].wrapping_add(y as u8), c[2], 255]);
                }
            }
            out
        };
        let (old, new) = (image(3), image(5));
        let mut out = vec![0u8; old.len()];
        let row = dims.0 as usize * 4;
        let light = Light::of_xrgb(&new, dims, row);
        let mut field = Field::build(&spec, dims, light.as_ref());
        let mut since = None;
        let mut began = std::time::Instant::now();
        for (n, at) in w[8..].iter().enumerate() {
            if n == 1 {
                began = std::time::Instant::now();
            }
            let at: f64 = at.parse().unwrap();
            if let Some(field) = &mut field {
                let front = field.front(at);
                field.render(front, since, Src::Full(&old), Src::Full(&new), &mut out);
                since = Some(front);
            } else {
                let sweep = transition::Sweep::new(&spec, at, dims);
                for y in 0..dims.1 as usize {
                    let o = y * row..(y + 1) * row;
                    transition::blend_row(&sweep, y as u32, &old[o.clone()], &new[o.clone()], &mut out[o]);
                }
            }
            if timed {
                continue;
            }
            let sum = out.iter().fold(0xcbf29ce484222325u64, |h, b| (h ^ u64::from(*b)).wrapping_mul(0x100000001b3));
            let all: u64 = out.iter().map(|b| u64::from(*b)).sum();
            println!("{sum} {all}");
        }
        if timed {
            println!("{} us a frame", began.elapsed().as_micros() / 60);
        }
    }
}
