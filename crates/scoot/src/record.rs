//! `scoot record`: a screen recorder for one output, as a constant 60 fps
//! stream of PPM images on stdout.
//!
//! Made for recording a headless session (the promo clips), where `grim` in
//! a loop managed about 20 frames a second: each run connected, created a
//! capture session and a buffer, took one frame and tore it all down. This
//! holds one `ext-image-copy-capture-v1` session and two `wl_shm` buffers
//! for its whole life. As soon as a frame is ready it asks for the next one
//! into the other buffer, then converts the ready one while the compositor
//! draws.
//!
//! The output is timed by the compositor's clock, not by how fast frames
//! arrive: each frame carries its `presentation_time`, and [`slots`] decides
//! which 1/60 s slot of the recording it fills. A screen that is not
//! changing sends no frames, and its last frame is repeated for each slot
//! that passes. A recording therefore plays back at the speed it happened
//! however busy the machine was. A slow machine shows as repeated frames,
//! counted on stderr at the end, never as a clip that runs fast or slow.
//! Under `--headless` the compositor draws on an exact 60 Hz grid and stamps
//! frames with it (`compositor::frame_grid`), so a moving screen gives one
//! fresh frame per slot.
//!
//! The pointer is not drawn, as with `grim` by default. It stops on SIGINT
//! or SIGTERM, or when its reader closes the pipe, and exits 0 in each case.

mod ppm;
mod slots;
#[cfg(test)]
mod tests;
mod writer;

use std::io::Write;
use std::os::fd::{AsFd, AsRawFd};
use std::os::unix::fs::FileExt;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use wayland_client::globals::{GlobalListContents, registry_queue_init};
use wayland_client::protocol::{wl_buffer, wl_output, wl_registry, wl_shm, wl_shm_pool};
use wayland_client::{Connection, Dispatch, EventQueue, QueueHandle, WEnum};
use wayland_protocols::ext::image_capture_source::v1::client::{
    ext_image_capture_source_v1, ext_output_image_capture_source_manager_v1 as sources,
};
use wayland_protocols::ext::image_copy_capture::v1::client::{
    ext_image_copy_capture_frame_v1 as frame, ext_image_copy_capture_manager_v1 as manager,
    ext_image_copy_capture_session_v1 as session,
};

use slots::Slots;
use writer::Writer;

/// How long one wait for events may last with no frame held yet, so a
/// signal is noticed even on a screen that never sends a frame.
const IDLE_POLL: Duration = Duration::from_millis(100);

const RESIZED: &str = "the output changed size; recording stopped";

/// Set by the SIGINT/SIGTERM handler; read by the loop between waits.
static STOP: AtomicBool = AtomicBool::new(false);

extern "C" fn request_stop(_: libc::c_int) {
    note_stop_signal(&STOP, wake_blocked_writes);
}

/// What a stop signal does: raise `stop`, and arm the wake-up timer then
/// and there. Arming it here, not when the writer next checks `stop`,
/// closes the race where the signal lands between that check and a write
/// that then blocks on a stalled reader with nothing to interrupt it.
fn note_stop_signal(stop: &AtomicBool, arm: fn()) {
    stop.store(true, Ordering::Relaxed);
    arm();
}

/// SIGALRM's handler: nothing, but installed without `SA_RESTART`, so the
/// timer [`wake_blocked_writes`] arms interrupts a blocked write.
extern "C" fn interrupt_only(_: libc::c_int) {}

/// Once stopping: a SIGALRM every 100 ms from now on, so a write blocked on
/// a stalled reader returns and the writer can see its grace run out.
/// Called from the stop signal's handler. `setitimer` is not on POSIX's
/// async-signal-safe list (`alarm` and `timer_settime` are), but on
/// Linux/glibc it is one direct system call that takes no lock, and with
/// these valid arguments it cannot fail, so it leaves `errno` alone.
/// (`alarm` would share this timer and fire once, a whole second later.)
fn wake_blocked_writes() {
    let every = libc::timeval {
        tv_sec: 0,
        tv_usec: 100_000,
    };
    let timer = libc::itimerval {
        it_interval: every,
        it_value: every,
    };
    // Safety: a valid itimerval read for the length of the call. If it
    // fails, a stalled reader holds the recorder, as before this timer.
    unsafe { libc::setitimer(libc::ITIMER_REAL, &timer, std::ptr::null_mut()) };
}

