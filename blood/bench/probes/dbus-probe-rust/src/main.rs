//! The Rust half of the comparison with the Blood package: the same commands
//! and the same lines of output as `bench/probes/dbus-probe`.

mod judge;
mod live;

use scoot_dbus::proto::Writer;
use std::io::{Read, Write};

/// Counts allocations, as Blood's own counter does.
struct Counting;
pub static MADE: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

unsafe impl std::alloc::GlobalAlloc for Counting {
    unsafe fn alloc(&self, layout: std::alloc::Layout) -> *mut u8 {
        MADE.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        unsafe { std::alloc::System.alloc(layout) }
    }
    unsafe fn realloc(&self, at: *mut u8, layout: std::alloc::Layout, size: usize) -> *mut u8 {
        MADE.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        unsafe { std::alloc::System.realloc(at, layout, size) }
    }
    unsafe fn dealloc(&self, at: *mut u8, layout: std::alloc::Layout) {
        unsafe { std::alloc::System.dealloc(at, layout) }
    }
}

#[global_allocator]
static ALLOC: Counting = Counting;

pub fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    match args.as_slice() {
        ["frames"] => frames(),
        ["judge", path] => judge::file(path),
        ["corpus", dir, count, out] => corpus(dir, count.parse().unwrap(), out),
        ["relay", listen, bus, log] => relay(listen, bus, log),
        ["late", listen, bus, ms] => late(listen, bus, ms.parse().unwrap()),
        ["follow", socket, seconds] => live::follow(socket, seconds.parse().unwrap()),
        ["serve", socket, name] => live::serve(socket, name),
        ["talk", socket, name, rounds] => live::talk(socket, name, rounds.parse().unwrap()),
        _ => std::process::exit(2),
    }
}

fn frames() {
    for name in ["D", "Do", "Doi", "Doin", "Doing", "DoingI", "DoingIt", "DoingItN"] {
        let mut all = Vec::new();
        let mut w = Writer::new();
        w.begin_call(7, ":1.42", "/a/b", "a.b.C", name, "", 0);
        all.extend(w.finish().unwrap());
        let mut w = Writer::new();
        w.begin_call(7, ":1.42", "/a/b", "a.b.C", name, "su", 1);
        w.str(name);
        w.u32(9);
        all.extend(w.finish().unwrap_or_default());
        let mut w = Writer::new();
        w.begin_return_to(7, ":1.42", 77, "as");
        let a = w.open_array(4).unwrap();
        for _ in 0..name.len() {
            w.str(name);
        }
        w.close_array(a);
        all.extend(w.finish().unwrap());
        let mut w = Writer::new();
        w.begin_error_to(7, ":1.42", 77, &format!("a.b.{name}"), "s");
        w.str("why");
        all.extend(w.finish().unwrap());
        let mut w = Writer::new();
        w.begin_signal(7, "/a/b", "a.b.C", name, "a{sv}");
        let d = w.open_array(8).unwrap();
        w.open_struct();
        w.str("k");
        w.variant("s");
        w.str(name);
        w.close_struct();
        w.open_struct();
        w.str("n");
        w.variant("(ybnqiuxt)");
        w.open_struct();
        w.u8(1);
        w.boolean(true);
        w.i16(-2);
        w.u16(3);
        w.i32(-4);
        w.u32(5);
        w.u64(u64::MAX - 5);
        w.u64(7);
        w.close_struct();
        w.close_struct();
        w.close_array(d);
        all.extend(w.finish().unwrap());
        println!("{}", hex(&all));
    }
    let (_, body) =
        scoot_dbus::scope::transient_body("app-scoot-foot-12.scope", 4242, "foot", "app.slice")
            .unwrap();
    println!("{}", hex(&body));
}

/// Writes `count` items: every file in `dir` whole, each cut short, then
/// copies with bytes changed, moved and removed.
fn corpus(dir: &str, count: usize, out: &str) {
    let mut paths: Vec<_> = std::fs::read_dir(dir).unwrap().map(|e| e.unwrap().path()).collect();
    paths.sort();
    let mut seeds: Vec<Vec<u8>> = Vec::new();
    for path in paths {
        let bytes = std::fs::read(path).unwrap();
        // The body of a message, as an item of its own.
        if let Ok(m) = scoot_dbus::proto::Message::parse(&bytes) {
            seeds.push(m.body.rest().to_vec());
        }
        seeds.push(bytes);
    }
    let mut file = std::io::BufWriter::new(std::fs::File::create(out).unwrap());
    let mut put = |item: &[u8]| {
        file.write_all(&(item.len() as u32).to_le_bytes()).unwrap();
        file.write_all(item).unwrap();
    };
    let mut made = 0;
    for seed in &seeds {
        for end in 0..=seed.len() {
            put(&seed[..end]);
            made += 1;
        }
    }
    let mut state = 0x9e37_79b9_7f4a_7c15u64;
    let mut next = |n: usize| {
        state ^= state << 13;
        state ^= state >> 7;
        state ^= state << 17;
        (state % n.max(1) as u64) as usize
    };
    while made < count {
        let mut item = seeds[next(seeds.len())].clone();
        for _ in 0..1 + next(4) {
            if item.is_empty() {
                break;
            }
            let at = next(item.len());
            match next(6) {
                0 => item[at] = next(256) as u8,
                1 | 2 => item[at] = next(9) as u8,
                3 => item[at] ^= 1 << next(8),
                4 => item[at] = b"ybnqiuxtdsogav(){}"[next(18)],
                _ => {
                    // A gap of 8 keeps the alignment.
                    let at = at & !7;
                    let end = (at + 8).min(item.len());
                    item.drain(at..end);
                }
            }
        }
        put(&item);
        made += 1;
    }
}

/// A bus that is slow to start: its socket is there `ms` before it listens.
fn late(listen: &str, bus: &str, ms: u64) {
    use rustix::net::{AddressFamily, SocketAddrUnix, SocketType};
    let fd = rustix::net::socket(AddressFamily::UNIX, SocketType::STREAM, None).unwrap();
    rustix::net::bind(&fd, &SocketAddrUnix::new(listen).unwrap()).unwrap();
    std::thread::sleep(std::time::Duration::from_millis(ms));
    rustix::net::listen(&fd, 8).unwrap();
    pass(std::os::unix::net::UnixListener::from(fd), bus, "/dev/null");
}

/// Passes one client's bytes on to the bus and back, writing what the client
/// said to `log`.
fn relay(listen: &str, bus: &str, log: &str) {
    pass(std::os::unix::net::UnixListener::bind(listen).unwrap(), bus, log);
}

fn pass(listener: std::os::unix::net::UnixListener, bus: &str, log: &str) {
    let (mut client, _) = listener.accept().unwrap();
    let mut bus = std::os::unix::net::UnixStream::connect(bus).unwrap();
    let (mut from_bus, mut to_client) = (bus.try_clone().unwrap(), client.try_clone().unwrap());
    std::thread::spawn(move || std::io::copy(&mut from_bus, &mut to_client));
    let mut log = std::fs::File::create(log).unwrap();
    let mut buffer = [0; 65536];
    while let Ok(n @ 1..) = client.read(&mut buffer) {
        log.write_all(&buffer[..n]).unwrap();
        bus.write_all(&buffer[..n]).unwrap();
    }
}
