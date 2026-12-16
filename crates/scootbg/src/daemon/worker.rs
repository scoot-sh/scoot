//! The thread that decodes and scales, so a slow or huge image never
//! stalls the Wayland loop (frame handling, the other outputs, the control
//! socket).
//!
//! **One job at a time, one thread per job.** A thread is started for a
//! job and ends with it, so an idle daemon has one thread, and each job's
//! heap is returned as it finishes (the large-block allocator,
//! https://linear.app/yackey-labs/issue/YAC-1095 §6b). A thread costs tens of microseconds to
//! start, against hundreds of milliseconds of decoding.
//!
//! **Waking the loop without `unsafe`.** The thread sends its result down a
//! channel, then writes to an `eventfd` the loop polls (`rustix`, raw
//! syscalls). The loop reads the eventfd (resetting it) and takes the
//! result. With no job running, nothing can make the eventfd readable, so
//! it costs an idle daemon no wakeups.
//!
//! **A panic cannot hang the loop.** The release profile aborts on panic
//! (which is why every size is checked before the scaler, `image::scale`);
//! in a build that unwinds, the thread's guard still sends a result as it
//! unwinds, so the job is not waited for forever.

use std::io;
use std::os::fd::{AsFd, BorrowedFd, OwnedFd};
use std::path::Path;
use std::sync::Arc;
use std::sync::mpsc::{Receiver, Sender, channel};

use rustix::event::{EventfdFlags, eventfd};
use rustix::io::Errno;
use scootbg_mem::ShmBuffer;

use crate::aspect::Candidates;
use crate::backdrop::{self, Small};
use crate::image::DECODE_STACK;
use crate::image::animated::{Animated, Checked, decode_checked};
use crate::image::decode::{DecodeError, Decoded, decode_file};
use crate::image::render::render_each;
use crate::jobs::Target;
use crate::lockblur::blurred_png;
use crate::print::warn;
use crate::transition::field::Light;
use crate::wallpaper::Image;

#[cfg(test)]
mod aspect_tests;
#[cfg(test)]
mod tests;

/// What became of one buffer size (pixels), for every target of that size:
/// its buffer, shared by all of them, or why not (for stderr).
pub type Rendered = ((u32, u32), Result<Drawn, String>);

/// One drawn size: the buffer, the lock screen's blurred picture of it
/// (`crate::lockblur`), the frosted backdrop's small copy of it
/// (`crate::backdrop`), and its light at transition-field resolution
/// (`crate::transition::field::Light`), so a transition into it never
/// reads the full buffer on the loop; each when it could be made. One that
/// could not leaves the wallpaper unaffected: the lock screen shows its
/// own background on that output instead, the shell apps keep their flat
/// fill, and a transition reads the picture as flat.
pub struct Drawn {
    pub buffer: ShmBuffer,
    pub lock: Option<Box<[u8]>>,
    pub backdrop: Option<Small>,
    pub light: Option<Light>,
}

/// A finished job: every target drawn (or not), or the image unusable.
pub type Done = Result<Vec<Rendered>, JobError>;

#[derive(Debug)]
pub enum JobError {
    Decode(DecodeError),
    /// A download failed (`crate::fetch`): said once, naming the URL.
    Fetch(crate::fetch::FetchError),
    /// The thread ended without a result (a panic, in a build that
    /// unwinds).
    Lost,
    /// No thread could be started.
    Spawn(io::Error),
}

impl std::fmt::Display for JobError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Decode(error) => write!(f, "{error}"),
            Self::Fetch(error) => write!(f, "{error}"),
            Self::Lost => write!(f, "the decoding thread failed"),
            Self::Spawn(error) => write!(f, "cannot start a decoding thread: {error}"),
        }
    }
}

impl JobError {
    /// Whether the job's download failed (said once per job, not once per
    /// output: `daemon::images`).
    pub fn is_fetch(&self) -> bool {
        matches!(self, Self::Fetch(_))
    }
}

/// A thread starter: std's in the daemon, a failing one in tests.
pub type Spawn = fn(Box<dyn FnOnce() + Send>) -> io::Result<()>;

