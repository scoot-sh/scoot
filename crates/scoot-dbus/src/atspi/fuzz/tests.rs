//! The atspi target's seed corpus and every past finding, replayed on the
//! stable toolchain through the target's own check, and a fixed sweep of
//! generated inputs so every `cargo test` fuzzes a little.

use std::path::{Path, PathBuf};

use crate::proto::Writer;

fn fuzz_dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("fuzz")
}

/// Every file in `dir` but dotfiles (a `.gitkeep`), sorted, so a failure
/// names the same one each run.
fn files(dir: &Path) -> Vec<PathBuf> {
    let mut files: Vec<PathBuf> = std::fs::read_dir(dir)
        .unwrap_or_else(|e| panic!("{}: {e}", dir.display()))
        .map(|entry| entry.unwrap().path())
        .filter(|path| {
            let hidden = path
                .file_name()
                .is_some_and(|name| name.as_encoded_bytes().starts_with(b"."));
            path.is_file() && !hidden
        })
        .collect();
    files.sort();
    files
}

#[test]
fn the_atspi_corpus_and_every_past_finding_replay_cleanly() {
    let corpus = files(&fuzz_dir().join("corpus").join("atspi"));
    let regressions = files(&fuzz_dir().join("regressions").join("atspi"));
    assert!(corpus.len() >= 4, "atspi: {} seed files", corpus.len());
    for path in corpus.iter().chain(&regressions) {
        let data = std::fs::read(path).unwrap();
        let returned = super::atspi(&data);
        eprintln!(
            "{} ({} bytes): {returned} returns",
            path.display(),
            data.len()
        );
        // A seed is made to reach the answers: one that reaches none has
        // been misread (a length byte off, a stale encoding).
        if corpus.contains(path) {
            assert!(returned > 0, "{}: no call answered", path.display());
        }
    }
}

/// A screen reader's real calls, marshalled whole, as the bridge takes
/// them off the bus.
#[test]
fn the_check_answers_whole_method_calls() {
    super::atspi(b"");
    super::atspi(&[0xff; 64]);
    let calls: [(&str, &str, &str, &str); 6] = [
        (
            "/org/a11y/atspi/accessible/root",
            super::wire::PROPERTIES,
            "GetAll",
            "s",
        ),
        (
            "/org/a11y/atspi/accessible/1",
            super::wire::PROPERTIES,
            "Get",
            "ss",
        ),
        (
            "/org/a11y/atspi/accessible/1",
            super::wire::ACCESSIBLE,
            "GetChildren",
            "",
        ),
        (
            "/org/a11y/atspi/accessible/root",
            super::wire::PROPERTIES,
            "Set",
            "ssv",
        ),
        (
            "/org/a11y/atspi/accessible/65535",
            super::wire::ACCESSIBLE,
            "GetState",
            "",
        ),
        (
            "/org/a11y/atspi/accessible/root",
            super::wire::PEER,
            "Ping",
            "",
        ),
    ];
    for (path, interface, member, signature) in calls {
        let mut w = Writer::new();
        w.begin_call(5, ":1.2", path, interface, member, signature, 0);
        for code in signature.bytes() {
            match code {
                b's' => w.str(super::wire::ACCESSIBLE),
                b'v' => {
                    w.variant("i");
                    w.i32(3);
                }
                _ => {}
            }
        }
        let frame = w.finish().unwrap();
        super::atspi(&frame);
    }
}

/// A fixed sweep of generated inputs (xorshift from a fixed seed), so a
/// regression in the server's answers is caught by `cargo test` without
/// nightly or `cargo-fuzz`.
#[test]
fn a_fixed_sweep_of_generated_inputs_runs_cleanly() {
    let mut state = 0x9e37_79b9_7f4a_7c15_u64;
    let mut next = move || {
        state ^= state << 13;
        state ^= state >> 7;
        state ^= state << 17;
        state
    };
    let mut data = Vec::new();
    for _ in 0..2000 {
        data.clear();
        let len = (next() % 2048) as usize;
        data.extend((0..len).map(|_| next() as u8));
        super::atspi(&data);
    }
}