/// Records `output` (by its `wl_output` name; the first output when
/// `None`) to stdout until stopped. Prints what it wrote on stderr.
pub fn run(output: Option<&str>) -> Result<(), String> {
    install_stop_handlers()?;
    let conn = Connection::connect_to_env()
        .map_err(|error| format!("could not connect to the Wayland display: {error}"))?;
    let (globals, mut queue) = registry_queue_init::<Recorder>(&conn)
        .map_err(|error| format!("could not read the compositor's globals: {error}"))?;
    let qh = queue.handle();
    let shm: wl_shm::WlShm = globals
        .bind(&qh, 1..=1, ())
        .map_err(|_| "the compositor offers no wl_shm".to_owned())?;
    let sources: sources::ExtOutputImageCaptureSourceManagerV1 =
        globals.bind(&qh, 1..=1, ()).map_err(|_| {
            "the compositor offers no ext-output-image-capture-source-manager-v1".to_owned()
        })?;
    let manager: manager::ExtImageCopyCaptureManagerV1 = globals
        .bind(&qh, 1..=1, ())
        .map_err(|_| "the compositor offers no ext-image-copy-capture-v1".to_owned())?;

    let mut recorder = Recorder::default();
    globals.contents().with_list(|list| {
        for global in list {
            if global.interface == "wl_output" {
                let bound: wl_output::WlOutput = globals.registry().bind(
                    global.name,
                    global.version.min(4),
                    &qh,
                    recorder.outputs.len(),
                );
                recorder.outputs.push((bound, None));
            }
        }
    });
    queue
        .roundtrip(&mut recorder)
        .map_err(|error| format!("the compositor went away: {error}"))?;
    let target = pick_output(&recorder.outputs, output)?;

    let source = sources.create_source(&target, &qh, ());
    let session = manager.create_session(&source, manager::Options::empty(), &qh, ());
    source.destroy();
    while recorder.constraints.is_none() && !recorder.stopped {
        queue
            .blocking_dispatch(&mut recorder)
            .map_err(|error| format!("the compositor went away: {error}"))?;
    }
    if recorder.stopped {
        return Err("the compositor stopped the capture session before its first frame".into());
    }
    let constraints = recorder.constraints.expect("checked above");
    let buffers = Buffers::new(&shm, &qh, constraints)?;

    let mut out = stdout_file()?;
    let mut stream = Stream {
        slots: Slots::default(),
        held: Vec::with_capacity(ppm::encoded_len(constraints.width, constraints.height)),
        scratch: vec![0; buffers.frame_len],
        writer: Writer::new(writer::GRACE),
        held_fresh: false,
        written: Written::default(),
    };
    let mut current = 0;
    let mut pending = Some(capture(&session, &qh, &buffers, current, constraints));
    let result = loop {
        if STOP.load(Ordering::Relaxed) || stream.writer.closed() {
            break Ok(());
        }
        if let Err(error) = wait(
            &conn,
            &mut queue,
            &mut recorder,
            stream.slots.next_deadline(),
        ) {
            break Err(error);
        }
        if recorder.resized {
            break Err(RESIZED.into());
        }
        if recorder.stopped {
            break Err("the compositor stopped the capture session".into());
        }
        if let Some(end) = recorder.frame_end.take() {
            if let Some(frame) = pending.take() {
                frame.destroy();
            }
            let stamp = recorder.stamp.take().unwrap_or_else(monotonic_now);
            match end {
                FrameEnd::Ready => {
                    // The next capture goes out first, into the other buffer,
                    // so the compositor can serve it while this one converts.
                    let ready = current;
                    current = 1 - current;
                    pending = Some(capture(&session, &qh, &buffers, current, constraints));
                    let repeats = stream.slots.arrive(stamp);
                    stream.write_held(&mut out, repeats);
                    if let Err(error) = stream.hold(&buffers, ready, constraints) {
                        break Err(error);
                    }
                }
                FrameEnd::Failed(frame::FailureReason::Unknown) => {
                    pending = Some(capture(&session, &qh, &buffers, current, constraints));
                }
                FrameEnd::Failed(frame::FailureReason::BufferConstraints) => {
                    break Err(rejected_buffer(recorder.format_dropped, constraints.format));
                }
                FrameEnd::Failed(_) => {
                    break Err("the compositor stopped the capture session".into());
                }
            }
        }
        let due = stream.slots.tick(monotonic_now());
        stream.write_held(&mut out, due);
    };
    let last = stream.slots.finish();
    stream.write_held(&mut out, last);
    let _ = out.flush();
    if let Some(frame) = pending {
        frame.destroy();
    }
    session.destroy();
    buffers.destroy();
    if !recorder.lost {
        let _ = conn.flush();
    }
    report(stream.written, stream.slots.stats().hitches, constraints);
    result
}

