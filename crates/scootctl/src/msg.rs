//! `scoot msg`: one request, one reply, for scripts and agents.

use std::error::Error;
use std::io::ErrorKind;
use std::os::unix::net::UnixStream;
use std::path::Path;
use std::time::{Duration, Instant};

use scoot_ipc::{Action, Client, EventKind, Request, Response, socket_path};

use crate::{binds, output};

#[cfg(test)]
mod tests;

/// How long `lock --wait` waits for the session to lock. scootlock locks
/// in well under a second; a locker that has not locked by now will not.
pub const LOCK_WAIT: Duration = Duration::from_secs(10);

/// One request, one reply: sends `request` over the IPC socket and prints
/// the reply. `out` names where a screenshot's PNG goes (`None` means
/// stdout); `json` renders a `binds` reply as raw JSON for agents rather
/// than the human table (every other reply already prints as JSON).
pub fn run(request: &Request, out: Option<&Path>, json: bool) -> Result<(), Box<dyn Error>> {
    let mut client = Client::connect_default()?;
    // A subscription is not one request and one reply: after the
    // `Subscribed` answer the connection carries events until the session
    // ends (or drops the subscription), so this loops reading them rather
    // than returning after the first reply.
    if matches!(request, Request::Subscribe { .. }) {
        return subscribe(&mut client, request);
    }
    let response = client.request(request)?;
    // A heads-up on stderr only: every non-error response's JSON still goes
    // to stdout the same way (see the catch-all arm), so
    // `scoot msg key ... | jq .` keeps working. If stderr is closed, the
    // reply below still goes out.
    if let Response::Warning { message } = &response {
        output::warn(format_args!("warning: {message}"));
    }
    match response {
        Response::Screenshot(shot) => {
            match out {
                Some(path) => {
                    std::fs::write(path, &shot.png)?;
                    // A closed stdout is a quiet success, not an error (see
                    // `output`): `scoot msg screenshot | head -c0` exits 0.
                    output::print_line(&format!(
                        "{}x{}, {} bytes -> {}",
                        shot.width,
                        shot.height,
                        shot.png.len(),
                        path.display()
                    ))?;
                }
                // Straight to stdout, so `scoot msg screenshot > shot.png` works.
                None => output::write_bytes(&shot.png)?,
            }
            Ok(())
        }
        Response::Error { message } => Err(message.into()),
        Response::Binds { bindings, skipped } if !json => {
            output::print_line(&binds::format_binds(&bindings, &skipped))?;
            Ok(())
        }
        other => {
            output::print_line(&serde_json::to_string_pretty(&other)?)?;
            Ok(())
        }
    }
}

/// Streams a subscription: prints the `Subscribed` answer, then one compact
/// JSON object per line per event, until the server closes the connection.
///
/// One object per line is the scriptable shape: `scoot msg subscribe | jq`
/// stays a line protocol, and a `notify-send` wiring reads one line per
/// plug event. Exits 0 at a clean end of stream -- the session ended, or
/// the server dropped this subscription for not reading -- so re-run to
/// resubscribe (a supervisor's restart loop does that).
fn subscribe(client: &mut Client, request: &Request) -> Result<(), Box<dyn Error>> {
    let response = client.request(request)?;
    match &response {
        Response::Error { message } => return Err(message.clone().into()),
        Response::Subscribed { .. } => {}
        other => {
            return Err(format!("expected a subscription answer, got {other:?}").into());
        }
    }
    output::print_line(&serde_json::to_string(&response)?)?;
    loop {
        match client.next_message()? {
            Some(event) => output::print_line(&serde_json::to_string(&event)?)?,
            // A closed stdout is a quiet success, not an error (see
            // `output`): `scoot msg subscribe | head -1` exits 0.
            None => return Ok(()),
        }
    }
}

/// `scoot msg lock --wait`: runs the `lock` action and returns once the
/// session is locked (or already was), printing the `locked` reply, so an
/// agent's next step can rely on the lock.
///
/// Client-side, over requests every scoot since protocol 8 answers: a
/// `lock` subscription on one connection, then the action and the `locked`
/// probe on another. Subscribing first makes it race-free: a lock accepted
/// after the subscription arrives as an event, one accepted before it shows
/// in the probe. The compositor reports `locked` the moment it accepts a
/// lock, which is when it stops drawing anything but the lock screen and
/// routes input only there.
///
/// Errors when the action is refused (a command that did not start answers
/// at once), or when the session has not locked within [`LOCK_WAIT`]: a
/// locker that exits without locking must not hang the caller.
pub fn lock_and_wait() -> Result<(), Box<dyn Error>> {
    let path = socket_path().ok_or("neither SCOOT_SOCKET nor XDG_RUNTIME_DIR is set")?;
    lock_and_wait_at(&path, LOCK_WAIT)
}

/// [`lock_and_wait`] against the socket at `path`, waiting at most `wait`.
fn lock_and_wait_at(path: &Path, wait: Duration) -> Result<(), Box<dyn Error>> {
    let stream = UnixStream::connect(path)?;
    let mut events = Client::from_stream(stream.try_clone()?)?;
    match events.request(&Request::Subscribe {
        events: vec![EventKind::Lock],
    })? {
        Response::Subscribed { .. } => {}
        Response::Error { message } => return Err(message.into()),
        other => return Err(format!("expected a subscription answer, got {other:?}").into()),
    }
    let mut client = Client::connect(path)?;
    if let Response::Error { message } = client.request(&Request::Action(Action::Lock))? {
        return Err(message.into());
    }
    match client.request(&Request::Locked)? {
        Response::Locked { locked: true } => return print_locked(),
        Response::Locked { locked: false } => {}
        Response::Error { message } => return Err(message.into()),
        other => return Err(format!("expected a lock state, got {other:?}").into()),
    }
    let deadline = Instant::now() + wait;
    loop {
        let left = deadline.saturating_duration_since(Instant::now());
        if left.is_zero() {
            return Err(lock_timed_out(wait));
        }
        stream.set_read_timeout(Some(left))?;
        match events.next_message() {
            Ok(Some(Response::LockChanged { locked: true })) => return print_locked(),
            Ok(Some(_)) => {}
            Ok(None) => {
                return Err(
                    "the compositor closed the connection before the session locked".into(),
                );
            }
            Err(error) if matches!(error.kind(), ErrorKind::WouldBlock | ErrorKind::TimedOut) => {
                return Err(lock_timed_out(wait));
            }
            Err(error) => return Err(error.into()),
        }
    }
}

/// The `--wait` success line: the `locked` reply the probe would give now.
fn print_locked() -> Result<(), Box<dyn Error>> {
    output::print_line(&serde_json::to_string_pretty(&Response::Locked {
        locked: true,
    })?)?;
    Ok(())
}

fn lock_timed_out(wait: Duration) -> Box<dyn Error> {
    format!(
        "the session did not lock within {} ms: the lock command may have exited \
         without locking (the compositor log names what it ran)",
        wait.as_millis()
    )
    .into()
}
