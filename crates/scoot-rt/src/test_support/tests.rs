use super::{child_path_from, write_executable};
use std::ffi::OsString;
use std::os::unix::fs::PermissionsExt as _;
use std::path::Path;
use std::process::Command;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

fn run(path: &Path) -> std::io::Result<String> {
    let out = Command::new(path).output()?;
    assert!(out.status.success(), "{}: {:?}", path.display(), out);
    Ok(String::from_utf8_lossy(&out.stdout).into_owned())
}

/// The hazard the helper avoids, pinned without timing: a script whose
/// write descriptor a child process still holds cannot be run, and can be
/// once that child is gone.
#[cfg(target_os = "linux")]
#[test]
fn a_script_whose_write_descriptor_a_child_holds_is_text_file_busy() {
    use std::io::Write as _;
    let dir = tempfile::tempdir().expect("a scratch dir");
    let path = dir.path().join("held");
    let mut file = std::fs::File::create(&path).expect("the script");
    file.write_all(b"#!/bin/sh\necho ran\n").expect("its bytes");
    std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755)).expect("chmod");
    // What a fork in another test thread does for an instant: a child
    // with a copy of the write descriptor. Clearing close-on-exec makes
    // the instant last as long as the child does.
    rustix::io::fcntl_setfd(&file, rustix::io::FdFlags::empty()).expect("inheritable");
    let mut holder = Command::new("sleep").arg("30").spawn().expect("a holder");
    drop(file);
    let error = Command::new(&path)
        .output()
        .expect_err("the holder keeps it busy");
    assert_eq!(
        error.kind(),
        std::io::ErrorKind::ExecutableFileBusy,
        "{error}"
    );
    holder.kill().expect("kill the holder");
    holder.wait().expect("reap the holder");
    // Once the holder is gone the script runs. This test wrote it the
    // racy way on purpose, so a child another test thread is starting
    // right now may hold a copy for an instant: wait that out.
    let mut said = run(&path);
    for _ in 0..200 {
        match &said {
            Err(error) if error.kind() == std::io::ErrorKind::ExecutableFileBusy => {
                std::thread::sleep(std::time::Duration::from_millis(10));
                said = run(&path);
            }
            _ => break,
        }
    }
    assert_eq!(said.expect("runs once the holder is gone"), "ran\n");
}

/// The same hazard as it really happens: other threads start children
/// all the time while each round writes a fresh script and runs it at
/// once. None of the rounds may find the script busy.
#[test]
fn a_written_script_runs_at_once_while_other_threads_start_children() {
    let dir = tempfile::tempdir().expect("a scratch dir");
    let stop = Arc::new(AtomicBool::new(false));
    let forkers: Vec<_> = (0..3)
        .map(|_| {
            let stop = Arc::clone(&stop);
            std::thread::spawn(move || {
                let mut started = 0u32;
                while !stop.load(Ordering::Relaxed) {
                    Command::new("true").status().expect("a child");
                    started += 1;
                }
                started
            })
        })
        .collect();
    let mut failures = Vec::new();
    for round in 0..200 {
        let path = dir.path().join(format!("stub-{round}"));
        write_executable(&path, format!("#!/bin/sh\necho {round}\n")).expect("the stub");
        match run(&path) {
            Ok(said) => assert_eq!(said, format!("{round}\n")),
            Err(error) => failures.push(format!("round {round}: {error}")),
        }
    }
    stop.store(true, Ordering::Relaxed);
    let started: u32 = forkers
        .into_iter()
        .map(|t| t.join().expect("a forker"))
        .sum();
    assert!(started > 0, "the other threads started no children");
    assert!(failures.is_empty(), "{failures:#?}");
}

