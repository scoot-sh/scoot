use std::ffi::{CStr, CString};
use std::os::unix::fs::PermissionsExt;
use std::path::PathBuf;

use super::mem::{SecretBuf, wipe};
use super::pam::{self, NoteKind, PAM_MAX_NUM_MSG, converse_for_test};
use super::passwd::{self, full_name};

#[test]
fn a_secret_buffer_starts_zeroed_and_is_its_asked_size() {
    let buf = SecretBuf::new(1000).unwrap();
    assert_eq!(buf.len(), 1000);
    assert!(buf.as_slice().iter().all(|&b| b == 0));
}

#[test]
fn a_zero_length_secret_buffer_still_holds_one_byte() {
    let buf = SecretBuf::new(0).unwrap();
    assert_eq!(buf.len(), 1);
}

#[test]
fn wipe_zeroes_every_byte() {
    let mut buf = SecretBuf::new(64).unwrap();
    buf.as_mut_slice().fill(0xa5);
    buf.wipe();
    assert!(buf.as_slice().iter().all(|&b| b == 0));
    let mut stack = [7u8; 33];
    wipe(&mut stack);
    assert_eq!(stack, [0u8; 33]);
}

#[test]
fn a_leaked_buffer_is_the_same_memory_and_wipes() {
    let buf = SecretBuf::new(16).unwrap();
    let slice = buf.leak();
    assert_eq!(slice.len(), 16);
    slice[0] = 1;
    wipe(slice);
    assert!(slice.iter().all(|&b| b == 0));
}

#[test]
fn the_debug_form_never_prints_the_bytes() {
    let mut buf = SecretBuf::new(8).unwrap();
    buf.as_mut_slice().copy_from_slice(b"hunter22");
    let shown = format!("{buf:?}");
    assert!(!shown.contains("hunter"), "{shown}");
    assert!(!shown.contains("104"), "{shown}");
}

/// The `VmFlags` of the mapping holding `addr`, from /proc/self/smaps.
fn vm_flags(addr: usize) -> Option<String> {
    let smaps = std::fs::read_to_string("/proc/self/smaps").ok()?;
    let mut lines = smaps.lines();
    while let Some(line) = lines.next() {
        let Some((range, _)) = line.split_once(' ') else {
            continue;
        };
        let Some((lo, hi)) = range.split_once('-') else {
            continue;
        };
        let (Ok(lo), Ok(hi)) = (usize::from_str_radix(lo, 16), usize::from_str_radix(hi, 16))
        else {
            continue;
        };
        if (lo..hi).contains(&addr) {
            return lines
                .by_ref()
                .find_map(|l| l.strip_prefix("VmFlags:").map(str::to_owned));
        }
    }
    None
}

#[test]
fn the_secret_pages_stay_out_of_core_dumps_and_forks() {
    let buf = SecretBuf::new(4096).unwrap();
    let flags = vm_flags(buf.as_slice().as_ptr() as usize).expect("the mapping is in smaps");
    let flags: Vec<&str> = flags.split_whitespace().collect();
    assert!(flags.contains(&"dd"), "MADV_DONTDUMP: {flags:?}");
    assert!(flags.contains(&"wf"), "MADV_WIPEONFORK: {flags:?}");
}

fn no_notes() -> impl FnMut(NoteKind, &[u8]) {
    |_: NoteKind, _: &[u8]| {}
}

#[test]
fn an_echo_off_prompt_is_answered_with_the_secret() {
    let mut sink = no_notes();
    let (code, replies) = converse_for_test(
        &[(pam::PAM_PROMPT_ECHO_OFF, Some(c"Password: "))],
        1,
        Some(b"hunter2"),
        &mut sink,
    );
    assert_eq!(code, pam::PAM_SUCCESS);
    assert_eq!(replies, Some(vec![Some(b"hunter2".to_vec())]));
}

#[test]
fn every_echo_off_prompt_gets_the_secret_and_messages_get_none() {
    let mut notes = Vec::new();
    let mut sink = |kind: NoteKind, bytes: &[u8]| notes.push((kind, bytes.to_vec()));
    let (code, replies) = converse_for_test(
        &[
            (pam::PAM_TEXT_INFO, Some(c"Place your finger")),
            (pam::PAM_PROMPT_ECHO_OFF, Some(c"Password: ")),
            (pam::PAM_ERROR_MSG, Some(c"bad\nthing")),
            (pam::PAM_PROMPT_ECHO_OFF, Some(c"Again: ")),
            (pam::PAM_ERROR_MSG, None),
        ],
        5,
        Some(b"pw"),
        &mut sink,
    );
    assert_eq!(code, pam::PAM_SUCCESS);
    assert_eq!(
        replies,
        Some(vec![
            None,
            Some(b"pw".to_vec()),
            None,
            Some(b"pw".to_vec()),
            None
        ])
    );
    assert_eq!(
        notes,
        vec![
            (NoteKind::Info, b"Place your finger".to_vec()),
            (NoteKind::Error, b"bad\nthing".to_vec()),
            (NoteKind::Error, Vec::new()),
        ]
    );
}

