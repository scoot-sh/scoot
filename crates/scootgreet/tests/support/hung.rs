//! A bus that hangs: it takes every connection and never says a word.
//! What a screen must never wait on.

use super::desk::Desk;

/// A bus that takes every connection and never says a word, until
/// dropped.
pub struct Hung {
    path: std::path::PathBuf,
    stop: std::sync::Arc<std::sync::atomic::AtomicBool>,
    thread: Option<std::thread::JoinHandle<()>>,
}

impl Hung {
    pub fn start(tag: &str) -> Self {
        use std::sync::atomic::Ordering;
        let dir = std::env::temp_dir().join(format!("scootgreet-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("bus");
        let listener = std::os::unix::net::UnixListener::bind(&path).unwrap();
        listener.set_nonblocking(true).unwrap();
        let stop = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
        let thread = {
            let stop = std::sync::Arc::clone(&stop);
            std::thread::spawn(move || {
                let mut held = Vec::new();
                while !stop.load(Ordering::Relaxed) {
                    if let Ok((stream, _)) = listener.accept() {
                        held.push(stream);
                    }
                    std::thread::sleep(std::time::Duration::from_millis(5));
                }
            })
        };
        Self {
            path,
            stop,
            thread: Some(thread),
        }
    }

    pub fn address(&self) -> String {
        format!("unix:path={}", self.path.display())
    }
}

impl Drop for Hung {
    fn drop(&mut self) {
        self.stop.store(true, std::sync::atomic::Ordering::Relaxed);
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
        if let Some(dir) = self.path.parent() {
            let _ = std::fs::remove_dir_all(dir);
        }
    }
}

/// How long a name typed right after the first frame takes to reach
/// greetd: a bus set up by blocking held it two seconds.
pub fn name_reaches_greetd(desk: &Desk) -> std::time::Duration {
    let started = std::time::Instant::now();
    desk.sign_in_as("alice");
    started.elapsed()
}

/// The longest a typed name may take to reach greetd here: a screen
/// that answers keys at once takes milliseconds, and a set-up that
/// blocks two seconds.
pub const PROMPT: std::time::Duration = std::time::Duration::from_millis(1200);
