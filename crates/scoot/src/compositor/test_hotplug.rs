//! Plugging outputs in and out of a `--headless` session from another
//! process's test: debug builds only.
//!
//! The client suites (scootlock's above all) run against the real `scoot`
//! binary, and a headless output otherwise never changes after startup, so
//! a client's hotplug path had no way to be driven end to end. When
//! [`ENV`] names a FIFO, this reads it: each `+` adds an output the size of
//! `--width`/`--height` (named `hotplug-N`) through [`headless::add_output`],
//! the path `--tty` hotplug takes; each `-` removes the newest output
//! through [`State::remove_output`] (which keeps the last one). Other bytes
//! are ignored with a warning.
//!
//! Compiled out of release builds (`cfg(debug_assertions)` at the module
//! declaration), unset by default, never reachable from the IPC socket, and
//! only for `--headless` (the caller skips `--tty` and `--nested`). The
//! variable is removed from the environment before any child is spawned.
//!
//! [`headless::add_output`]: super::headless::add_output

use std::error::Error;
use std::fs::File;
use std::io::{ErrorKind, Read};
use std::os::unix::fs::{FileTypeExt, OpenOptionsExt};

use smithay::reexports::calloop::generic::Generic;
use smithay::reexports::calloop::{EventLoop, Interest, Mode, PostAction};

use super::State;
use super::headless;

/// The FIFO's path. Read once at startup.
pub const ENV: &str = "SCOOT_TEST_HOTPLUG";

/// Opens the FIFO [`ENV`] names, if any, and starts reading it. A path that
/// is not a FIFO is an error: this is a test's request, and a typo must
/// fail the test loudly rather than leave a session that never hotplugs.
pub fn init(
    event_loop: &mut EventLoop<'static, State>,
    width: i32,
    height: i32,
) -> Result<(), Box<dyn Error>> {
    let Some(path) = std::env::var_os(ENV) else {
        return Ok(());
    };
    // Read and write, so the FIFO never reads as end-of-file while no test
    // holds it open (a read-only end would wake the loop forever).
    let fifo = std::fs::OpenOptions::new()
        .read(true)
        .write(true)
        .custom_flags(libc::O_NONBLOCK)
        .open(&path)
        .map_err(|error| format!("{ENV}: cannot open {}: {error}", path.to_string_lossy()))?;
    if !fifo.metadata()?.file_type().is_fifo() {
        return Err(format!("{ENV}: {} is not a FIFO", path.to_string_lossy()).into());
    }
    tracing::warn!(
        path = %path.to_string_lossy(),
        "test hotplug control open: `+` adds an output, `-` removes the newest"
    );
    let mut added = 0u32;
    event_loop.handle().insert_source(
        Generic::new(fifo, Interest::READ, Mode::Level),
        move |_, fifo, state: &mut State| {
            let mut buffer = [0u8; 64];
            loop {
                // `&File` reads, so no mutable access to the source is needed.
                let mut reader: &File = fifo.as_ref();
                let read = match reader.read(&mut buffer) {
                    Ok(0) => break,
                    Ok(read) => read,
                    Err(error) if error.kind() == ErrorKind::WouldBlock => break,
                    Err(error) if error.kind() == ErrorKind::Interrupted => continue,
                    Err(error) => {
                        tracing::warn!(%error, "test hotplug control: read failed; closing it");
                        return Ok(PostAction::Remove);
                    }
                };
                for byte in &buffer[..read] {
                    apply(state, *byte, &mut added, width, height);
                }
            }
            Ok(PostAction::Continue)
        },
    )?;
    Ok(())
}

/// One control byte.
fn apply(state: &mut State, byte: u8, added: &mut u32, width: i32, height: i32) {
    match byte {
        b'+' => {
            *added += 1;
            let name = format!("hotplug-{added}");
            if let Err(error) = headless::add_output(state, &name, width, height) {
                tracing::warn!(%error, name, "test hotplug control: could not add an output");
            }
        }
        b'-' => {
            let newest = state.outputs.iter_with_ids().map(|(id, _)| id).max();
            if let Some(id) = newest {
                state.remove_output(id);
            }
        }
        b'\n' | b' ' => {}
        other => tracing::warn!(byte = other, "test hotplug control: unknown byte ignored"),
    }
}
