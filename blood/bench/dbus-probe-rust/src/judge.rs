use scoot_dbus::bluez::{self, Iface};
use scoot_dbus::proto::{self, MenuItem, MenuToggle, Message, Reader};
use scoot_dbus::mpris;
use std::fmt::Write;

fn mark(d: &[u8]) -> String {
    let mut h = 0xcbf2_9ce4_8422_2325u64;
    for b in d {
        h = (h ^ u64::from(*b)).wrapping_mul(0x100_0000_01b3);
    }
    format!("{}:{h}", d.len())
}

fn some(s: Option<&str>) -> String {
    s.map_or("-".into(), |s| mark(s.as_bytes()))
}

fn flag(b: Option<bool>) -> &'static str {
    match b {
        Some(true) => "y",
        Some(false) => "n",
        None => "-",
    }
}

fn number(n: Option<u8>) -> String {
    n.map_or("-".into(), |n| n.to_string())
}

pub fn file(path: &str) {
    let d = std::fs::read(path).unwrap();
    let quiet = std::env::var_os("QUIET").is_some();
    let (mut at, mut n, mut sum) = (0, 0, 0);
    let start = std::time::Instant::now();
    let mut out = std::io::BufWriter::new(std::io::stdout());
    while at + 4 <= d.len() {
        let len = u32::from_le_bytes(d[at..at + 4].try_into().unwrap()) as usize;
        at += 4;
        let line = one(&d[at..at + len]);
        sum += line.len();
        if !quiet {
            use std::io::Write as _;
            writeln!(out, "{n} {line}").unwrap();
        }
        at += len;
        n += 1;
    }
    if quiet {
        println!("{n} items, {} us, {sum}", start.elapsed().as_micros());
    }
}

fn one(d: &[u8]) -> String {
    let mut s = String::new();
    match proto::frame_header(d) {
        Err(()) => s.push_str("len=bad"),
        Ok(None) => s.push_str("len=?"),
        Ok(Some(n)) => write!(s, "len={n}").unwrap(),
    }
    if let Ok(m) = Message::parse(d) {
        let kind = match m.kind {
            proto::Kind::MethodCall => 1,
            proto::Kind::MethodReturn => 2,
            proto::Kind::Error => 3,
            proto::Kind::Signal => 4,
        };
        write!(s, " {kind} {} {}", m.serial, m.reply_serial.unwrap_or(0)).unwrap();
        for x in [m.path, m.interface, m.member, m.error, m.sender, m.destination, Some(m.signature)] {
            write!(s, " {}", mark(x.unwrap_or("").as_bytes())).unwrap();
        }
        let body = m.body.rest();
        write!(s, " {}", mark(body)).unwrap();
        let mut r = Reader::le(body);
        let mut good = true;
        for t in types(m.signature) {
            good = good && r.skip(t).is_ok();
        }
        s.push_str(if good && r.exhausted() { " whole" } else { " broken" });
        shapes(body, &mut s);
    } else {
        s.push_str(" refused");
    }
    shapes(d, &mut s);
    s
}

/// The complete types a valid signature is made of.
fn types(sig: &str) -> Vec<&str> {
    let (mut out, mut from) = (Vec::new(), 0);
    for end in 1..=sig.len() {
        if proto::check_signature(&sig[from..end]).is_ok() {
            out.push(&sig[from..end]);
            from = end;
        }
    }
    out
}