#[test]
fn an_echo_on_prompt_fails_the_conversation_and_says_so() {
    let mut notes = Vec::new();
    let mut sink = |kind: NoteKind, _: &[u8]| notes.push(kind);
    let (code, replies) = converse_for_test(
        &[
            (pam::PAM_PROMPT_ECHO_OFF, Some(c"Password: ")),
            (pam::PAM_PROMPT_ECHO_ON, Some(c"Login: ")),
        ],
        2,
        Some(b"pw"),
        &mut sink,
    );
    assert_eq!(code, pam::PAM_CONV_ERR);
    // Nothing is handed back: the password reply already made is wiped
    // and freed, and `*resp` stays null.
    assert_eq!(replies, None);
    assert_eq!(notes, vec![NoteKind::Unanswerable]);
}

#[test]
fn message_counts_outside_the_bounds_are_refused_before_reading() {
    let mut sink = no_notes();
    for count in [0, -1, i32::MIN, PAM_MAX_NUM_MSG + 1, i32::MAX] {
        let (code, replies) = converse_for_test(&[], count, Some(b"pw"), &mut sink);
        assert_eq!(code, pam::PAM_CONV_ERR, "num_msg {count}");
        assert_eq!(replies, None);
    }
}

#[test]
fn the_maximum_message_count_is_answered() {
    let mut sink = no_notes();
    let messages: Vec<_> = (0..PAM_MAX_NUM_MSG)
        .map(|_| (pam::PAM_PROMPT_ECHO_OFF, Some(c"Password: ")))
        .collect();
    let (code, replies) = converse_for_test(&messages, PAM_MAX_NUM_MSG, Some(b"x"), &mut sink);
    assert_eq!(code, pam::PAM_SUCCESS);
    assert_eq!(replies.map(|r| r.len()), Some(PAM_MAX_NUM_MSG as usize));
}

#[test]
fn an_unknown_style_fails_the_conversation() {
    let mut sink = no_notes();
    let (code, replies) = converse_for_test(&[(99, Some(c"?"))], 1, Some(b"pw"), &mut sink);
    assert_eq!(code, pam::PAM_CONV_ERR);
    assert_eq!(replies, None);
}

#[test]
fn a_prompt_after_the_secret_is_spent_is_not_answered() {
    let mut sink = no_notes();
    let (code, replies) = converse_for_test(
        &[(pam::PAM_PROMPT_ECHO_OFF, Some(c"Password: "))],
        1,
        None,
        &mut sink,
    );
    assert_eq!(code, pam::PAM_CONV_ERR);
    assert_eq!(replies, None);
}

#[test]
fn a_secret_with_a_nul_byte_is_refused_not_truncated() {
    let mut sink = no_notes();
    let (code, replies) = converse_for_test(
        &[(pam::PAM_PROMPT_ECHO_OFF, Some(c"Password: "))],
        1,
        Some(b"ab\0cd"),
        &mut sink,
    );
    assert_eq!(code, pam::PAM_CONV_ERR);
    assert_eq!(replies, None);
}

#[test]
fn a_long_message_is_read_only_up_to_the_cap() {
    let mut seen = 0;
    let mut sink = |_: NoteKind, bytes: &[u8]| seen = bytes.len();
    let long = CString::new(vec![b'a'; 4000]).unwrap();
    let (code, _) = converse_for_test(&[(pam::PAM_TEXT_INFO, Some(&long))], 1, None, &mut sink);
    assert_eq!(code, pam::PAM_SUCCESS);
    assert_eq!(seen, pam::MAX_NOTE_BYTES);
}

#[test]
fn the_gecos_full_name_is_its_first_field_cleaned() {
    assert_eq!(
        full_name(b"Ada Lovelace,Room 1,555,,"),
        Some("Ada Lovelace".into())
    );
    assert_eq!(full_name(b"  Ada \x1b[31m ,x"), Some("Ada [31m".into()));
    assert_eq!(full_name(b""), None);
    assert_eq!(full_name(b",,,"), None);
    assert_eq!(full_name(&[0xff, b'a']), Some("\u{fffd}a".into()));
    assert_eq!(full_name(&[b'x'; 500]).map(|s| s.len()), Some(64));
}

