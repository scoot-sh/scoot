//! The Rust half of bench/lock/a11y.sh: the app of bench/probes/a11y-probe, `screen`.
use rustix::event::{PollFd, PollFlags, Timespec, poll};
use scoot_dbus::atspi::{Bridge, Key, Politeness, Tree};
use std::io::Read;
use std::os::fd::AsFd;
use std::time::Instant;

fn main() {
    let address = std::env::var_os("DBUS_SESSION_BUS_ADDRESS");
    let mut b = Bridge::new("screen reader", 12, Bridge::session_addr(address.as_deref()), "scoot", "9.9", "de_DE.UTF-8");
    b.begin();
    let mut shown = Tree::new(12);
    let mut have = Vec::new();
    let stdin = std::io::stdin();
    loop {
        let mut sources = Vec::new();
        let (input, ready) = {
            let held = stdin.as_fd();
            let mut fds = vec![PollFd::new(&held, PollFlags::IN)];
            let mut own = Vec::new();
            b.watch(&mut |fd, flags, source| {
                own.push((fd, flags));
                sources.push(source);
            });
            fds.extend(own.iter().map(|(fd, flags)| PollFd::from_borrowed_fd(*fd, *flags)));
            let wait = b.due().map(|at| {
                let d = at.saturating_duration_since(Instant::now());
                Timespec { tv_sec: d.as_secs() as i64, tv_nsec: i64::from(d.subsec_nanos()) }
            });
            let _ = poll(&mut fds, wait.as_ref());
            (!fds[0].revents().is_empty(), fds[1..].iter().map(PollFd::revents).collect::<Vec<_>>())
        };
        for (source, flags) in sources.into_iter().zip(ready) {
            if !flags.is_empty() {
                b.on_ready(source, flags);
            }
        }
        if input {
            let mut chunk = [0; 4096];
            let got = stdin.lock().read(&mut chunk).unwrap_or(0);
            if got == 0 {
                return;
            }
            have.extend_from_slice(&chunk[..got]);
            while let Some(end) = have.iter().position(|&c| c == b'\n') {
                let line = String::from_utf8(have.drain(..=end).collect()).unwrap();
                let w: Vec<&str> = line.trim_end_matches('\n').split('\t').collect();
                let n = |i: usize| w[i].parse::<u64>().unwrap_or(0);
                match w[0] {
                    "key" => b.key(Key { pressed: w[1] == "1", keysym: n(2) as u32, keycode: n(3) as u32, modifiers: n(4) as u32 }, w[5] == "1"),
                    "say" => b.announce(n(1) as u16, w[3], if w[2] == "1" { Politeness::Polite } else { Politeness::Assertive }),
                    "node" => {
                        let id = n(1) as u16;
                        shown.put(id, n(2) as u32, n(3) as u16, w[4] == "1", n(5));
                        shown.set_name(id, w[6]);
                        shown.set_description(id, w[7]);
                        match w[8] {
                            "plain" => shown.set_text(id, w[9], n(10) as usize, w[11] == "1"),
                            "masked" => shown.set_masked(id, n(9) as usize, n(10) as usize, w[11] == "1"),
                            _ => shown.set_no_text(id),
                        }
                    }
                    _ => {}
                }
            }
        }
        if b.wanted() {
            b.tree_mut().copy_from(&shown);
            b.commit();
        }
    }
}
