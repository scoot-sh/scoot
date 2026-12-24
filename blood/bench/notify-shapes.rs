//! Prints the Rust stack for each case on standard input: goes into
//! crates/scootnotify/examples of a copy of the sources (notify-shapes.sh).
use scootnotify::bus::{hints::Urgency, notify::Action};
use scootnotify::config::{Anchor, Config, StackStyle, TimeFormat, TimeStyle};
use scootnotify::look::{CardMark, CardShape, Look};
use scootnotify::model::{expiry::Clock, store::{Icon, Notification}};
use scootnotify::view::{clock::Wall, deck, layout::{self, Line, Rect, Tether}};
use std::io::Read;

fn at(r: &Rect) -> String { format!("{} {} {} {}", r.x, r.y, r.width, r.height) }

fn line(name: &str, l: &Line) {
    print!("  {name} {} {} ", l.x, l.baseline);
    for r in &l.runs { print!("{{{}{}{}}}{}", if r.bold { "b" } else { "" }, if r.italic { "i" } else { "" }, if r.underline { "u" } else { "" }, r.text) }
    println!();
}

fn main() {
    let font = std::fs::read(std::env::args().nth(1).unwrap()).unwrap();
    let text = scootui::text::Text::new(ab_glyph::FontArc::new(ab_glyph::FontVec::try_from_vec(font).unwrap()));
    let mut input = String::new();
    std::io::stdin().read_to_string(&mut input).unwrap();
    for case in input.lines() {
        let c: serde_json::Value = serde_json::from_str(case).unwrap();
        let (n, b) = (|k: &str| c[k].as_i64().unwrap(), |k: &str| c[k].as_bool().unwrap());
        let notes: Vec<Notification> = c["notes"].as_array().unwrap().iter().map(|s| {
            let t = |k: &str| s[k].as_str().unwrap().to_owned();
            let a: Vec<&str> = s["actions"].as_array().unwrap().iter().map(|a| a.as_str().unwrap()).collect();
            Notification {
                id: s["id"].as_u64().unwrap() as u32, app_name: t("app"), sender: String::new(), icon: Icon::None,
                image: if s["image"].as_bool().unwrap() { Icon::Name("picture".into()) } else { Icon::None },
                summary: t("summary"), body: t("body"), plain_body: String::new(),
                actions: a.chunks(2).map(|p| Action { key: p[0].into(), label: p[1].into() }).collect(),
                urgency: if s["critical"].as_bool().unwrap() { Urgency::Critical } else { Urgency::Normal },
                category: String::new(), desktop_entry: t("entry"), transient: false, resident: false, keep_history: true, output: None,
                value: u8::try_from(s["value"].as_i64().unwrap()).ok(), seq: 0, timeout_ms: None, created_ms: s["created"].as_u64().unwrap(), shown_ms: None, origin: vec![], clock: Clock::waiting(),
            }
        }).collect();
        let config = Config {
            width_px: n("width") as u32, border_px: n("border") as u32, radius: Some(n("radius") as u32), max_visible: n("visible") as u32, body_lines: n("lines") as u32,
            time_style: if b("relative") { TimeStyle::Relative } else { TimeStyle::Absolute }, stack: if b("deck") { StackStyle::Deck } else { StackStyle::List },
            anchor: if b("left") { Anchor::TopLeft } else { Anchor::TopRight }, ..Config::default()
        };
        let look = Look { shape: if b("pill") { CardShape::Pill } else { CardShape::Rounded }, mark: if b("dot") { CardMark::Dot } else { CardMark::None }, title_spacing: n("track") as i32, ..Look::default() };
        let wall = Wall::new(scoot_rt::tz::tzif::Tz::utc(), if b("twelve") { TimeFormat::H12 } else { TimeFormat::H24 });
        let map: Vec<u32> = c["map"].as_array().unwrap().iter().map(|v| v.as_u64().unwrap() as u32).collect();
        let tether = (map.len() == 3).then(|| Tether { card: map[0], column: map[1], columns: map[2] });
        let live: Vec<&Notification> = notes.iter().collect();
        let em = n("em") as f32;
        let mut s = layout::layout_with_tether(&live, &config, &text, em, c["now"].as_u64().unwrap(), &look, &wall, tether);
        if b("deck") {
            s = deck::collapse(s, |id| notes.iter().any(|n| n.id == id && n.urgency == Urgency::Critical), &config, &look, &text, em);
        }
        println!("stack {} {} {} {}", s.width, s.height, s.hidden, s.relabel_ms.unwrap_or(0));
        for k in &s.cards {
            println!("card {} {}", k.id, at(&k.rect));
            println!("  icon {}\n  close {}", at(&k.icon), at(&k.close));
            k.summary.iter().for_each(|l| line("title", l));
            k.body.iter().for_each(|l| line("body", l));
            for b in &k.buttons { println!("  button {} {} |{}|", at(&b.rect), b.key, b.label) }
            if let Some(r) = &k.capsule { println!("  ring {} {}", at(&r.ring), r.value) } else {
                for (name, r) in [("image", &k.image), ("dot", &k.dot), ("badge", &k.badge), ("bar", &k.progress_bar)] { if let Some(r) = r { println!("  {name} {}", at(r)) } }
                let time = k.app.runs[1].text.strip_prefix(" · ").unwrap_or("");
                println!("  foot {} {} |{}|{}|{}|", k.app.x, k.app.baseline, k.app.runs[0].text, time, k.go.runs[0].text);
            }
            if let Some(t) = &k.tether {
                if let Some(r) = &t.left { println!("  more-left {}", at(r)) }
                for r in &t.cells { println!("  cell {}", at(r)) }
                if let Some(r) = &t.right { println!("  more-right {}", at(r)) }
                println!("  lit {}", t.lit);
            }
        }
        for r in &s.sheets { println!("sheet {}", at(&r.rect)) }
        if let Some(p) = &s.pill { println!("pill {} {} |{}|", at(&p.rect), p.baseline, p.more) }
    }
}
