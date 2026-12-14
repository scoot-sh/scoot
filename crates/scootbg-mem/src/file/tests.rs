use std::io::Write;

use rustix::fs::StatVfsMountFlags;

use super::{
    Identity, MAX_MAPPED, Premises, is_read_only_mount, map_if_read_only, may_map, reuse_or_map,
};

/// A scratch file under the target directory's temp, removed on drop.
struct Scratch(std::path::PathBuf);

impl Scratch {
    fn new(tag: &str, bytes: &[u8]) -> Self {
        let path =
            std::env::temp_dir().join(format!("scootbg-mem-file-{}-{tag}", std::process::id()));
        let mut file = std::fs::File::create(&path).unwrap();
        file.write_all(bytes).unwrap();
        Self(path)
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.0);
    }
}

fn on_read_only_mount(path: &std::path::Path) -> bool {
    let file = std::fs::File::open(path).unwrap();
    is_read_only_mount(&rustix::fs::fstatvfs(&file).unwrap().f_flag)
}

#[test]
fn a_file_on_a_writable_mount_is_not_mapped() {
    let scratch = Scratch::new("writable", b"font bytes");
    if on_read_only_mount(&scratch.0) {
        eprintln!("skipped -- the temp dir is on a read-only mount");
        return;
    }
    let file = std::fs::File::open(&scratch.0).unwrap();
    assert_eq!(map_if_read_only(&file, 1 << 20).unwrap(), None);
}

#[test]
fn a_directory_is_not_mapped() {
    let dir = std::fs::File::open(std::env::temp_dir()).unwrap();
    assert_eq!(map_if_read_only(&dir, 1 << 20).unwrap(), None);
}

/// A file that passes every premise: `/nix/store` where it is mounted
/// read-only (NixOS), whose files are root's and `0444`. Skipped elsewhere;
/// the mapping was also checked by hand on a read-only bind mount of a
/// root-owned `0444` copy (the PR's evidence).
#[test]
fn a_file_on_a_read_only_mount_is_mapped_whole() {
    let Some(path) = read_only_file() else {
        eprintln!("skipped -- no regular file on a read-only mount found");
        return;
    };
    let expected = std::fs::read(&path).unwrap();
    let file = std::fs::File::open(&path).unwrap();
    let len = expected.len() as u64;
    let mapped = map_if_read_only(&file, len)
        .unwrap()
        .expect("a file on a read-only mount is mapped");
    assert_eq!(mapped, &expected[..]);
    let again = std::fs::File::open(&path).unwrap();
    let again = map_if_read_only(&again, len)
        .unwrap()
        .expect("mapped again");
    assert!(
        std::ptr::eq(again, mapped),
        "a second load shares the first mapping"
    );
    let file = std::fs::File::open(&path).unwrap();
    assert_eq!(map_if_read_only(&file, len - 1).unwrap(), None);
}

fn read_only_file() -> Option<std::path::PathBuf> {
    let store = std::fs::read_dir("/nix/store").ok()?;
    for entry in store.filter_map(Result::ok).take(200) {
        let path = entry.path();
        let Ok(meta) = std::fs::metadata(&path) else {
            continue;
        };
        if meta.is_file() && meta.len() > 0 && meta.len() < (1 << 20) && on_read_only_mount(&path) {
            return Some(path);
        }
    }
    None
}

#[test]
fn the_read_only_flag_is_what_decides() {
    assert!(is_read_only_mount(&StatVfsMountFlags::RDONLY));
    assert!(is_read_only_mount(
        &(StatVfsMountFlags::RDONLY | StatVfsMountFlags::NOSUID)
    ));
    assert!(!is_read_only_mount(&StatVfsMountFlags::NOSUID));
    assert!(!is_read_only_mount(&StatVfsMountFlags::empty()));
}

/// Each premise is needed on its own: a read-only mount of a file someone
/// can write (the review's `SIGBUS`: a bind mount, `ProtectHome`, flatpak),
/// a file not root's, and a file with any write bit.
#[test]
fn every_premise_is_required() {
    let store = Premises {
        read_only_mount: true,
        owner: 0,
        mode: 0o100_444,
    };
    assert!(may_map(&store));
    assert!(may_map(&Premises {
        mode: 0o100_555,
        ..store
    }));
    assert!(may_map(&Premises {
        mode: 0o100_400,
        ..store
    }));
    assert!(!may_map(&Premises {
        read_only_mount: false,
        ..store
    }));
    // A user's file behind a read-only view of their home.
    assert!(!may_map(&Premises {
        owner: 1000,
        ..store
    }));
    for bits in [0o200, 0o020, 0o002, 0o644, 0o666, 0o755] {
        assert!(
            !may_map(&Premises {
                mode: 0o100_000 | bits,
                ..store
            }),
            "mode {bits:o}"
        );
    }
}

