//! The Rust half of the codec comparison.
//!
//! `ctl-probe codec` reads lines, `Q` or `R` and then a request or a response,
//! and prints for each `=` and the message encoded again, or `!` and why not.
//! `ctl-probe gen SEED COUNT` prints such lines: messages of every kind, whole
//! and spoiled in ways a schema or a parser could miss. `ctl-probe look WORDS`
//! reads a command line as `scoot look` does and runs nothing: some of them
//! change the machine. `ctl-probe msg WORDS` prints what `scoot msg` would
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
    let code = match scootctl::look::parse_look(words.iter().cloned()) {
        Err(why) => {
            eprintln!("scoot: {why}");
            2
        }
        Ok(_) => {
            let verb = look_verb(words);
            eprintln!(
                "scoot: `look {verb}` needs scoot-look, which is not ported to Blood yet: use the Rust scoot"
            );
            1
        }
    };
    std::process::exit(code);
}

/// The first word that is not one of the flags that go anywhere.
fn look_verb(words: &[String]) -> &str {
    let mut words = words.iter();
    while let Some(word) = words.next() {
        match word.as_str() {
            "--state" | "--socket" => {
                words.next();
            }
            "--json" => {}
            w if w.starts_with("--state=") || w.starts_with("--socket=") => {}
            w => return w,
        }
    }
    ""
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
