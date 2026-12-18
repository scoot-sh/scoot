use std::os::unix::fs::PermissionsExt as _;
use std::path::PathBuf;

use super::found;

fn file(dir: &std::path::Path, name: &str, mode: u32) -> PathBuf {
    let path = dir.join(name);
    std::fs::write(&path, "#!/bin/sh\n").unwrap();
    std::fs::set_permissions(&path, std::fs::Permissions::from_mode(mode)).unwrap();
    path
}

#[test]
fn a_name_is_looked_up_on_the_path_in_order() {
    let first = tempfile::tempdir().unwrap();
    let second = tempfile::tempdir().unwrap();
    file(second.path(), "sway", 0o755);
    let path = [first.path().to_path_buf(), second.path().to_path_buf()];
    assert!(found("sway", &path));
    assert!(
        found("sway --unsupported-gpu", &path),
        "only the first word counts"
    );
    assert!(!found("niri", &path));
    assert!(!found("sway", &[]), "no path, nothing found");
}

#[test]
fn a_path_is_checked_as_it_is() {
    let dir = tempfile::tempdir().unwrap();
    let run = file(dir.path(), "run", 0o755);
    assert!(found(run.to_str().unwrap(), &[]));
    assert!(!found(dir.path().join("missing").to_str().unwrap(), &[]));
    // A directory's execute bit is search, not run.
    assert!(!found(dir.path().to_str().unwrap(), &[]));
}

#[test]
fn a_file_without_the_execute_bit_is_not_found() {
    let dir = tempfile::tempdir().unwrap();
    let plain = file(dir.path(), "plain", 0o644);
    // Root may execute nothing without an execute bit either, so this
    // holds as root too.
    assert!(!found(plain.to_str().unwrap(), &[]));
    assert!(!found("plain", &[dir.path().to_path_buf()]));
}

#[test]
fn an_empty_value_names_nothing_and_counts_as_there() {
    assert!(found("", &[]));
    assert!(found("   ", &[]));
}