/// A file with no write bit on a writable mount is still read: the mode
/// alone is not enough (its owner can `chmod` it back and truncate it).
#[test]
fn an_unwritable_file_on_a_writable_mount_is_not_mapped() {
    let scratch = Scratch::new("readonly-mode", b"font bytes");
    if on_read_only_mount(&scratch.0) {
        eprintln!("skipped -- the temp dir is on a read-only mount");
        return;
    }
    let mut permissions = std::fs::metadata(&scratch.0).unwrap().permissions();
    std::os::unix::fs::PermissionsExt::set_mode(&mut permissions, 0o444);
    std::fs::set_permissions(&scratch.0, permissions).unwrap();
    let file = std::fs::File::open(&scratch.0).unwrap();
    assert_eq!(map_if_read_only(&file, 1 << 20).unwrap(), None);
}

/// A slice that lives for the test binary's life, standing in for a
/// mapping (`reuse_or_map` never touches the bytes).
fn leaked(len: usize) -> &'static [u8] {
    Box::leak(vec![7u8; len].into_boxed_slice())
}

fn identity(ino: u64, len: usize) -> Identity {
    Identity { dev: 1, ino, len }
}

/// Loading a font again (a stack that dropped its text at idle, a
/// re-theme) must not leave one more mapping behind each time: the same
/// file is mapped once, and every later load gets that mapping.
#[test]
fn the_same_file_is_mapped_once_and_shared_by_every_load() {
    let mut mapped = Vec::new();
    let first = leaked(16);
    let got = reuse_or_map(&mut mapped, identity(5, 16), || Ok(first)).unwrap();
    assert!(std::ptr::eq(got.unwrap(), first));
    for _ in 0..3 {
        let again = reuse_or_map(&mut mapped, identity(5, 16), || {
            panic!("the same file is mapped again")
        })
        .unwrap();
        assert!(std::ptr::eq(again.unwrap(), first));
    }
    assert_eq!(mapped.len(), 1);
}

/// A file of another size (rewritten by its root owner) or another inode
/// is another mapping: the old one never covers bytes past its end.
#[test]
fn another_file_or_size_is_mapped_afresh() {
    let mut mapped = Vec::new();
    let first = leaked(16);
    reuse_or_map(&mut mapped, identity(5, 16), || Ok(first)).unwrap();
    let longer = leaked(32);
    let got = reuse_or_map(&mut mapped, identity(5, 32), || Ok(longer)).unwrap();
    assert!(std::ptr::eq(got.unwrap(), longer));
    let other = leaked(16);
    let got = reuse_or_map(
        &mut mapped,
        Identity {
            dev: 2,
            ..identity(5, 16)
        },
        || Ok(other),
    )
    .unwrap();
    assert!(std::ptr::eq(got.unwrap(), other));
    assert_eq!(mapped.len(), 3);
}

/// The registry is bounded: past [`MAX_MAPPED`] distinct files nothing
/// new is mapped (the caller reads the file instead), and the files
/// already mapped are still shared.
#[test]
fn past_the_cap_a_new_file_is_not_mapped_and_the_caller_reads_it() {
    let mut mapped = Vec::new();
    let mut slices = Vec::new();
    for ino in 0..MAX_MAPPED as u64 {
        let slice = leaked(8);
        slices.push(slice);
        reuse_or_map(&mut mapped, identity(ino, 8), || Ok(slice)).unwrap();
    }
    let past = reuse_or_map(&mut mapped, identity(u64::MAX, 8), || {
        panic!("mapped past the cap")
    })
    .unwrap();
    assert_eq!(past, None);
    assert_eq!(mapped.len(), MAX_MAPPED);
    let kept = reuse_or_map(&mut mapped, identity(0, 8), || panic!("mapped again")).unwrap();
    assert!(std::ptr::eq(kept.unwrap(), slices[0]));
}

/// A failed `mmap` is the caller's error and records nothing.
#[test]
fn a_failed_mapping_is_an_error_and_not_remembered() {
    let mut mapped = Vec::new();
    let error = reuse_or_map(&mut mapped, identity(5, 16), || {
        Err(std::io::Error::from_raw_os_error(12))
    });
    assert!(error.is_err());
    assert!(mapped.is_empty());
}