/// Why the compositor refused a capture buffer the recording sized and
/// formatted from its constraints. A size change never gets here: its
/// constraint batch arrives first and stops the recording as [`RESIZED`].
fn rejected_buffer(format_dropped: bool, format: wl_shm::Format) -> String {
    if format_dropped {
        format!(
            "the compositor no longer accepts the recording's pixel format ({format:?}); recording stopped"
        )
    } else {
        "the compositor rejected the capture buffer; recording stopped".into()
    }
}

/// One line on stderr: what reached the reader, counted in whole frames.
/// A hitch is a frame that came one to three slots after the one before
/// (see [`slots::Stats`]): on a moving screen, the stutter a slow machine
/// shows.
fn report(written: Written, hitches: u64, constraints: Constraints) {
    scootctl::output::warn(format_args!(
        "scoot record: wrote {} frames of {}x{} at 60 fps: {} fresh, {} repeated, {} hitches",
        written.fresh + written.repeated,
        constraints.width,
        constraints.height,
        written.fresh,
        written.repeated,
        hitches
    ));
}

/// The output to record: the one named `wanted`, or the first.
fn pick_output(
    outputs: &[(wl_output::WlOutput, Option<String>)],
    wanted: Option<&str>,
) -> Result<wl_output::WlOutput, String> {
    match wanted {
        None => outputs
            .first()
            .map(|(output, _)| output.clone())
            .ok_or_else(|| "the compositor has no outputs".to_owned()),
        Some(wanted) => outputs
            .iter()
            .find(|(_, name)| name.as_deref() == Some(wanted))
            .map(|(output, _)| output.clone())
            .ok_or_else(|| {
                let names: Vec<&str> = outputs
                    .iter()
                    .filter_map(|(_, name)| name.as_deref())
                    .collect();
                format!("no output named '{wanted}' (outputs: {})", names.join(", "))
            }),
    }
}

/// Starts one capture into buffer `index`.
fn capture(
    session: &session::ExtImageCopyCaptureSessionV1,
    qh: &QueueHandle<Recorder>,
    buffers: &Buffers,
    index: usize,
    constraints: Constraints,
) -> frame::ExtImageCopyCaptureFrameV1 {
    let frame = session.create_frame(qh, ());
    frame.attach_buffer(&buffers.buffers[index]);
    frame.damage_buffer(0, 0, constraints.width as i32, constraints.height as i32);
    frame.capture();
    frame
}

/// Waits for compositor events, or until `deadline` (system monotonic),
/// then dispatches whatever arrived.
fn wait(
    conn: &Connection,
    queue: &mut EventQueue<Recorder>,
    recorder: &mut Recorder,
    deadline: Option<Duration>,
) -> Result<(), String> {
    let gone = |error: &dyn std::fmt::Display| format!("the compositor went away: {error}");
    queue.dispatch_pending(recorder).map_err(|e| gone(&e))?;
    if recorder.frame_end.is_some() || recorder.stopped {
        return Ok(());
    }
    conn.flush().map_err(|e| gone(&e))?;
    let Some(guard) = queue.prepare_read() else {
        // Events arrived between the dispatch and here: handle them first.
        return queue
            .dispatch_pending(recorder)
            .map(|_| ())
            .map_err(|e| gone(&e));
    };
    let timeout = deadline.map_or(IDLE_POLL, |deadline| {
        deadline.saturating_sub(monotonic_now())
    });
    let mut fd = libc::pollfd {
        fd: guard.connection_fd().as_raw_fd(),
        events: libc::POLLIN,
        revents: 0,
    };
    let millis = timeout.as_micros().div_ceil(1000).min(i32::MAX as u128) as libc::c_int;
    // Safety: one valid pollfd, owned by this frame, for the length given.
    let ready = unsafe { libc::poll(&mut fd, 1, millis) };
    if ready > 0 && fd.revents & libc::POLLERR != 0 {
        // The compositor reset the connection. Reading would only fail the
        // same way, and the backend prints every I/O error on stderr itself,
        // ahead of the one this returns.
        drop(guard);
        recorder.lost = true;
        return Err("the compositor went away: the connection was reset".into());
    }
    if ready > 0 && fd.revents & libc::POLLHUP != 0 && drained(fd.fd) {
        // The compositor closed the connection, and what it sent before
        // closing has been read.
        drop(guard);
        recorder.lost = true;
        return Err("the compositor went away: it closed the connection".into());
    }
    if ready > 0 {
        match guard.read() {
            Ok(_) => {}
            Err(wayland_client::backend::WaylandError::Io(error))
                if error.kind() == std::io::ErrorKind::WouldBlock => {}
            Err(error) => {
                recorder.lost = true;
                return Err(gone(&error));
            }
        }
    } else {
        // A timeout or a signal: nothing to read.
        drop(guard);
    }
    queue
        .dispatch_pending(recorder)
        .map(|_| ())
        .map_err(|e| gone(&e))
}

