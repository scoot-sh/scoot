//! Any bytes as the controls a login or lock screen shows and a screen
//! reader's calls on the accessibility bus: every call is answered or
//! refused without a panic, and every answer reads as the signature it
//! claims. The check is `fuzz::atspi` (scoot-dbus's `src/atspi/fuzz.rs`).

#![no_main]

include!("atspi_common.rs");

libfuzzer_sys::fuzz_target!(|data: &[u8]| {
    atspi_fuzz::atspi(data);
});
