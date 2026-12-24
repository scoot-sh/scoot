//! Answers one question a line, as ../look-probe does.
use scoot_look::mix::{Mixable, is_ink, mix, mix_on};
use scoot_look::{app_color, catalog, schema::Origin, shadow, state, sun};
use std::ffi::OsStr;
use std::fmt::Write as _;
use std::path::{Path, PathBuf};

fn plain(s: &str) -> String {
    let (b, mut out, mut i) = (s.as_bytes(), vec![], 0);
    while i < b.len() {
        if b[i] == b'%' { out.push(u8::from_str_radix(&s[i + 1..i + 3], 16).unwrap()); i += 3 } else { out.push(b[i]); i += 1 }
    }
    String::from_utf8(out).unwrap()
}
fn rgb(s: &str) -> [u8; 3] { [0, 2, 4].map(|i| u8::from_str_radix(&s[i..i + 2], 16).unwrap()) }
fn hex(c: [u8; 3]) -> String { format!("{:02x}{:02x}{:02x}", c[0], c[1], c[2]) }

fn answer(a: &[String]) -> String {
    let f = |i: usize| a[i].parse::<f64>().unwrap();
    match a[0].as_str() {
        "sun" => {
            let Some(p) = sun::Location::new(f(1), f(2)) else { return "nowhere".into() };
            let at: i64 = a[3].parse().unwrap();
            let next = sun::next_change(p, at, a[4].parse().unwrap());
            format!("{} {} {:.6} {} {}", p.latitude_text(), p.longitude_text(), sun::altitude_deg(p, at), sun::is_day(p, at), next.map_or("-".into(), |c| format!("{} {}", c.at, c.day)))
        }
        "degrees" => match sun::parse_degrees(&a[1]) { Some(v) => format!("{v:.9}"), None => "-".into() },
        "place" => match sun::Location::parse(&a[1], &a[2]) { Some(p) => format!("{},{}", p.latitude_text(), p.longitude_text()), None => "-".into() },
        "app" => match app_color::app_accent(&a[1], rgb(&a[2]), rgb(&a[3])) { Some(c) => format!("{} {}", app_color::app_hue(&a[1]), hex(c.fill)), None => "-".into() },
        "turn" => hex(app_color::rotate_toward_hue(rgb(&a[1]), f(2), f(3))),
        "mute" => hex(app_color::scale_chroma(rgb(&a[1]), f(2))),
        "shadow" => match shadow::preset(&a[1]) { Some(p) => format!("{} {} {} {}", p.offset_x, p.offset_y, p.blur, p.alpha), None => "-".into() },
        "shift" => {
            let t = f(1);
            let n = (a.len() - 2) / 2;
            let of = |s: &str| Mixable::from_srgb8(rgb(s), u8::from_str_radix(&s[6..8], 16).unwrap());
            let (from, to): (Vec<_>, Vec<_>) = (a[2..2 + n].iter().map(|s| of(s)).collect(), a[2 + n..].iter().map(|s| of(s)).collect());
            let [r, g, b, _] = mix(&from[0], &to[0], t);
            let mut out = String::new();
            for i in 0..n {
                let ink = i > 0 && is_ink(&from[i], &to[i], &from[0], &to[0]);
                let v = mix_on(&from[i], &to[i], t, ink, [r, g, b]).map(|v| (v * 255.0).round().clamp(0.0, 255.0) as u8);
                write!(out, "{:02x}{:02x}{:02x}{:02x} ", v[0], v[1], v[2], v[3]).unwrap();
            }
            out
        }
        "dirs" => match state::config_dirs(Path::new(&a[1]), Some(OsStr::new(&a[2])), Some(OsStr::new(&a[3]))) { Some((l, o)) => format!("{} {}", l.to_string_lossy(), o.display()), None => "-".into() },
        "record" => match state::read_record(Path::new(&a[1])) {
            state::RecordRead::Missing => "missing".into(),
            state::RecordRead::Corrupt(why) => format!("broken {why}"),
            state::RecordRead::Present(r) => {
                state::write_record(Path::new(&a[2]), &r).unwrap();
                let whole = std::fs::read_to_string(Path::new(&a[2]).join("look.json")).unwrap();
                let v: serde_json::Value = serde_json::from_str(&whole).unwrap();
                format!("{whole} {v}")
            }
        },
        "mend" => match state::ensure_link(Path::new(&a[1])) {
            Ok(state::LinkRepair::Consistent) => "right".into(),
            Ok(state::LinkRepair::Healed(s)) => format!("healed {s}"),
            Ok(state::LinkRepair::Skipped(s)) => format!("left {s}"),
            Err(why) => format!("no {why}"),
        },
        "looks" => {
            let mut folders: Vec<(PathBuf, Origin)> = vec![];
            for p in a[1..].chunks(2) { folders.push((p[1].clone().into(), match p[0].as_str() { "user" => Origin::User, "installed" => Origin::Installed, "declared" => Origin::Declared, _ => Origin::Shipped })) }
            let c = catalog::discover_ordered(&folders);
            let mut out = String::new();
            for e in &c.entries { write!(out, "{}={}={}={}={} ", e.name, e.dir.display(), e.manifest_dir.display(), catalog::origin_name(e.origin), e.bytes.len()).unwrap() }
            for (n, d) in &c.shadowed { write!(out, "hidden:{n}={} ", d.display()).unwrap() }
            for n in ["abyss", "ink", "old-one", "linen"] { write!(out, "{n}>{} ", c.migrate(n).unwrap_or("-")).unwrap() }
            for n in &c.notes { write!(out, "| {n}").unwrap() }
            out
        }
        "over" => {
            let image = scoot_look::from_image::parse_ppm(&std::fs::read(&a[1]).unwrap()).unwrap();
            let sources = catalog::discover_ordered(&[(a[4].clone().into(), Origin::Shipped)]).sources();
            let look = match scoot_look::resolve(&sources, &a[3]) { Ok(l) => l, Err(e) => return format!("no base {e}") };
            let base = scoot_look::from_image::Base { name: &a[3], look: &look, sources: &sources };
            let emit = scoot_look::from_image::Emit { name: "mine", image: (a[5] != "").then_some(a[5].as_str()), source: "x.png", base: Some(base) };
            let polarity = match a[2].as_str() { "dark" => Some(scoot_look::schema::Polarity::Dark), "light" => Some(scoot_look::schema::Polarity::Light), _ => None };
            match scoot_look::from_image::build(&image, polarity, &emit) { Ok((_, text, warnings)) => format!("{text} | {}", warnings.join(" | ")), Err(why) => why }
        }
        other => panic!("{other}"),
    }
}

fn main() {
    let mut out = String::new();
    for line in std::io::stdin().lines() {
        let a: Vec<String> = line.unwrap().split(' ').map(plain).collect();
        writeln!(out, "{}", answer(&a).replace('\n', " ")).unwrap();
    }
    print!("{out}");
}
