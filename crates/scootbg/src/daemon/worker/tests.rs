use std::cell::RefCell;
use std::sync::Arc;
use std::sync::atomic::{AtomicU32, Ordering};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use super::{JobError, Worker, work};
use crate::color::Color;
use crate::image::decode::DecodeError;
use crate::image::render::Look;
use crate::image::{Filter, Mode, samples};
use crate::jobs::Target;
use crate::outputs::{OutputId, Outputs};
use crate::wallpaper::Image;

thread_local! {
    /// The handle of the thread `spawn_thread` last started on this test's
    /// thread. Tests share one process under `cargo test`, so the thread a
    /// test started can only be told from a neighbour's by its handle.
    pub(super) static LAST_THREAD: RefCell<Option<JoinHandle<()>>> = const { RefCell::new(None) };
}

fn ids(n: usize) -> Vec<OutputId> {
    let mut outputs: Outputs<()> = Outputs::default();
    (0..n).map(|i| outputs.add(i as u32, |_| ())).collect()
}

fn image(path: &std::path::Path, mode: Mode) -> Image {
    image_animated(path, mode, true)
}

fn image_animated(path: &std::path::Path, mode: Mode, animate: bool) -> Image {
    Image {
        path: path.to_str().unwrap().into(),
        look: Look {
            mode,
            fill: Color { r: 0, g: 0, b: 0 },
            filter: Filter::Lanczos3,
        },
        animate,
        serial: 1,
        fetch: None,
    }
}