/// Whether a hung-up connection has nothing left to read. Reading the end
/// through the backend would fail and print that failure on stderr.
fn drained(fd: libc::c_int) -> bool {
    let mut byte = 0u8;
    // Safety: a one-byte peek into a local, on a socket fd the guard holds
    // open for the length of the call.
    let peeked = unsafe {
        libc::recv(
            fd,
            (&raw mut byte).cast(),
            1,
            libc::MSG_PEEK | libc::MSG_DONTWAIT,
        )
    };
    peeked == 0
}

/// The output stream and the frame it would repeat.
struct Stream {
    slots: Slots,
    /// The held frame, already encoded.
    held: Vec<u8>,
    /// Where a captured buffer is read into before encoding.
    scratch: Vec<u8>,
    writer: Writer,
    /// Whether the held frame has yet to reach the reader whole.
    held_fresh: bool,
    written: Written,
}

/// The whole frames that reached the reader: the first write of each held
/// frame, and the writes that repeated one.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct Written {
    fresh: u64,
    repeated: u64,
}

impl Stream {
    /// Writes the held frame `count` times, unless the stream is over (see
    /// [`writer`]).
    fn write_held(&mut self, out: &mut impl Write, count: u64) {
        let stop = || STOP.load(Ordering::Relaxed);
        let whole = self.writer.write(out, &self.held, count, &stop);
        if whole == 0 {
            return;
        }
        if self.held_fresh {
            self.written.fresh += 1;
            self.written.repeated += whole - 1;
            self.held_fresh = false;
        } else {
            self.written.repeated += whole;
        }
    }

    /// Reads buffer `index` and holds it as the frame to write next.
    fn hold(&mut self, buffers: &Buffers, index: usize, c: Constraints) -> Result<(), String> {
        buffers
            .file
            .read_exact_at(&mut self.scratch, (index * buffers.frame_len) as u64)
            .map_err(|error| format!("could not read a captured frame: {error}"))?;
        if !ppm::encode(&self.scratch, c.width, c.height, &mut self.held) {
            return Err("a captured frame was shorter than its size".into());
        }
        self.held_fresh = true;
        Ok(())
    }
}

/// The size and format the compositor asked for.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Constraints {
    width: u32,
    height: u32,
    format: wl_shm::Format,
}

/// Two frames back to back in one memfd, each its own `wl_buffer`.
struct Buffers {
    file: std::fs::File,
    pool: wl_shm_pool::WlShmPool,
    buffers: [wl_buffer::WlBuffer; 2],
    frame_len: usize,
}

impl Buffers {
    fn new(
        shm: &wl_shm::WlShm,
        qh: &QueueHandle<Recorder>,
        c: Constraints,
    ) -> Result<Self, String> {
        let too_big = || format!("a {}x{} output is too large to record", c.width, c.height);
        let width = i32::try_from(c.width).map_err(|_| too_big())?;
        let height = i32::try_from(c.height).map_err(|_| too_big())?;
        let stride = width.checked_mul(4).ok_or_else(too_big)?;
        let frame_bytes = stride.checked_mul(height).ok_or_else(too_big)?;
        let pool_bytes = frame_bytes.checked_mul(2).ok_or_else(too_big)?;
        let fd = rustix::fs::memfd_create("scoot-record", rustix::fs::MemfdFlags::CLOEXEC)
            .map_err(|error| format!("could not create a capture buffer: {error}"))?;
        rustix::fs::ftruncate(&fd, pool_bytes as u64)
            .map_err(|error| format!("could not size a capture buffer: {error}"))?;
        let file = std::fs::File::from(fd);
        let pool = shm.create_pool(file.as_fd(), pool_bytes, qh, ());
        let buffers = [0, frame_bytes]
            .map(|offset| pool.create_buffer(offset, width, height, stride, c.format, qh, ()));
        Ok(Self {
            file,
            pool,
            buffers,
            frame_len: frame_bytes as usize,
        })
    }