/// Starts `job` on a named thread, which ends with it. Its stack is
/// [`DECODE_STACK`], set rather than left to std (whose default
/// `RUST_MIN_STACK` could change), so the fuzz target runs on the same.
fn spawn_thread(job: Box<dyn FnOnce() + Send>) -> io::Result<()> {
    std::thread::Builder::new()
        .name("scootbg-decode".into())
        .stack_size(DECODE_STACK)
        .spawn(job)
        .map(|handle| {
            // A test waits on its own thread, not on every thread of that
            // name in a process its neighbours share.
            #[cfg(test)]
            tests::LAST_THREAD.with(|last| *last.borrow_mut() = Some(handle));
            #[cfg(not(test))]
            drop(handle);
        })
}

/// A result, and the ticket of the job it belongs to.
type Message = (u64, Done);

pub struct Worker {
    /// Readable once a result is waiting, or a signal asked for a stop.
    wake: Arc<OwnedFd>,
    results: Sender<Message>,
    inbox: Receiver<Message>,
    spawn: Spawn,
    /// The last job's ticket; each start takes a new one, never reused.
    ticket: u64,
    /// The ticket of the job whose result is awaited, while one is.
    awaited: Option<u64>,
}

impl Worker {
    pub fn new() -> io::Result<Self> {
        Self::with_spawn(spawn_thread)
    }

    pub fn with_spawn(spawn: Spawn) -> io::Result<Self> {
        let wake = eventfd(0, EventfdFlags::CLOEXEC | EventfdFlags::NONBLOCK)?;
        let (results, inbox) = channel();
        Ok(Self {
            wake: Arc::new(wake),
            results,
            inbox,
            spawn,
            ticket: 0,
            awaited: None,
        })
    }

    #[cfg(test)]
    pub fn set_spawn(&mut self, spawn: Spawn) {
        self.spawn = spawn;
    }

    /// The fd to poll for readability.
    pub fn fd(&self) -> BorrowedFd<'_> {
        self.wake.as_fd()
    }

    /// The same fd, to keep: a stop by signal wakes the loop through it
    /// (`scootbg_mem::stop`), so the poll set needs no slot more.
    pub fn waker(&self) -> Arc<OwnedFd> {
        Arc::clone(&self.wake)
    }

    /// Starts a thread decoding `image` and drawing it for `targets`.
    ///
    /// A thread that cannot be started sends nothing: its error is this
    /// return value, the one place it is reported. (The guard that
    /// reports a thread that died is made inside the thread, so a spawn
    /// that never ran cannot leave a result behind.)
    ///
    /// Under parallel load thread creation can fail with EAGAIN (out of
    /// threads, not out of memory): retried a few times with a short
    /// sleep, so a momentary spike does not fail the `set`. Anything else,
    /// or EAGAIN that persists, is returned for the reply.
    ///
    /// `aspects` are the image's files by aspect (`crate::aspect`), when
    /// the applied section owns it: each size draws the nearest ([`work`]).
    pub fn start(
        &mut self,
        image: Arc<Image>,
        targets: Vec<Target>,
        aspects: Option<Arc<Candidates>>,
    ) -> Result<(), JobError> {
        // 2^64 jobs cannot happen; wrapping keeps it panic-free.
        self.ticket = self.ticket.wrapping_add(1);
        let ticket = self.ticket;
        // EAGAIN consumes the boxed job (it moved into the failed spawn),
        // so each attempt rebuilds it from clones: the image is shared
        // either way, and the targets are small.
        for attempt in 0..5 {
            let results = self.results.clone();
            let wake = Arc::clone(&self.wake);
            let image = Arc::clone(&image);
            let targets = targets.clone();
            let aspects = aspects.clone();
            let job = Box::new(move || {
                let mut guard = Guard {
                    ticket,
                    results,
                    wake,
                    sent: false,
                };
                let done = work(&image, &targets, aspects.as_deref());
                // The source and every buffer not handed over are gone by
                // here; what is sent is what the outputs keep.
                guard.send(done);
            });
            match (self.spawn)(job) {
                Ok(()) => {
                    self.awaited = Some(ticket);
                    return Ok(());
                }
                Err(error)
                    if error.raw_os_error() == Some(11) // EAGAIN on Linux
                        && attempt < 4 =>
                {
                    std::thread::sleep(std::time::Duration::from_millis(10));
                }
                Err(error) => {
                    self.awaited = None;
                    return Err(JobError::Spawn(error));
                }
            }
        }
        unreachable!("the loop returns on every path");
    }

    /// The awaited job's result, if it has come. Resets the eventfd.
    /// Anything else in the channel (which should never be there) is
    /// discarded rather than taken for the awaited job's result.
    pub fn take(&mut self) -> Option<Done> {
        let mut counter = [0; 8];
        match rustix::io::read(&*self.wake, &mut counter) {
            Ok(_) | Err(Errno::AGAIN) | Err(Errno::INTR) => {}
            // An eventfd read cannot fail otherwise; the channel below is
            // the truth either way.
            Err(_) => {}
        }
        // Empty (nothing finished) or disconnected (cannot be: this holds
        // a sender) alike: nothing to land.
        while let Ok((ticket, done)) = self.inbox.try_recv() {
            if Some(ticket) == self.awaited {
                self.awaited = None;
                return Some(done);
            }
        }
        None
    }

    #[cfg(test)]
    pub fn inject(&self, ticket: u64, done: Done) {
        let _ = self.results.send((ticket, done));
        let _ = rustix::io::write(&*self.wake, &1_u64.to_ne_bytes());
    }
}

