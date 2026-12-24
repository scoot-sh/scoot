use crate::{MADE, hex};
use rustix::event::{PollFd, PollFlags, Timespec, poll};
use scoot_dbus::conn::{self, Conn, Event};
use scoot_dbus::proto::{self, Writer};
use std::sync::atomic::Ordering;
use std::time::Instant;

const BUS: &str = "org.freedesktop.DBus";
const BUS_PATH: &str = "/org/freedesktop/DBus";
const PATH: &str = "/probe";
const INTERFACE: &str = "org.scoot.Probe";

fn wait(c: &Conn) {
    let flags = if c.want_write() { PollFlags::IN | PollFlags::OUT } else { PollFlags::IN };
    let fd = c.as_fd();
    let _ = poll(&mut [PollFd::new(&fd, flags)], Some(&Timespec { tv_sec: 5, tv_nsec: 0 }));
}

fn body(write: impl FnOnce(&mut Writer)) -> Vec<u8> {
    let mut w = Writer::with_cap(4_000_000);
    write(&mut w);
    w.take_body().unwrap()
}

pub fn serve(socket: &str, name: &str) {
    let mut c = conn::connect(socket.as_ref()).unwrap();
    c.set_max_message(4_000_000);
    let ask = body(|w| {
        w.str(name);
        w.u32(4);
    });
    c.call(BUS, BUS_PATH, BUS, "RequestName", "su", &ask, 0, 1).unwrap();
    let mut going = true;
    while going && !c.dead() {
        let (events, more) = c.pump();
        for e in events {
            match e {
                Event::Reply { body, .. } => println!("serving {}", body == [1, 0, 0, 0]),
                Event::MethodCall { sender, member, serial, signature, body: said, .. } => match member.as_str() {
                    "Echo" => c.reply_return(&sender, serial, &signature, &said),
                    "Emit" => {
                        c.signal(PATH, INTERFACE, "Did", "u", &body(|w| w.u32(42)));
                        c.reply_return(&sender, serial, "", &[]);
                    }
                    "Big" => {
                        // `reply_return` drops one past 1 MiB and says nothing,
                        // whatever `set_max_message` allows.
                        let mut w = Writer::with_cap(4_000_000);
                        w.begin_return_to(900_000, &sender, serial, "ay");
                        let a = w.open_array(1).unwrap();
                        w.raw(&vec![5; 2_000_000]);
                        w.close_array(a);
                        c.queue_raw(&w.finish().unwrap());
                    }
                    "Quit" => {
                        c.reply_return(&sender, serial, "", &[]);
                        going = false;
                    }
                    _ => c.reply_error_body(&sender, serial, "org.scoot.Probe.No", "s", &body(|w| w.str("no such thing"))),
                },
                _ => {}
            }
        }
        if going && !more {
            wait(&c);
        }
    }
    while c.want_write() && !c.dead() {
        wait(&c);
        let _ = c.pump();
    }
}

/// Waits for the answer to `token`, telling of everything before it.
fn answer(c: &mut Conn, token: u64, tell: bool) {
    let mut there = false;
    while !there {
        assert!(!c.dead(), "lost");
        let (events, more) = c.pump();
        for e in events {
            let (what, got, name, signature, body) = match e {
                Event::Reply { token, signature, body } => ("reply", token, String::new(), signature, body),
                Event::CallError { token, name } => ("failed", token, name, String::new(), Vec::new()),
                Event::Dropped { token } => ("too long", token, String::new(), String::new(), Vec::new()),
                Event::Signal { member, signature, body, .. } => ("signal", 0, member, signature, body),
                Event::MethodCall { member, signature, body, .. } => ("call", 0, member, signature, body),
            };
            if tell {
                let shown = if name == "NameAcquired" || what == "reply" && token > 1 && token < 4 { String::new() } else { hex(&body) };
                println!("{what} {got} {name} {signature} {shown}");
            }
            there |= got == token && what != "signal" && what != "call";
        }
        if !there && !more {
            wait(c);
        }
    }
}