    fn destroy(self) {
        for buffer in &self.buffers {
            buffer.destroy();
        }
        self.pool.destroy();
    }
}

/// stdout as a plain file: the frames are binary and large, so they skip
/// `Stdout`'s line buffering (which would scan every frame for newlines).
fn stdout_file() -> Result<std::fs::File, String> {
    std::io::stdout()
        .as_fd()
        .try_clone_to_owned()
        .map(std::fs::File::from)
        .map_err(|error| format!("could not open stdout: {error}"))
}

/// The system monotonic clock, which `presentation_time` is read from.
fn monotonic_now() -> Duration {
    let mut now = libc::timespec {
        tv_sec: 0,
        tv_nsec: 0,
    };
    // Safety: a valid out-pointer to a timespec owned by this frame.
    unsafe { libc::clock_gettime(libc::CLOCK_MONOTONIC, &mut now) };
    Duration::new(now.tv_sec as u64, now.tv_nsec as u32)
}

/// SIGINT and SIGTERM end the recording cleanly instead of killing it, so
/// the last frame is written and the reader sees a whole stream. No
/// `SA_RESTART`: a wait in `poll` returns at once.
fn install_stop_handlers() -> Result<(), String> {
    let stop = request_stop as *const () as usize;
    let wake = interrupt_only as *const () as usize;
    for (signal, handler) in [
        (libc::SIGINT, stop),
        (libc::SIGTERM, stop),
        (libc::SIGALRM, wake),
    ] {
        // Safety: a zeroed sigaction is a valid starting point. The SIGALRM
        // handler does nothing; the stop handler stores to an atomic and
        // arms the wake-up timer with `setitimer`, safe in a handler for the
        // reasons on [`wake_blocked_writes`].
        let result = unsafe {
            let mut action: libc::sigaction = std::mem::zeroed();
            action.sa_sigaction = handler;
            libc::sigemptyset(&mut action.sa_mask);
            libc::sigaction(signal, &action, std::ptr::null_mut())
        };
        if result != 0 {
            return Err(format!(
                "could not install a signal handler: {}",
                std::io::Error::last_os_error()
            ));
        }
    }
    Ok(())
}

/// What a whole batch of session constraints means for the recording.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Batch {
    /// The first usable batch: record at this size and format.
    First(Constraints),
    /// A later batch at the size being recorded.
    Unchanged,
    /// A later batch at another size. A larger output fails the next frame
    /// on its own, but a smaller one still accepts the old buffers and fills
    /// their top-left corner, so this has to stop the recording itself.
    Resized,
    /// A later batch at the size being recorded that no longer lists the
    /// recording's format: the next frame fails, and this says why.
    FormatDropped,
    /// A first batch with no size or no format this can convert.
    Unusable,
}

fn settle_batch(
    size: Option<(u32, u32)>,
    formats: &[wl_shm::Format],
    recording: Option<Constraints>,
) -> Batch {
    if let Some(recording) = recording {
        return match size {
            Some(size) if size != (recording.width, recording.height) => Batch::Resized,
            // A batch that names no formats says nothing about them.
            _ if !formats.is_empty() && !formats.contains(&recording.format) => {
                Batch::FormatDropped
            }
            _ => Batch::Unchanged,
        };
    }
    // Xrgb8888 first: it is always opaque, which is what a video wants.
    // Argb8888 carries the same bytes in the same order.
    let format = [wl_shm::Format::Xrgb8888, wl_shm::Format::Argb8888]
        .into_iter()
        .find(|format| formats.contains(format));
    match (size, format) {
        (Some((width, height)), Some(format)) if width > 0 && height > 0 => {
            Batch::First(Constraints {
                width,
                height,
                format,
            })
        }
        _ => Batch::Unusable,
    }
}