/// Sends the job's result exactly once: when asked, or when the thread
/// unwinds without having sent it.
struct Guard {
    ticket: u64,
    results: Sender<Message>,
    wake: Arc<OwnedFd>,
    sent: bool,
}

impl Guard {
    fn send(&mut self, done: Done) {
        self.sent = true;
        // The receiver lives as long as the daemon's loop; if it is gone,
        // so is anyone to tell.
        let _ = self.results.send((self.ticket, done));
        // Adds 1 to the eventfd's counter: the loop wakes. A failure
        // (the counter at its maximum, which a pending read resets long
        // before) leaves the loop to find the result on its next wakeup.
        let _ = rustix::io::write(&*self.wake, &1_u64.to_ne_bytes());
    }
}

impl Drop for Guard {
    fn drop(&mut self) {
        if !self.sent {
            self.send(Err(JobError::Lost));
        }
    }
}

/// Decodes the image once and draws it once per distinct size among the
/// targets: outputs of one size share that buffer (`daemon::images`
/// offers it to each). A download is fetched first, on this thread (off
/// the loop); the decoded source is handed to the last size's draw by
/// value, so it is dropped before that buffer is allocated.
///
/// An animated image with animation checks on goes through
/// [`decode_checked`] first: one open for the check and the draw, past
/// the frame/byte caps the job fails with a refusal naming `--no-animate`,
/// within them its first frame is drawn (frame-by-frame playback is a
/// follow-up). With `--no-animate` (`animate` false) it decodes the
/// static way, first frame only, with no animation caps. Either way what
/// shows is a still, with zero wakeups.
///
/// **Aspects.** With `aspects` (the image's files by aspect, a file image
/// only), each size draws the file nearest its shape ([`Candidates::pick`]),
/// each file decoded once, one at a time. An aspect file that cannot be
/// drawn (missing, not an image, corrupt) is said on stderr and its sizes
/// draw the image itself instead: never an error. The image itself is
/// decoded only for the sizes that need it, or, with no targets at all, to
/// check it can be shown, as without aspects.
pub fn work(image: &Image, targets: &[Target], aspects: Option<&Candidates>) -> Done {
    let mut sizes: Vec<(u32, u32)> = Vec::with_capacity(targets.len());
    for target in targets {
        if !sizes.contains(&target.dims) {
            sizes.push(target.dims);
        }
    }
    let path;
    let file = match &image.fetch {
        None => Path::new(&image.path),
        Some(fetch) => {
            path = crate::fetch::ensure_cached(fetch).map_err(JobError::Fetch)?;
            path.as_path()
        }
    };
    let Some(aspects) = aspects.filter(|_| image.fetch.is_none()) else {
        return draw(file, image, &sizes);
    };
    let mut out = Vec::with_capacity(sizes.len());
    let mut own: Vec<(u32, u32)> = Vec::new();
    for index in 1..aspects.len() {
        let group: Vec<(u32, u32)> = sizes
            .iter()
            .copied()
            .filter(|&dims| aspects.pick(dims) == index)
            .collect();
        if group.is_empty() {
            continue;
        }
        let other = aspects.file(index);
        match draw(Path::new(other), image, &group) {
            Ok(drawn) => out.extend(drawn),
            Err(error) => {
                warn(format_args!(
                    "scootbg: the wallpaper's aspect file {other:?} cannot be shown ({error}); \
                     showing {:?} there instead",
                    image.path
                ));
                own.extend(group);
            }
        }
    }
    own.extend(
        sizes
            .iter()
            .copied()
            .filter(|&dims| aspects.pick(dims) == 0),
    );
    if !own.is_empty() || sizes.is_empty() {
        out.extend(draw(file, image, &own)?);
    }
    Ok(out)
}

