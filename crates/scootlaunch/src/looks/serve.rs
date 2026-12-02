//! Serving the picker's socket: each connection is one request line and
//! one reply line (or, for `watch`, a stream until the picker closes). A
//! peer gets [`PEER_TIMEOUT`] to send its line and take its reply: a stuck
//! peer costs the loop that long at most, never a wedge.

use std::io::{Read as _, Write as _};
use std::os::unix::net::UnixStream;
use std::time::Duration;

use super::app::{App, Exit};
use super::ipc::{self, Request};

/// How long a peer has to send its request and take its reply.
const PEER_TIMEOUT: Duration = Duration::from_millis(200);

/// Answers every pending connection.
pub fn serve(app: &mut App) {
    loop {
        let Some(stream) = app.claim.as_ref().and_then(|claim| claim.accept()) else {
            return;
        };
        let _ = stream.set_nonblocking(false);
        let _ = stream.set_read_timeout(Some(PEER_TIMEOUT));
        let _ = stream.set_write_timeout(Some(PEER_TIMEOUT));
        let reply = match read_line(&stream) {
            Some(line) => match ipc::parse(&line) {
                Ok(request) => act(app, request, &stream),
                Err(error) => Some(ipc::error_line(&error)),
            },
            None => Some(ipc::error_line("no request line")),
        };
        if let Some(reply) = reply {
            let mut stream = &stream;
            let _ = stream.write_all(reply.as_bytes());
        }
    }
}

/// One line of at most [`ipc::LINE_MAX`] bytes, without its newline.
fn read_line(stream: &UnixStream) -> Option<String> {
    let mut bytes = Vec::with_capacity(64);
    let mut buf = [0u8; 256];
    let mut stream = stream;
    while bytes.len() <= ipc::LINE_MAX {
        match stream.read(&mut buf) {
            Ok(0) => break,
            Ok(n) => {
                bytes.extend_from_slice(&buf[..n]);
                if let Some(end) = bytes.iter().position(|b| *b == b'\n') {
                    bytes.truncate(end);
                    return String::from_utf8(bytes).ok();
                }
            }
            Err(_) => break,
        }
    }
    if bytes.is_empty() || bytes.len() > ipc::LINE_MAX {
        return None;
    }
    String::from_utf8(bytes).ok()
}

/// Carries out `request`; the reply line, or `None` when the stream was
/// kept to watch.
fn act(app: &mut App, request: Request, stream: &UnixStream) -> Option<String> {
    let model = &mut app.model;
    let moved = match request {
        Request::State => false,
        Request::Focus(name) => match model.focus_look(&name) {
            Ok(()) => true,
            Err(error) => return Some(ipc::error_line(&error)),
        },
        Request::Wallpaper(from) => match model.focus_wallpaper(&from) {
            Ok(()) => true,
            Err(error) => return Some(ipc::error_line(&error)),
        },
        Request::Query(text) => {
            model.set_query(&text);
            true
        }
        Request::Move(dx, dy) => {
            if dx != 0 {
                model.move_look(dx);
            } else {
                model.move_wall(dy);
            }
            true
        }
        Request::Keep => {
            if model.choice().is_none() {
                return Some(ipc::error_line("no look is focused"));
            }
            app.exit = Some(Exit::Keep);
            false
        }
        Request::Cancel => {
            app.exit = Some(Exit::Cancel);
            false
        }
        Request::Watch => {
            if app.watchers.len() >= super::app::WATCHERS_MAX {
                return Some(ipc::error_line("too many watchers"));
            }
            let line = ipc::view_line(&app.view());
            let mut out = stream;
            if out.write_all(line.as_bytes()).is_err() {
                return None;
            }
            if let Ok(kept) = stream.try_clone() {
                let _ = kept.set_nonblocking(true);
                app.watchers.push(kept);
            }
            return None;
        }
    };
    if moved {
        app.focus_moved();
    }
    Some(ipc::view_line(&app.view()))
}

/// Sends the state to every watcher when it changed; a watcher that
/// cannot take a line (gone, or its buffer full) is dropped.
pub fn notify(app: &mut App) {
    if !app.watch_dirty || app.watchers.is_empty() {
        app.watch_dirty = false;
        return;
    }
    app.watch_dirty = false;
    let line = ipc::view_line(&app.view());
    app.watchers.retain(|watcher| {
        let mut watcher = watcher;
        watcher.write_all(line.as_bytes()).is_ok()
    });
}

/// The last line to every watcher.
pub fn closed(app: &mut App, kept: Option<&ipc::ChoiceView>) {
    let line = ipc::closed_line(kept);
    for watcher in app.watchers.drain(..) {
        let _ = watcher.set_nonblocking(false);
        let _ = watcher.set_write_timeout(Some(PEER_TIMEOUT));
        let mut watcher = &watcher;
        let _ = watcher.write_all(line.as_bytes());
    }
}