fn scratch(name: &str) -> std::path::PathBuf {
    let dir = std::env::temp_dir().join(format!("sbg-worker-{}-{name}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

/// One decode for every target, and one buffer per distinct size: outputs
/// of one size share it (no copy is made for the second one).
#[test]
fn every_size_gets_one_buffer_from_one_decode() {
    let dir = scratch("targets");
    let file = dir.join("q.jpg");
    std::fs::write(&file, samples::QUADRANTS_JPEG).unwrap();
    let [a, b, c] = ids(3)[..] else {
        unreachable!()
    };
    let targets = [
        Target {
            output: a,
            dims: (64, 40),
        },
        Target {
            output: b,
            dims: (30, 20),
        },
        Target {
            output: c,
            dims: (64, 40),
        },
    ];
    let done = work(&image(&file, Mode::Fill), &targets, None).unwrap();
    let mut sizes: Vec<(u32, u32)> = done
        .into_iter()
        .map(|(dims, buffer)| {
            let geometry = buffer.unwrap().buffer.geometry();
            assert_eq!((geometry.width as u32, geometry.height as u32), dims);
            dims
        })
        .collect();
    sizes.sort_unstable();
    assert_eq!(sizes, [(30, 20), (64, 40)], "one buffer per size");
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn a_file_that_cannot_be_decoded_fails_the_whole_job() {
    let dir = scratch("bad");
    let [a] = ids(1)[..] else { unreachable!() };
    let target = [Target {
        output: a,
        dims: (8, 8),
    }];
    let missing = work(&image(&dir.join("missing.png"), Mode::Fit), &target, None);
    assert!(matches!(
        missing,
        Err(JobError::Decode(DecodeError::NotFound))
    ));
    // No targets (no output configured yet): decoded all the same, to
    // know whether it can be shown.
    let text = dir.join("text.png");
    std::fs::write(&text, "text").unwrap();
    assert!(matches!(
        work(&image(&text, Mode::Fit), &[], None),
        Err(JobError::Decode(DecodeError::NotAnImage))
    ));
    let good = dir.join("q.jpg");
    std::fs::write(&good, samples::QUADRANTS_JPEG).unwrap();
    assert!(
        work(&image(&good, Mode::Fit), &[], None)
            .unwrap()
            .is_empty()
    );
    std::fs::remove_dir_all(&dir).unwrap();
}

/// A target too large for `wl_shm` fails alone, at once (before anything
/// that size is scaled: this would be 4.8 GB), and the others are drawn.
#[test]
fn one_target_failing_leaves_the_others() {
    let dir = scratch("one");
    let file = dir.join("q.jpg");
    std::fs::write(&file, samples::QUADRANTS_JPEG).unwrap();
    let [a, b] = ids(2)[..] else { unreachable!() };
    let targets = [
        Target {
            output: a,
            dims: (40_000, 40_000),
        },
        Target {
            output: b,
            dims: (16, 16),
        },
    ];
    for mode in Mode::ALL {
        let done = work(&image(&file, mode), &targets, None).unwrap();
        assert_eq!(done.len(), 2, "{mode:?}");
        for (dims, result) in done {
            assert_eq!(result.is_ok(), dims == (16, 16), "{mode:?} {dims:?}");
        }
    }
    std::fs::remove_dir_all(&dir).unwrap();
}

/// The thread's result comes back through the channel and wakes the
/// eventfd; the thread is gone afterwards.
#[test]
fn a_job_runs_on_its_own_thread_and_wakes_the_loop() {
    let dir = scratch("thread");
    let file = dir.join("q.jpg");
    std::fs::write(&file, samples::QUADRANTS_JPEG).unwrap();
    let mut worker = Worker::new().unwrap();
    assert!(worker.take().is_none(), "nothing yet");
    let [a] = ids(1)[..] else { unreachable!() };
    let job = Arc::new(image(&file, Mode::Fill));
    worker
        .start(
            job,
            vec![Target {
                output: a,
                dims: (32, 32),
            }],
            None,
        )
        .unwrap();
    assert!(readable(&worker, 20));
    let done = worker.take().unwrap().unwrap();
    assert_eq!(done.len(), 1);
    // Read once: not readable again until the next job.
    assert!(!readable(&worker, 0));
    assert!(worker.take().is_none());
    // This job's thread has ended (give it a moment to finish unwinding).
    // Its own handle, not a count of threads by name: a neighbouring test's
    // decode thread is not this one staying.
    let thread = LAST_THREAD
        .with(|last| last.borrow_mut().take())
        .expect("the worker started a thread");
    assert_eq!(thread.thread().name(), Some("scootbg-decode"));
    let deadline = Instant::now() + Duration::from_secs(5);
    while !thread.is_finished() {
        assert!(Instant::now() < deadline, "the decoding thread stayed");
        std::thread::sleep(Duration::from_millis(10));
    }
    thread.join().expect("the decoding thread ended cleanly");
    std::fs::remove_dir_all(&dir).unwrap();
}

fn refuse(_: Box<dyn FnOnce() + Send>) -> std::io::Result<()> {
    Err(std::io::Error::from_raw_os_error(11))
}

fn readable(worker: &Worker, seconds: i64) -> bool {
    let fd = worker.fd();
    let mut fds = [rustix::event::PollFd::new(
        &fd,
        rustix::event::PollFlags::IN,
    )];
    let timeout = rustix::event::Timespec {
        tv_sec: seconds,
        tv_nsec: 0,
    };
    rustix::event::poll(&mut fds, Some(&timeout)).unwrap() == 1
}

/// A thread that cannot be started reports that once, as `start`'s error,
/// and leaves nothing behind: the next job's result is its own. (Before,
/// the guard was made outside the thread and dropped with the refused
/// closure, sending a "thread failed" that the next job then took for its
/// own result, and every later result was one job late.)
#[test]
fn a_thread_that_cannot_start_leaves_no_result_behind() {
    let dir = scratch("spawn");
    let blue = dir.join("blue.png");
    let yellow = dir.join("yellow.png");
    for (file, rgb) in [(&blue, [0, 0, 255]), (&yellow, [255, 255, 0])] {
        let data = rgb.repeat(4 * 4);
        std::fs::write(
            file,
            samples::png(4, 4, png::ColorType::Rgb, png::BitDepth::Eight, &data, None),
        )
        .unwrap();
    }
    let [a] = ids(1)[..] else { unreachable!() };
    let target = || {
        vec![Target {
            output: a,
            dims: (2, 2),
        }]
    };
    let mut worker = Worker::with_spawn(refuse).unwrap();
    for _ in 0..2 {
        let refused = worker.start(Arc::new(image(&blue, Mode::Stretch)), target(), None);
        assert!(matches!(refused, Err(JobError::Spawn(_))));
        assert!(!readable(&worker, 0), "a refused spawn wakes nothing");
        assert!(worker.take().is_none(), "and sends nothing");
    }
    worker.set_spawn(super::spawn_thread);
    for (file, want) in [(&blue, [255, 0, 0, 0xff]), (&yellow, [0, 255, 255, 0xff])] {
        worker
            .start(Arc::new(image(file, Mode::Stretch)), target(), None)
            .unwrap();
        assert!(readable(&worker, 20));
        let mut done = worker.take().unwrap().unwrap();
        let (_, buffer) = done.pop().unwrap();
        let mut buffer = buffer.unwrap().buffer;
        assert_eq!(buffer.pixels_mut()[..4], want, "{file:?}: its own pixels");
    }
    std::fs::remove_dir_all(&dir).unwrap();
}

/// Only the awaited job's result is taken: one carrying another ticket is
/// discarded, never paired with the wrong job.
#[test]
fn a_result_for_another_job_is_discarded() {
    let dir = scratch("ticket");
    let file = dir.join("q.jpg");
    std::fs::write(&file, samples::QUADRANTS_JPEG).unwrap();
    let mut worker = Worker::new().unwrap();
    // Nothing awaited: a stray result is dropped.
    worker.inject(7, Err(JobError::Lost));
    assert!(worker.take().is_none());
    let [a] = ids(1)[..] else { unreachable!() };
    worker
        .start(
            Arc::new(image(&file, Mode::Fill)),
            vec![Target {
                output: a,
                dims: (8, 8),
            }],
            None,
        )
        .unwrap();
    // A stale one ahead of the real one: skipped.
    worker.inject(0, Err(JobError::Lost));
    let deadline = Instant::now() + Duration::from_secs(20);
    let done = loop {
        if let Some(done) = worker.take() {
            break done;
        }
        assert!(Instant::now() < deadline, "no result");
        std::thread::sleep(Duration::from_millis(5));
    };
    assert_eq!(done.unwrap().len(), 1, "the job's own result");
    std::fs::remove_dir_all(&dir).unwrap();
}

/// EAGAIN under parallel load retries rather than failing the `set`: a
/// spawn that fails twice with EAGAIN (os error 11) then succeeds still
/// starts, and its result arrives. (The reviewer saw the scaler margin
/// test fail once with EAGAIN on a decoding thread spawn under load.)
static EAGAIN_COUNT: AtomicU32 = AtomicU32::new(0);

fn eagain_twice_then_spawn(job: Box<dyn FnOnce() + Send>) -> std::io::Result<()> {
    if EAGAIN_COUNT.fetch_add(1, Ordering::SeqCst) < 2 {
        Err(std::io::Error::from_raw_os_error(11)) // EAGAIN on Linux
    } else {
        super::spawn_thread(job)
    }
}

#[test]
fn eagain_retries_then_starts() {
    EAGAIN_COUNT.store(0, Ordering::SeqCst);
    let dir = scratch("eagain");
    let file = dir.join("q.jpg");
    std::fs::write(&file, samples::QUADRANTS_JPEG).unwrap();
    let [a] = ids(1)[..] else { unreachable!() };
    let mut worker = Worker::with_spawn(eagain_twice_then_spawn).unwrap();
    worker
        .start(
            Arc::new(image(&file, Mode::Fill)),
            vec![Target {
                output: a,
                dims: (16, 16),
            }],
            None,
        )
        .expect("two EAGAINs then a thread");
    assert_eq!(EAGAIN_COUNT.load(Ordering::SeqCst), 3, "retried twice");
    assert!(readable(&worker, 20), "the retried job wakes the loop");
    let done = worker.take().expect("a result").expect("decoded");
    assert_eq!(done.len(), 1);
    let thread = LAST_THREAD
        .with(|last| last.borrow_mut().take())
        .expect("the retry started a thread");
    let deadline = Instant::now() + Duration::from_secs(5);
    while !thread.is_finished() {
        assert!(Instant::now() < deadline, "the decoding thread stayed");
        std::thread::sleep(Duration::from_millis(10));
    }
    thread.join().expect("the decoding thread ended cleanly");
    std::fs::remove_dir_all(&dir).unwrap();
}

/// An animated GIF with checks on draws its first frame: one buffer per
/// size, the first frame's pixels (red, green here, XRGB).
#[test]
fn an_animated_gif_with_checks_draws_its_first_frame() {
    use crate::image::samples;

    let dir = scratch("gif-first");
    let file = dir.join("two.gif");
    std::fs::write(&file, samples::gif_two_frame()).unwrap();
    let [a] = ids(1)[..] else { unreachable!() };
    let targets = [Target {
        output: a,
        dims: (2, 1),
    }];
    let mut done = work(&image(&file, Mode::Stretch), &targets, None).unwrap();
    assert_eq!(done.len(), 1);
    let (dims, buffer) = done.pop().unwrap();
    assert_eq!(dims, (2, 1));
    // XRGB8888: red, then green.
    assert_eq!(
        &buffer.unwrap().buffer.pixels_mut()[..8],
        &[0, 0, 255, 255, 0, 255, 0, 255]
    );
    std::fs::remove_dir_all(&dir).unwrap();
}

/// Past the frame cap with checks on, the whole job fails with a refusal
/// naming `--no-animate`; the outputs keep what they showed.
#[test]
fn an_animation_past_the_cap_is_refused_naming_no_animate() {
    use crate::image::animated::MAX_ANIMATED_FRAMES;
    use crate::image::samples;

    let dir = scratch("gif-cap");
    let file = dir.join("many.gif");
    std::fs::write(&file, samples::gif_many_frames(MAX_ANIMATED_FRAMES + 1)).unwrap();
    let [a] = ids(1)[..] else { unreachable!() };
    let targets = [Target {
        output: a,
        dims: (1, 1),
    }];
    let Err(JobError::Decode(DecodeError::Corrupt(message))) =
        work(&image(&file, Mode::Stretch), &targets, None)
    else {
        panic!("an over-cap animation was drawn");
    };
    assert!(message.contains("--no-animate"), "{message}");
    std::fs::remove_dir_all(&dir).unwrap();
}

/// `--no-animate` skips the animation caps: the same over-cap file draws
/// its first frame.
#[test]
fn no_animate_draws_the_first_frame_past_the_cap() {
    use crate::image::animated::MAX_ANIMATED_FRAMES;
    use crate::image::samples;

    let dir = scratch("gif-still");
    let file = dir.join("many.gif");
    std::fs::write(&file, samples::gif_many_frames(MAX_ANIMATED_FRAMES + 1)).unwrap();
    let [a] = ids(1)[..] else { unreachable!() };
    let targets = [Target {
        output: a,
        dims: (1, 1),
    }];
    let mut done = work(&image_animated(&file, Mode::Stretch, false), &targets, None).unwrap();
    assert_eq!(done.len(), 1);
    let (dims, buffer) = done.pop().unwrap();
    assert_eq!(dims, (1, 1));
    // The first frame: black.
    assert_eq!(&buffer.unwrap().buffer.pixels_mut()[..4], &[0, 0, 0, 255]);
    std::fs::remove_dir_all(&dir).unwrap();
}

/// Each drawn size carries the lock screen's picture of it, made on the
/// worker thread with the pixels, at that size's aspect.
#[test]
fn every_drawn_size_carries_its_lock_screen_picture() {
    let dir = scratch("lockpic");
    let file = dir.join("q.jpg");
    std::fs::write(&file, samples::QUADRANTS_JPEG).unwrap();
    let [a, b] = ids(2)[..] else { unreachable!() };
    let targets = [
        Target {
            output: a,
            dims: (64, 40),
        },
        Target {
            output: b,
            dims: (1920, 1080),
        },
    ];
    let done = work(&image(&file, Mode::Stretch), &targets, None).unwrap();
    assert_eq!(done.len(), 2);
    for (dims, drawn) in done {
        let drawn = drawn.unwrap();
        let png = drawn.lock.expect("a picture for every size");
        let decoder = png::Decoder::new(std::io::Cursor::new(&png[..]));
        let reader = decoder.read_info().unwrap();
        let info = reader.info();
        assert_eq!(
            Some((info.width, info.height)),
            crate::lockblur::small_dims(dims.0, dims.1),
            "{dims:?}"
        );
    }
    std::fs::remove_dir_all(&dir).unwrap();
}