#[test]
fn the_current_account_is_found_by_uid() {
    let uid = rustix::process::getuid().as_raw();
    let account = passwd::lookup(uid).unwrap();
    assert!(!account.login.as_bytes().is_empty());
}

#[test]
fn an_unknown_uid_is_an_error_not_a_panic() {
    assert!(passwd::lookup(u32::MAX - 7).is_err());
}

/// The directory of the PAM modules beside the libpam this process
/// loaded: what a test service file names its modules by.
fn pam_module_dir() -> Option<PathBuf> {
    let maps = std::fs::read_to_string("/proc/self/maps").ok()?;
    let lib = maps
        .lines()
        .filter_map(|line| line.split_whitespace().nth(5))
        .find(|path| path.contains("libpam.so"))?;
    let dir = std::path::Path::new(lib).parent()?.join("security");
    dir.join("pam_permit.so").is_file().then_some(dir)
}

/// A scratch directory for one service file `test` with `body`, plus the
/// directory as a C string.
fn service(tag: &str, body: &str) -> (PathBuf, CString) {
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let dir = std::env::temp_dir().join(format!(
        "scootlock-pam-{}-{tag}-{nanos}",
        std::process::id()
    ));
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("test"), body).unwrap();
    let confdir = CString::new(dir.as_os_str().as_encoded_bytes()).unwrap();
    (dir, confdir)
}

fn login() -> CString {
    passwd::lookup(rustix::process::getuid().as_raw())
        .unwrap()
        .login
}

macro_rules! need_modules {
    () => {
        match pam_module_dir() {
            Some(dir) => dir,
            None => {
                assert!(
                    std::env::var_os("SCOOTLOCK_REQUIRE_PAM").is_none(),
                    "SCOOTLOCK_REQUIRE_PAM is set but no PAM modules sit beside the loaded libpam"
                );
                eprintln!("skipped -- no PAM modules beside the loaded libpam");
                return;
            }
        }
    };
}