/// Decodes `file` with `image`'s look and checks, and draws it at each of
/// `sizes` (distinct): the decoded source goes to the last size's draw.
fn draw(file: &Path, image: &Image, sizes: &[(u32, u32)]) -> Done {
    let decoded = if image.animate {
        match decode_checked(file, image.look.fill).map_err(JobError::Decode)? {
            Checked::Animated(animated) => first_frame(animated)?,
            Checked::Static(decoded) => decoded,
        }
    } else {
        decode_file(file, image.look.fill).map_err(JobError::Decode)?
    };
    let mut out = Vec::with_capacity(sizes.len());
    render_each(decoded, image.look, sizes, |dims, drawn| {
        let drawn = drawn
            .map(|buffer| {
                let lock = lock_picture(&buffer, dims);
                let backdrop = backdrop_picture(&buffer, dims);
                let light = light(&buffer, dims);
                Drawn {
                    buffer,
                    lock,
                    backdrop,
                    light,
                }
            })
            .map_err(|error| error.to_string());
        out.push((dims, drawn));
    });
    Ok(out)
}

/// The lock screen's blurred picture of a drawn buffer, on this thread
/// and once per size. Said on stderr, once per job and size, if it cannot
/// be made.
fn lock_picture(buffer: &ShmBuffer, dims: (u32, u32)) -> Option<Box<[u8]>> {
    let geometry = buffer.geometry();
    // Positive `i32`s (`Geometry` validated them): lossless.
    let stride = usize::try_from(geometry.stride).ok()?;
    match blurred_png(buffer.pixels(), dims.0, dims.1, stride) {
        Ok(png) => Some(png.into_boxed_slice()),
        Err(error) => {
            warn(format_args!(
                "scootbg: no lock screen picture at {}x{}: {error}",
                dims.0, dims.1
            ));
            None
        }
    }
}

/// A drawn buffer's light for transitions: one byte per field cell
/// (32,400 B at 1080p), on this thread and once per size.
fn light(buffer: &ShmBuffer, dims: (u32, u32)) -> Option<Light> {
    let stride = usize::try_from(buffer.geometry().stride).ok()?;
    Light::of_xrgb(buffer.pixels(), dims, stride)
}

/// The frosted backdrop's small copy of a drawn buffer, on this thread and
/// once per size, like [`lock_picture`]. Said on stderr if it cannot be
/// made.
fn backdrop_picture(buffer: &ShmBuffer, dims: (u32, u32)) -> Option<Small> {
    let stride = usize::try_from(buffer.geometry().stride).ok()?;
    match backdrop::small(buffer.pixels(), dims.0, dims.1, stride) {
        Ok(small) => Some(small),
        Err(error) => {
            warn(format_args!(
                "scootbg: no frosted backdrop at {}x{}: {error}",
                dims.0, dims.1
            ));
            None
        }
    }
}

/// The still an animation shows: its first, composited frame. The full
/// decode never returns an empty animation, so this is unreachable in
/// practice; a corrupt one fails the job rather than drawing nothing.
fn first_frame(animated: Animated) -> Result<Decoded, JobError> {
    let mut frames = animated.frames.into_iter();
    match frames.next() {
        Some(frame) => Ok(Decoded {
            rgb: frame.rgb,
            width: animated.width,
            height: animated.height,
            orientation: animated.orientation,
        }),
        None => Err(JobError::Decode(DecodeError::Corrupt(
            "the animation holds no frames".into(),
        ))),
    }
}
