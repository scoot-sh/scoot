//! The Rust half of the codec comparison.
//!
//! `ctl-probe codec` reads lines, `Q` or `R` and then a request or a response,
//! and prints for each `=` and the message encoded again, or `!` and why not.
//! `ctl-probe gen SEED COUNT` prints such lines: messages of every kind, whole
//! and spoiled in ways a schema or a parser could miss. `ctl-probe look WORDS`
//! prints what `scoot look` reads in a command line and runs nothing: some of
//! them change the machine. `ctl-probe msg WORDS` prints what `scoot msg` would
//! send, where a picture would go, and its two flags.

mod damage;
mod make;

use std::io::{BufRead, Write};

use scoot_ipc::{Request, Response, decode, encode};

fn main() {
    let args: Vec<String> = std::env::args().collect();
    match args.get(1).map(String::as_str) {
        Some("codec") => codec(),
        Some("gen") => generate(args[2].parse().unwrap(), args[3].parse().unwrap()),
        Some("look") => look(&args[2..]),
        Some("msg") => msg(&args[2..]),
        _ => panic!("codec, gen SEED COUNT, msg WORDS, or look WORDS"),
    }
}

fn msg(words: &[String]) {
    match scootctl::parse_msg(words.iter().cloned()) {
        Err(why) => println!("!{why}"),
        Ok(m) => println!(
            "={}|{}|{}|{}",
            encode(&m.request).unwrap().trim_end(),
            m.out.map(|p| p.display().to_string()).unwrap_or_default(),
            m.json,
            m.wait_locked
        ),
    }
}

fn look(words: &[String]) {
    use scootctl::look::Command;
    match scootctl::look::parse_look(words.iter().cloned()) {
        Err(why) => {
            eprintln!("scoot: {why}");
            std::process::exit(2);
        }
        Ok(l) => {
            // What such a command never looks at is left out.
            let command = match &l.command {
                Command::Apply { name: None, .. } => "Keep".to_owned(),
                Command::Preview {
                    target,
                    capture: false,
                    origin,
                    ..
                } => format!(
                    "Preview {{ target: {target:?}, capture: false, origin: {origin:?} }}"
                ),
                c => format!("{c:?}"),
            };
            println!(
                "{command} state: {:?} socket: {:?} json: {}",
                l.state, l.socket, l.json
            );
        }
    }
}

fn codec() {
    let mut input = std::io::stdin().lock();
    let mut out = std::io::BufWriter::new(std::io::stdout().lock());
    let mut line = Vec::new();
    loop {
        line.clear();
        if input.read_until(b'\n', &mut line).unwrap() == 0 {
            break;
        }
        if line.last() == Some(&b'\n') {
            line.pop();
        }
        let answer = match std::str::from_utf8(&line[1..]) {
            // What `read_line` says of it, before any decoding.
            Err(_) => Err("not UTF-8".to_owned()),
            Ok(text) if line[0] == b'Q' => decode::<Request>(text)
                .map(|m| encode(&m).unwrap())
                .map_err(|e| e.to_string()),
            Ok(text) => decode::<Response>(text)
                .map(|m| encode(&m).unwrap())
                .map_err(|e| e.to_string()),
        };
        match answer {
            Ok(text) => write!(out, "={text}").unwrap(),
            Err(why) => writeln!(out, "!{}", why.replace('\n', " ")).unwrap(),
        }
    }
}

fn generate(seed: u64, count: u64) {
    let mut r = make::Rng(seed.wrapping_mul(0x9e37_79b9_7f4a_7c15) | 1);
    let mut out = std::io::BufWriter::new(std::io::stdout().lock());
    for _ in 0..count {
        let (kind, text) = if r.pick(2) == 0 {
            (b'Q', encode(&make::request(&mut r)).unwrap())
        } else {
            (b'R', encode(&make::response(&mut r)).unwrap())
        };
        let mut bytes = text.trim_end().as_bytes().to_vec();
        match r.pick(4) {
            0 => {}
            1 | 2 => bytes = damage::reshape(&mut r, &bytes),
            _ => damage::spoil(&mut r, &mut bytes),
        }
        bytes.retain(|b| *b != b'\n');
        out.write_all(&[kind]).unwrap();
        out.write_all(&bytes).unwrap();
        out.write_all(b"\n").unwrap();
    }
}
