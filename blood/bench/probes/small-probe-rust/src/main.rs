//! The Rust half of bench/speed/small.sh: the same commands and lines as bench/probes/small-probe.
use scoot_rt::{easing, fade, tz};
use scoot_xdg::{desktop_entry as de, locale};
use std::fmt::Write;

fn hex(s: &str) -> String {
    s.bytes().map(|b| format!("{b:02x}")).collect()
}

fn shown(s: Option<&str>) -> String {
    s.map_or("-".into(), hex)
}

fn entries(mut d: &[u8]) -> String {
    let mut out = String::new();
    while d.len() >= 4 {
        let n = u32::from_le_bytes(d[..4].try_into().unwrap()) as usize;
        let one = &d[4..4 + n];
        d = &d[4 + n..];
        let Ok(e) = de::parse(one) else {
            out.push_str("broken\n");
            continue;
        };
        write!(out, "entry {}", e.notes.len()).unwrap();
        let g = &e.groups[0];
        for key in ["Name", "Exec", "Icon"] {
            write!(out, " {}", shown(g.get(key))).unwrap();
            for l in ["de_DE.UTF-8@x", "de", "sr@latin", "C"] {
                let l = locale::parse_locale(l);
                write!(out, ",{}", shown(locale::get_localized(|k| g.get(k), key, l.as_ref()).as_deref())).unwrap();
            }
        }
        match de::split_list(g.get("Icon").unwrap_or("")) {
            Ok(v) => v.iter().for_each(|i| write!(out, " {}/{}", hex(i), hex(&de::clean_display(i))).unwrap()),
            Err(_) => out.push_str(" bad"),
        }
        out.push('\n');
    }
    out
}

fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    match a[0].as_str() {
        "entries" => print!("{}", entries(&std::fs::read(&a[1]).unwrap())),
        "zone" => {
            let n = |i: usize| a[i].parse::<i64>().unwrap();
            let z = tz::zone::load(&tz::zone::Spec::from_env());
            println!("{}", if z.problem.is_none() { "ok" } else { "problem" });
            let (mut t, mut last) = (n(1), String::new());
            while t < n(2) {
                let l = z.tz.at(t);
                let now = format!("{} {} {}", l.offset, l.dst, l.abbr.as_str());
                if now != last {
                    println!("{t} {now}");
                }
                last = now;
                t += n(3);
            }
            for day in 0..40 {
                for m in [0, 90, 150, 1439] {
                    print!("{} ", tz::wall::first_reach(&z.tz, n(1) / 86_400 + day * 97, m));
                }
            }
            println!();
        }
        "ease" => {
            for i in 0..1001 {
                let t = f64::from(i) / 1000.0;
                for c in fade::Easing::ALL {
                    print!("{} ", (fade::ease(c, t) * 1e6 + 0.5) as i64);
                }
                print!("{} ", (f64::from(easing::easing_factor(t as f32, easing::Easing::Spring)) * 1e6 + 0.5) as i64);
                println!("{}", (f64::from(easing::bounce_factor(t as f32, 0.37)) * 1e6 + 0.5) as i64);
            }
        }
        _ => std::process::exit(2),
    }
}