#[test]
fn the_script_has_the_exact_bytes_and_mode_0755_and_replaces_an_old_one() {
    let dir = tempfile::tempdir().expect("a scratch dir");
    let path = dir.path().join("stub");
    write_executable(&path, "#!/bin/sh\necho first\n").expect("the first stub");
    assert_eq!(
        std::fs::read(&path).expect("read back"),
        b"#!/bin/sh\necho first\n"
    );
    let mode = std::fs::metadata(&path).expect("stat").permissions().mode();
    assert_eq!(mode & 0o777, 0o755);
    assert_eq!(run(&path).expect("runs"), "first\n");

    // A rewritten stand-in runs its new contents, and no temporary file
    // is left beside it. Bytes that are not UTF-8 go through untouched.
    write_executable(&path, b"#!/bin/sh\necho second\n# \xff\n").expect("the second stub");
    assert_eq!(run(&path).expect("runs"), "second\n");
    assert_eq!(
        std::fs::read(&path).expect("read back"),
        b"#!/bin/sh\necho second\n# \xff\n"
    );
    let names: Vec<_> = std::fs::read_dir(dir.path())
        .expect("list")
        .map(|entry| entry.expect("an entry").file_name())
        .collect();
    assert_eq!(names, ["stub"], "only the stub is left");
}

#[test]
fn a_missing_directory_is_an_error_not_a_panic() {
    let dir = tempfile::tempdir().expect("a scratch dir");
    let path = dir.path().join("no-such-dir").join("stub");
    assert!(write_executable(&path, "#!/bin/sh\n").is_err());
    assert!(!dir.path().join("no-such-dir").exists());
}

/// A test may empty its own `PATH` to hide a tool before it writes a
/// stand-in: the writer then looks in the `PATH` the process started with,
/// before the system directories, and never in the current directory.
#[test]
fn an_emptied_path_falls_back_to_the_one_the_process_started_with() {
    let started = b"HOME=/home/dev\0PATH=/started/bin:/more/bin\0LANG=C\0";
    assert_eq!(
        child_path_from(OsString::new(), started),
        OsString::from("/started/bin:/more/bin:/usr/bin:/bin")
    );
    assert_eq!(
        child_path_from(OsString::from("/caller/bin"), started),
        OsString::from("/caller/bin:/started/bin:/more/bin:/usr/bin:/bin")
    );
    assert_eq!(
        child_path_from(OsString::new(), b"HOME=/home/dev\0"),
        OsString::from("/usr/bin:/bin")
    );
}

/// A process started with no `PATH` at all still gets its script, through
/// the system directories. Run in a child test process, since changing
/// `PATH` here would race the other tests. Where those directories hold no
/// `cat` (NixOS), the write must fail instead, saying why and leaving
/// nothing behind; the `PATH` handling is pinned above on every system.
#[test]
fn a_process_started_without_a_path_still_gets_its_script() {
    let fallback_has_cat = ["/usr/bin/cat", "/bin/cat"]
        .iter()
        .any(|cat| Path::new(cat).is_file());
    let dir = std::env::var_os("SCOOT_RT_EMPTY_PATH_DIR");
    if let Some(dir) = dir {
        let path = Path::new(&dir).join("stub");
        let written = write_executable(&path, "#!/bin/sh\necho alone\n");
        if fallback_has_cat {
            written.expect("the stub");
            assert_eq!(run(&path).expect("runs"), "alone\n");
        } else {
            let error = written.expect_err("no cat anywhere the writer looks");
            assert!(
                error.to_string().contains("writing"),
                "the error names the write: {error}"
            );
        }
        return;
    }
    let dir = tempfile::tempdir().expect("a scratch dir");
    let out = Command::new(std::env::current_exe().expect("the test binary"))
        .args([
            "--exact",
            "test_support::tests::a_process_started_without_a_path_still_gets_its_script",
        ])
        .env("PATH", "")
        .env("SCOOT_RT_EMPTY_PATH_DIR", dir.path())
        .output()
        .expect("the child test runs");
    assert!(out.status.success(), "{out:?}");
    assert!(
        String::from_utf8_lossy(&out.stdout).contains("1 passed"),
        "{out:?}"
    );
    let left: Vec<_> = std::fs::read_dir(dir.path())
        .expect("the scratch dir")
        .map(|entry| entry.expect("an entry").file_name())
        .collect();
    if fallback_has_cat {
        assert_eq!(left, ["stub"], "the child wrote the stub and nothing else");
    } else {
        assert!(left.is_empty(), "a failed write left {left:?} behind");
    }
}
