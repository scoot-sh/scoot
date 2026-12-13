//! Any bytes as dmenu stdin: splitting answers bounded lines, and
//! drawing each one (tabs expanded) stays inside the line cap, never a
//! panic, whatever the input. The checks are `fuzz::dmenu` below.

#![no_main]

use libfuzzer_sys::fuzz_target;

#[path = "../../src/dmenu/lines.rs"]
mod lines;
#[path = "../../src/dmenu/tabs.rs"]
mod tabs;

mod fuzz {
    use super::{lines, tabs};

    pub fn dmenu(data: &[u8]) -> Option<()> {
        // The read caps at MAX_BYTES before splitting, so the split
        // sees at most that: mirror the cap here.
        let capped = if data.len() > lines::MAX_BYTES {
            &data[..lines::MAX_BYTES]
        } else {
            data
        };
        let split = lines::split_input(capped);
        // Bounds the panel relies on: re-derive them here so a drift
        // that breaks them fails the fuzzer, not the launcher.
        assert!(split.len() <= lines::MAX_LINES);
        let mut drawn = String::new();
        for line in &split {
            assert!(line.len() <= lines::MAX_LINE_BYTES);
            // The drawn copy: no tab left, inside the cap, and every
            // highlight edge maps onto one of its character boundaries.
            tabs::expand_into(line, lines::MAX_LINE_BYTES, &mut drawn);
            assert!(drawn.len() <= lines::MAX_LINE_BYTES);
            assert!(!drawn.contains('\t'));
            for at in [0, line.len() / 3, line.len() / 2, line.len()] {
                let mapped = tabs::display_offset(line, at, lines::MAX_LINE_BYTES);
                assert!(mapped <= drawn.len() && drawn.is_char_boundary(mapped));
            }
        }
        Some(())
    }
}

fuzz_target!(|data: &[u8]| {
    fuzz::dmenu(data);
});
