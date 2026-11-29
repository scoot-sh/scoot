//! The source-window match: ancestry, the `/proc` stat line, the
//! `windows` reply, the pick, and the focus request's wire form.

use super::*;
use serde_json::json;

fn window(id: u64, pid: Option<u32>, app_id: &str, focused: bool) -> Window {
    Window {
        id,
        pid,
        app_id: app_id.to_owned(),
        focused,
        output: 1,
        workspace: 0,
        floating: false,
        x: id as i64 * 100,
    }
}

#[test]
fn the_parent_is_read_past_a_command_with_spaces_and_parentheses() {
    assert_eq!(parent_of("4242 (foot) S 17 4242 ..."), Some(17));
    assert_eq!(parent_of("4242 (a (b) c) R 99 1 2"), Some(99));
    assert_eq!(parent_of("garbage"), None);
    assert_eq!(parent_of("1 (x)"), None);
    assert_eq!(parent_of("1 (x) S notanumber"), None);
}

#[test]
fn ancestry_walks_up_to_init_bounded_and_loop_safe() {
    // 30 -> 20 -> 10 -> 1
    let parents = |pid| match pid {
        30 => Some(20),
        20 => Some(10),
        10 => Some(1),
        _ => None,
    };
    assert_eq!(ancestry_with(30, parents), [30, 20, 10]);
    // A loop stops at the first repeat.
    assert_eq!(
        ancestry_with(5, |pid| Some(if pid == 5 { 6 } else { 5 })),
        [5, 6]
    );
    // Deep chains stop at MAX_DEPTH.
    assert_eq!(ancestry_with(1000, |pid| Some(pid - 1)).len(), MAX_DEPTH);
    // Gone, init or nothing: empty or short.
    assert!(ancestry_with(1, |_| Some(0)).is_empty());
    assert!(ancestry_with(0, |_| Some(0)).is_empty());
    assert_eq!(ancestry_with(77, |_| None), [77]);
    // The live process table: this test's own process heads its chain.
    assert_eq!(
        ancestry(std::process::id()).first(),
        Some(&std::process::id())
    );
}

#[test]
fn the_windows_reply_reads_what_a_match_needs_and_skips_the_malformed() {
    let reply = json!({
        "type": "windows",
        "windows": [
            {"id": 3, "app_id": "foot", "pid": 400, "focused": true},
            {"id": 4, "app_id": "firefox"},
            {"id": "bad", "app_id": "x"},
            {"id": 5, "app_id": "big", "pid": 99999999999u64},
        ]
    });
    let read = windows_of(&reply);
    let ids: Vec<(u64, Option<u32>, &str, bool)> = read
        .iter()
        .map(|w| (w.id, w.pid, w.app_id.as_str(), w.focused))
        .collect();
    assert_eq!(
        ids,
        [
            (3, Some(400), "foot", true),
            (4, None, "firefox", false),
            (5, None, "big", false),
        ]
    );
    assert!(windows_of(&json!({"type": "error"})).is_empty());
}

#[test]
fn the_nearest_ancestor_wins_then_names_then_focus_then_age() {
    let windows = [
        window(1, Some(100), "foot", false),
        window(2, Some(200), "org.gnome.Nautilus", false),
        window(3, Some(100), "foot", true),
        window(4, Some(300), "Firefox", false),
    ];
    // notify-send (pid 900) run from foot (100): the focused foot window.
    assert_eq!(pick(&windows, &[900, 100, 50], &[]), Some(3));
    // The sender itself owns a window: it beats a farther ancestor.
    assert_eq!(pick(&windows, &[300, 100], &[]), Some(4));
    // No pid match: names, case-insensitive and by the reverse-DNS tail.
    assert_eq!(pick(&windows, &[900], &["", "nautilus"]), Some(2));
    assert_eq!(pick(&windows, &[], &["firefox"]), Some(4));
    assert_eq!(pick(&windows, &[], &["org.mozilla.firefox"]), Some(4));
    // Several by name, none focused: the oldest.
    let two = [window(9, None, "mpv", false), window(7, None, "mpv", false)];
    assert_eq!(pick(&two, &[], &["mpv"]), Some(7));
    // Nothing matches.
    assert_eq!(pick(&windows, &[1], &["gimp"]), None);
    assert_eq!(pick(&[], &[100], &["foot"]), None);
    // An empty app_id never matches an empty or blank name.
    assert_eq!(pick(&[window(1, None, "", false)], &[], &["", " "]), None);
}

#[test]
fn the_focus_line_is_what_scoot_ipc_encodes() {
    let ours: serde_json::Value = serde_json::from_str(focus_line(42).trim_end()).unwrap();
    let theirs = serde_json::to_value(scoot_ipc::Request::Action(
        scoot_ipc::Action::FocusWindowId { id: 42 },
    ))
    .unwrap();
    assert_eq!(ours, theirs);
    let windows = serde_json::to_value(scoot_ipc::Request::Windows).unwrap();
    assert_eq!(windows, json!({"type": "windows"}));
}

#[test]
fn without_scoot_the_focus_is_none_not_an_error() {
    let missing = std::env::temp_dir().join(format!(
        "scootnotify-origin-absent-{}.sock",
        std::process::id()
    ));
    assert_eq!(focus_source_at(&missing, None, &[1], &["foot"]), None);
}