pub fn talk(socket: &str, name: &str, rounds: usize) {
    let mut c = conn::connect(socket.as_ref()).unwrap();
    println!("ready 0   ");
    let text = |s: &str| body(|w| w.str(s));
    c.call(BUS, BUS_PATH, BUS, "AddMatch", "s", &text("type='signal',interface='org.scoot.Probe'"), 0, 1).unwrap();
    answer(&mut c, 1, true);
    c.call(BUS, BUS_PATH, BUS, "ListNames", "", &[], 0, 2).unwrap();
    answer(&mut c, 2, true);
    c.call(BUS, BUS_PATH, BUS, "GetNameOwner", "s", &text(name), 0, 3).unwrap();
    answer(&mut c, 3, true);
    c.call(BUS, BUS_PATH, BUS, "GetNameOwner", "s", &text("org.scoot.Nobody"), 0, 4).unwrap();
    answer(&mut c, 4, true);
    for (i, member) in ["Emit", "Fail", "Big"].iter().enumerate() {
        c.call(name, PATH, INTERFACE, member, "", &[], 0, 5 + i as u64).unwrap();
        answer(&mut c, 5 + i as u64, true);
    }
    c.call(name, PATH, "org.freedesktop.DBus.Properties", "GetAll", "s", &text(INTERFACE), 0, 8).unwrap();
    answer(&mut c, 8, true);
    c.call(name, PATH, INTERFACE, "Echo", "s", &text("no answer wanted"), proto::flag::NO_REPLY_EXPECTED, 0).unwrap();
    let ask = body(|w| {
        w.str("org.scoot.Probe.Talk");
        w.u32(4);
    });
    c.call(BUS, BUS_PATH, BUS, "RequestName", "su", &ask, 0, 9).unwrap();
    answer(&mut c, 9, true);
    let mut times = Vec::with_capacity(rounds);
    let mut before = 0;
    let mut said = Writer::new();
    for i in 0..rounds {
        if i == 100 {
            before = MADE.load(Ordering::Relaxed);
        }
        let start = Instant::now();
        said.reset();
        said.str("round and round");
        c.call(name, PATH, INTERFACE, "Echo", "s", said.body().unwrap(), 0, 10).unwrap();
        answer(&mut c, 10, false);
        times.push(start.elapsed().as_nanos());
    }
    let made = MADE.load(Ordering::Relaxed) - before;
    if rounds > 100 {
        times.sort_unstable();
        eprintln!(
            "round trips: median {} ns, 99% {} ns, {made} allocations after the first 100",
            times[rounds / 2],
            times[rounds * 99 / 100]
        );
    }
}

struct Held(Conn);

impl scoot_dbus::link::Session for Held {
    fn conn(&self) -> &Conn {
        &self.0
    }
    fn conn_mut(&mut self) -> &mut Conn {
        &mut self.0
    }
}

/// A link kept for some seconds, telling when it is made and lost.
pub fn follow(socket: &str, seconds: u64) {
    use scoot_dbus::link::{Addr, Link};
    let mut link = Link::start("probe", Addr::Path(socket.into()), Held);
    let end = Instant::now() + std::time::Duration::from_secs(seconds);
    let (mut live, mut wakes) = (link.live().is_some(), 0);
    println!("{}", if live { "made" } else { "absent" });
    loop {
        let left = end.saturating_duration_since(Instant::now());
        if left.is_zero() {
            break;
        }
        let mut fds = Vec::new();
        link.watch(&mut |fd, flags| fds.push((fd, flags)));
        let mut polled: Vec<_> = fds.iter().map(|(fd, flags)| PollFd::new(fd, *flags)).collect();
        let limit = Timespec { tv_sec: left.as_secs() as i64, tv_nsec: i64::from(left.subsec_nanos()) };
        let _ = poll(&mut polled, Some(&limit));
        let ready = polled.iter().position(|p| !p.revents().is_empty());
        let flags = ready.map(|i| polled[i].revents());
        drop(polled);
        drop(fds);
        wakes += 1;
        if let (Some(source), Some(flags)) = (ready, flags) {
            link.on_ready(source, flags, &mut |_, _| false);
        }
        if link.live().is_some() != live {
            live = !live;
            println!("{}", if live { "made" } else { "lost" });
        }
    }
    eprintln!("{wakes} wakes");
}