/// How a frame ended.
#[derive(Clone, Copy, Debug)]
enum FrameEnd {
    Ready,
    Failed(frame::FailureReason),
}

#[derive(Default)]
struct Recorder {
    /// Every output, with its `wl_output.name` once sent.
    outputs: Vec<(wl_output::WlOutput, Option<String>)>,
    /// The session's constraints, once a whole batch has arrived.
    constraints: Option<Constraints>,
    /// The batch being received.
    size: Option<(u32, u32)>,
    formats: Vec<wl_shm::Format>,
    stopped: bool,
    /// A later batch named another size: the recording stops.
    resized: bool,
    /// The latest batch no longer lists the recording's format.
    format_dropped: bool,
    /// The connection to the compositor failed, so nothing more is sent.
    lost: bool,
    /// The outstanding frame's stamp and outcome.
    stamp: Option<Duration>,
    frame_end: Option<FrameEnd>,
}

impl Dispatch<wl_registry::WlRegistry, GlobalListContents> for Recorder {
    fn event(
        _: &mut Self,
        _: &wl_registry::WlRegistry,
        _: wl_registry::Event,
        _: &GlobalListContents,
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
    }
}

impl Dispatch<wl_output::WlOutput, usize> for Recorder {
    fn event(
        recorder: &mut Self,
        _: &wl_output::WlOutput,
        event: wl_output::Event,
        index: &usize,
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        if let wl_output::Event::Name { name } = event
            && let Some(entry) = recorder.outputs.get_mut(*index)
        {
            entry.1 = Some(name);
        }
    }
}

impl Dispatch<session::ExtImageCopyCaptureSessionV1, ()> for Recorder {
    fn event(
        recorder: &mut Self,
        _: &session::ExtImageCopyCaptureSessionV1,
        event: session::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        match event {
            session::Event::BufferSize { width, height } => recorder.size = Some((width, height)),
            session::Event::ShmFormat {
                format: WEnum::Value(format),
            } => recorder.formats.push(format),
            session::Event::Done => {
                // Xrgb8888 first: it is always opaque, which is what a video
                // wants. Argb8888 carries the same bytes in the same order.
                match settle_batch(recorder.size, &recorder.formats, recorder.constraints) {
                    Batch::First(constraints) => recorder.constraints = Some(constraints),
                    Batch::Unchanged => recorder.format_dropped = false,
                    Batch::FormatDropped => recorder.format_dropped = true,
                    Batch::Resized => recorder.resized = true,
                    Batch::Unusable => recorder.stopped = true,
                }
                recorder.formats.clear();
            }
            session::Event::Stopped => recorder.stopped = true,
            _ => {}
        }
    }
}

impl Dispatch<frame::ExtImageCopyCaptureFrameV1, ()> for Recorder {
    fn event(
        recorder: &mut Self,
        _: &frame::ExtImageCopyCaptureFrameV1,
        event: frame::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        match event {
            frame::Event::PresentationTime {
                tv_sec_hi,
                tv_sec_lo,
                tv_nsec,
            } => {
                let secs = (u64::from(tv_sec_hi) << 32) | u64::from(tv_sec_lo);
                recorder.stamp = Some(Duration::new(secs, tv_nsec.min(999_999_999)));
            }
            frame::Event::Ready => recorder.frame_end = Some(FrameEnd::Ready),
            frame::Event::Failed { reason } => {
                recorder.frame_end = Some(FrameEnd::Failed(match reason {
                    WEnum::Value(reason) => reason,
                    WEnum::Unknown(_) => frame::FailureReason::Stopped,
                }));
            }
            _ => {}
        }
    }
}

wayland_client::delegate_noop!(Recorder: ignore wl_shm::WlShm);
wayland_client::delegate_noop!(Recorder: ignore wl_shm_pool::WlShmPool);
wayland_client::delegate_noop!(Recorder: ignore wl_buffer::WlBuffer);
wayland_client::delegate_noop!(Recorder: ignore sources::ExtOutputImageCaptureSourceManagerV1);
wayland_client::delegate_noop!(Recorder: ignore ext_image_capture_source_v1::ExtImageCaptureSourceV1);
wayland_client::delegate_noop!(Recorder: ignore manager::ExtImageCopyCaptureManagerV1);