#[test]
fn pam_permit_accepts_and_pam_deny_refuses() {
    let modules = need_modules!();
    let m = modules.display();
    let (dir, confdir) = service(
        "permit",
        &format!("auth required {m}/pam_permit.so\naccount required {m}/pam_permit.so\n"),
    );
    let mut sink = no_notes();
    let verdict = pam::check(c"test", &login(), Some(&confdir), b"anything", &mut sink);
    assert!(
        matches!(verdict, pam::Verdict::Accepted { .. }),
        "{verdict:?}"
    );
    std::fs::remove_dir_all(dir).unwrap();

    let (dir, confdir) = service(
        "deny",
        &format!("auth required {m}/pam_deny.so\naccount required {m}/pam_permit.so\n"),
    );
    let verdict = pam::check(c"test", &login(), Some(&confdir), b"anything", &mut sink);
    assert!(
        matches!(
            verdict,
            pam::Verdict::Refused {
                step: pam::Step::Authenticate,
                ..
            }
        ),
        "{verdict:?}"
    );
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn an_account_refusal_after_a_good_password_is_still_a_refusal() {
    let modules = need_modules!();
    let m = modules.display();
    let (dir, confdir) = service(
        "acct",
        &format!("auth required {m}/pam_permit.so\naccount required {m}/pam_deny.so\n"),
    );
    let mut sink = no_notes();
    let verdict = pam::check(c"test", &login(), Some(&confdir), b"pw", &mut sink);
    assert!(
        matches!(
            verdict,
            pam::Verdict::Refused {
                step: pam::Step::Account,
                ..
            }
        ),
        "{verdict:?}"
    );
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn a_missing_service_file_refuses() {
    // An empty confdir: no `test`, no `other`.
    let (dir, confdir) = service("missing", "");
    std::fs::remove_file(dir.join("test")).unwrap();
    let mut sink = no_notes();
    let verdict = pam::check(c"test", &login(), Some(&confdir), b"pw", &mut sink);
    assert!(
        matches!(verdict, pam::Verdict::Refused { .. }),
        "{verdict:?}"
    );
    std::fs::remove_dir_all(dir).unwrap();
}

/// A `pam_exec expose_authtok` service checking for `password`: the
/// module asks through the conversation (ECHO_OFF) and hands the answer
/// to a script on stdin, the path a password takes into `pam_unix`,
/// checked without a shadow file. `None` when there is no bash.
pub(crate) fn exec_service(
    modules: &std::path::Path,
    password: &str,
) -> Option<(PathBuf, CString)> {
    let bash = ["/bin/bash", "/usr/bin/bash"]
        .into_iter()
        .map(PathBuf::from)
        .find(|p| p.is_file())
        .or_else(|| {
            std::env::split_paths(&std::env::var_os("PATH")?)
                .map(|d| d.join("bash"))
                .find(|p| p.is_file())
        })?;
    let m = modules.display();
    let (dir, confdir) = service("exec", "");
    let script = dir.join("check.sh");
    std::fs::write(
        &script,
        format!(
            "#!{}\nIFS= read -r -d '' pw\n[ \"$pw\" = '{password}' ]\n",
            bash.display()
        ),
    )
    .unwrap();
    std::fs::set_permissions(&script, std::fs::Permissions::from_mode(0o755)).unwrap();
    std::fs::write(
        dir.join("test"),
        format!(
            "auth required {m}/pam_exec.so expose_authtok quiet {}\n\
             account required {m}/pam_permit.so\n",
            script.display()
        ),
    )
    .unwrap();
    Some((dir, confdir))
}

#[test]
fn the_password_reaches_a_module_through_the_conversation() {
    let modules = need_modules!();
    let Some((dir, confdir)) = exec_service(&modules, "correct horse") else {
        eprintln!("skipped -- no bash");
        return;
    };
    let mut sink = no_notes();
    let good = pam::check(
        c"test",
        &login(),
        Some(&confdir),
        b"correct horse",
        &mut sink,
    );
    assert!(matches!(good, pam::Verdict::Accepted { .. }), "{good:?}");
    let bad = pam::check(c"test", &login(), Some(&confdir), b"wrong", &mut sink);
    assert!(matches!(bad, pam::Verdict::Refused { .. }), "{bad:?}");
    let empty = pam::check(c"test", &login(), Some(&confdir), b"", &mut sink);
    assert!(matches!(empty, pam::Verdict::Refused { .. }), "{empty:?}");
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn the_service_name_is_scootlock() {
    let name: &CStr = crate::auth::PAM_SERVICE;
    assert_eq!(name, c"scootlock");
}

mod ready_fd {
    use std::io::Read;
    use std::os::fd::IntoRawFd;

    use super::super::ready::{ReadyFd, TakeError};

    fn pipe() -> (std::io::PipeReader, std::io::PipeWriter) {
        std::io::pipe().unwrap()
    }

    #[test]
    fn a_taken_ready_fd_is_close_on_exec() {
        let (_reader, writer) = pipe();
        // A pipe end std made is already close-on-exec: clear it, as an
        // inherited descriptor arrives.
        rustix::io::fcntl_setfd(&writer, rustix::io::FdFlags::empty()).unwrap();
        let ready = ReadyFd::take(writer.into_raw_fd()).unwrap();
        assert!(ready.is_close_on_exec());
    }

    #[test]
    fn signalling_writes_one_newline_then_closes() {
        let (mut reader, writer) = pipe();
        let ready = ReadyFd::take(writer.into_raw_fd()).unwrap();
        ready.signal();
        let mut got = Vec::new();
        // EOF arrives only once the descriptor is closed.
        reader.read_to_end(&mut got).unwrap();
        assert_eq!(got, b"\n");
    }

    #[test]
    fn signalling_a_reader_that_has_gone_is_harmless() {
        let (reader, writer) = pipe();
        drop(reader);
        let ready = ReadyFd::take(writer.into_raw_fd()).unwrap();
        // EPIPE (SIGPIPE is ignored by the Rust runtime): no panic, no exit.
        ready.signal();
    }

    #[test]
    fn a_ready_fd_below_three_is_refused() {
        for raw in [-1, 0, 1, 2] {
            assert!(
                matches!(ReadyFd::take(raw), Err(TakeError::Stdio(_))),
                "{raw}"
            );
        }
    }

    #[test]
    fn a_ready_fd_that_is_not_open_is_refused() {
        // Past any RLIMIT_NOFILE: never open, so no other test's
        // descriptor can be taken by mistake.
        assert!(matches!(
            ReadyFd::take(1 << 30),
            Err(TakeError::NotOpen(_, _))
        ));
    }

    #[test]
    fn a_read_only_ready_fd_is_refused() {
        let (reader, _writer) = pipe();
        assert!(matches!(
            ReadyFd::take(reader.into_raw_fd()),
            Err(TakeError::NotWritable(_))
        ));
    }
}