fn shapes(d: &[u8], s: &mut String) {
    for t in ["a{sv}", "a(iiay)", "as", "v", "a{oa{sa{sv}}}", "(sa(iiay)ss)", "s", "g", "ad"] {
        let mut r = Reader::le(d);
        if r.skip(t).is_ok() {
            write!(s, " {}", d.len() - r.remaining()).unwrap();
        } else {
            s.push_str(" x");
        }
    }
    if let Ok(i) = proto::read_item_props(d) {
        s.push_str(" item");
        for x in [
            i.status, i.title, i.menu, i.icon_name, i.icon_theme_path, i.attention_icon_name,
            i.overlay_icon_name,
        ] {
            write!(s, " {}", some(x)).unwrap();
        }
        write!(s, " {}", flag(i.item_is_menu)).unwrap();
        if let Some((a, b)) = i.tooltip {
            write!(s, " {} {}", mark(a.as_bytes()), mark(b.as_bytes())).unwrap();
        }
        if let Some(pixmaps) = i.pixmaps {
            s.push_str(" pixmaps");
            for p in pixmaps {
                write!(s, " {}x{} {}", p.width, p.height, mark(p.pixels)).unwrap();
            }
        }
    }
    if let Ok(p) = mpris::read_player_props(d) {
        s.push_str(" player");
        player(&p, s);
    }
    if let Ok(c) = mpris::read_properties_changed(d) {
        if c.interface == mpris::PLAYER {
            write!(s, " change {}", c.invalidated).unwrap();
            player(&c.props, s);
        } else {
            s.push_str(" other");
        }
    }
    if let Ok(v) = bluez::read_managed_objects(d) {
        s.push_str(" objects");
        for o in v {
            object(&o, s);
        }
    }
    if let Ok(o) = bluez::read_interfaces_added(d) {
        s.push_str(" added");
        object(&o, s);
    }
    if let Ok((path, names)) = bluez::read_interfaces_removed(d) {
        let has = |n: &str| names.contains(&n);
        write!(
            s,
            " removed {} {}{}{}",
            mark(path.as_bytes()),
            has(bluez::ADAPTER),
            has(bluez::DEVICE),
            has(bluez::BATTERY)
        )
        .unwrap();
    }
    if let Ok(o) = bluez::read_device_all(d) {
        write!(s, " device {} {} {}", flag(o.connected), some(o.name), some(o.alias)).unwrap();
    }
    if let Ok(c) = bluez::read_properties_changed(d) {
        let kind = match c.iface {
            Iface::Adapter => "adapter",
            Iface::Device => "device",
            Iface::Battery => "battery",
            Iface::Other => "none",
        };
        write!(
            s,
            " changed {kind} {} {} {} {} {} {}",
            c.invalidated,
            flag(c.adapter.powered),
            flag(c.device.connected),
            some(c.device.name),
            some(c.device.alias),
            number(c.battery.percentage)
        )
        .unwrap();
    }
    if let Ok((revision, items)) = proto::read_menu_layout("u(ia{sv}av)", d) {
        write!(s, " menu {revision}").unwrap();
        for item in &items {
            row(item, 1, s);
        }
    }
    if let Ok(x) = proto::read_layout_updated("ui", d) {
        write!(s, " updated {x}").unwrap();
    }
}

fn row(r: &MenuItem<'_>, level: usize, s: &mut String) {
    let toggle = match r.toggle {
        MenuToggle::None => "-",
        MenuToggle::Check => "c",
        MenuToggle::Radio => "r",
    };
    write!(
        s,
        " {level}/{} {} {}{}{}{} {toggle}{}",
        r.id,
        some(r.label),
        r.enabled,
        r.visible,
        r.separator,
        r.submenu,
        r.toggle_state
    )
    .unwrap();
    for child in &r.children {
        row(child, level + 1, s);
    }
}

fn player(p: &mpris::Props<'_>, s: &mut String) {
    write!(
        s,
        " {} {}{}{}",
        some(p.status),
        flag(p.can_go_next),
        flag(p.can_go_previous),
        flag(p.can_control)
    )
    .unwrap();
    if let Some(t) = &p.metadata {
        write!(s, " track {}", some(t.title)).unwrap();
        for a in &t.artists {
            write!(s, " {}", mark(a.as_bytes())).unwrap();
        }
    }
}

fn object(o: &bluez::Object<'_>, s: &mut String) {
    write!(s, " {}", mark(o.path.as_bytes())).unwrap();
    if let Some(a) = &o.adapter {
        write!(s, " adapter {}", flag(a.powered)).unwrap();
    }
    if let Some(d) = &o.device {
        write!(s, " device {} {} {}", flag(d.connected), some(d.name), some(d.alias)).unwrap();
    }
    if let Some(b) = &o.battery {
        write!(s, " battery {}", number(b.percentage)).unwrap();
    }
}