/// A stand-in scoot on a real socket: it answers `windows` with `reply`,
/// then records the next request line and answers `answer`.
fn fake_scoot(
    tag: &str,
    reply: Value,
    answer: Value,
) -> (std::path::PathBuf, std::thread::JoinHandle<Vec<String>>) {
    use std::os::unix::net::UnixListener;
    let path = std::env::temp_dir().join(format!(
        "scootnotify-origin-{tag}-{}.sock",
        std::process::id()
    ));
    let _ = std::fs::remove_file(&path);
    let listener = UnixListener::bind(&path).unwrap();
    let handle = std::thread::spawn(move || {
        let mut seen = Vec::new();
        for answer in [reply, answer] {
            let Ok((stream, _)) = listener.accept() else {
                break;
            };
            let mut line = String::new();
            let _ = BufReader::new(&stream).read_line(&mut line);
            if line.is_empty() {
                // A connection that asked nothing: the release below.
                continue;
            }
            seen.push(line.trim_end().to_owned());
            let mut out = serde_json::to_string(&answer).unwrap();
            out.push('\n');
            let _ = (&stream).write_all(out.as_bytes());
        }
        seen
    });
    (path, handle)
}

#[test]
fn a_click_focuses_the_matched_window_through_scoot() {
    let windows = json!({"type": "windows", "windows": [
        {"id": 11, "app_id": "firefox", "pid": 1, "focused": true},
        {"id": 12, "app_id": "foot", "pid": 4242, "focused": false},
    ]});
    let (path, scoot) = fake_scoot("hit", windows, json!({"type": "ok"}));
    assert_eq!(
        focus_source_at(&path, None, &[9000, 4242], &["notify-send"]),
        Some(12)
    );
    let seen = scoot.join().unwrap();
    assert_eq!(seen[0], r#"{"type":"windows"}"#);
    assert_eq!(seen[1], focus_line(12).trim_end());
    let _ = std::fs::remove_file(&path);
}

#[test]
fn no_match_sends_no_focus_and_a_refused_focus_is_none() {
    let windows = json!({"type": "windows", "windows": [{"id": 1, "app_id": "mpv"}]});
    let (path, scoot) = fake_scoot("miss", windows.clone(), json!({"type": "ok"}));
    assert_eq!(focus_source_at(&path, None, &[4242], &["foot"]), None);
    // Only the windows request was made; release the stand-in's second accept.
    drop(UnixStream::connect(&path));
    let seen = scoot.join().unwrap();
    assert_eq!(seen.len(), 1, "{seen:?}");
    let _ = std::fs::remove_file(&path);
    let (path, scoot) = fake_scoot(
        "refused",
        windows,
        json!({"type": "error", "message": "gone"}),
    );
    assert_eq!(focus_source_at(&path, None, &[], &["mpv"]), None);
    let _ = scoot.join();
    let _ = std::fs::remove_file(&path);
}

#[test]
fn the_column_counts_tiled_windows_left_to_right_on_their_workspace() {
    let tiled = |id, x, workspace| Window {
        x,
        workspace,
        ..window(id, None, "a", false)
    };
    let windows = [
        tiled(1, -500, 0),
        tiled(2, 300, 0),
        // Stacked in the same column as 2: the same left edge.
        tiled(3, 300, 0),
        tiled(4, 1100, 0),
        tiled(5, 0, 1),
        Window {
            floating: true,
            ..tiled(6, 700, 0)
        },
    ];
    assert_eq!(
        column_of(&windows, &windows[0]),
        1,
        "scrolled past the left edge"
    );
    assert_eq!(column_of(&windows, &windows[1]), 2);
    assert_eq!(column_of(&windows, &windows[2]), 2);
    assert_eq!(column_of(&windows, &windows[3]), 3);
    assert_eq!(column_of(&windows, &windows[4]), 1, "another workspace");
    assert_eq!(column_of(&windows, &windows[5]), 0, "floating");
}

#[test]
fn locate_finds_the_window_and_its_column_and_a_click_prefers_it() {
    let windows = json!({"type": "windows", "windows": [
        {"id": 11, "app_id": "foot", "pid": 7, "output": 1, "workspace": 0, "rect": {"x": 0}},
        {"id": 12, "app_id": "foot", "pid": 4242, "output": 1, "workspace": 0, "rect": {"x": 800}},
    ]});
    let (path, scoot) = fake_scoot("locate", windows.clone(), json!({"type": "ok"}));
    assert_eq!(
        locate_at(&path, &[9000, 4242], &[]),
        Some(Source {
            window: 12,
            column: 2
        })
    );
    drop(UnixStream::connect(&path));
    let _ = scoot.join();
    let _ = std::fs::remove_file(&path);
    // A click with the source known focuses it even when the chain would
    // pick another window, and falls back to the chain once it is gone.
    let (path, scoot) = fake_scoot("known", windows.clone(), json!({"type": "ok"}));
    let known = Some(Source {
        window: 11,
        column: 1,
    });
    assert_eq!(focus_source_at(&path, known, &[4242], &[]), Some(11));
    let _ = scoot.join();
    let _ = std::fs::remove_file(&path);
    let (path, scoot) = fake_scoot("gone", windows, json!({"type": "ok"}));
    let gone = Some(Source {
        window: 99,
        column: 4,
    });
    assert_eq!(focus_source_at(&path, gone, &[4242], &[]), Some(12));
    let _ = scoot.join();
    let _ = std::fs::remove_file(&path);
}
