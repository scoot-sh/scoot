//! `LockedRegion` against the real kernel: the mapping's `VmFlags` and
//! `Locked:` in `/proc/self/smaps`, and the degrade path in a child
//! process that may not lock anything.

use std::process::Command;

use rustix::process::{Resource, Rlimit, getrlimit, setrlimit};
use rustix::thread::{CapabilitySet, capabilities, set_capabilities};

use super::LockedRegion;

/// The `/proc/self/smaps` block of the mapping holding `addr`, if any.
fn smaps_block(addr: usize) -> Option<String> {
    let smaps = std::fs::read_to_string("/proc/self/smaps").expect("/proc/self/smaps");
    let mut block: Option<String> = None;
    for line in smaps.lines() {
        let range = line
            .split_whitespace()
            .next()
            .and_then(|r| r.split_once('-'));
        let header = range.and_then(|(lo, hi)| {
            Some((
                usize::from_str_radix(lo, 16).ok()?,
                usize::from_str_radix(hi, 16).ok()?,
            ))
        });
        if let Some((lo, hi)) = header {
            if block.is_some() {
                return block;
            }
            if (lo..hi).contains(&addr) {
                block = Some(String::new());
            }
        }
        if let Some(block) = block.as_mut() {
            block.push_str(line);
            block.push('\n');
        }
    }
    block
}

fn field_kb(block: &str, name: &str) -> Option<u64> {
    block
        .lines()
        .find_map(|line| line.strip_prefix(name))
        .and_then(|rest| rest.split_whitespace().next())
        .and_then(|n| n.parse().ok())
}

fn vm_flags(block: &str) -> Vec<&str> {
    block
        .lines()
        .find_map(|line| line.strip_prefix("VmFlags:"))
        .map(|flags| flags.split_whitespace().collect())
        .unwrap_or_default()
}

/// Whether this process may lock `bytes` more: `CAP_IPC_LOCK` in effect,
/// or a soft `RLIMIT_MEMLOCK` with room for them.
fn may_lock(bytes: usize) -> bool {
    let caps = capabilities(None).expect("capget");
    if caps.effective.contains(CapabilitySet::IPC_LOCK) {
        return true;
    }
    let limit = getrlimit(Resource::Memlock);
    limit.current.is_none_or(|soft| soft >= bytes as u64)
}

#[test]
fn a_region_is_zeroed_writable_and_exactly_as_long_as_asked() {
    let mut region = LockedRegion::new(1000).expect("map");
    assert_eq!(region.len(), 1000);
    assert!(!region.is_empty());
    assert!(region.as_bytes().iter().all(|b| *b == 0));
    region.as_mut_bytes().fill(0x5A);
    assert!(region.as_bytes().iter().all(|b| *b == 0x5A));
    region.wipe();
    assert!(region.as_bytes().iter().all(|b| *b == 0));
}

#[test]
fn the_mapping_is_locked_and_left_out_of_core_dumps() {
    let page = rustix::param::page_size();
    assert!(
        may_lock(page),
        "premise: this process can lock a page (CAP_IPC_LOCK or RLIMIT_MEMLOCK >= {page})"
    );
    let mut region = LockedRegion::new(64).expect("map");
    region.as_mut_bytes()[0] = 1;
    assert!(region.is_locked());
    assert!(
        region.protection().is_complete(),
        "{:?}",
        region.protection()
    );
    let addr = region.as_bytes().as_ptr() as usize;
    let block = smaps_block(addr).expect("the region's mapping in smaps");
    // Printed for the record (`--no-capture`): the evidence a reviewer
    // reads, not only the assertions below.
    println!("smaps for the region at {addr:#x}:\n{block}");
    let flags = vm_flags(&block);
    assert!(
        flags.contains(&"dd"),
        "no `dd` (MADV_DONTDUMP) in {flags:?}"
    );
    assert!(flags.contains(&"lo"), "no `lo` (VM_LOCKED) in {flags:?}");
    assert!(
        flags.contains(&"wf"),
        "no `wf` (MADV_WIPEONFORK) in {flags:?}"
    );
    let locked_kb = field_kb(&block, "Locked:").expect("Locked: line");
    assert!(locked_kb > 0, "Locked: {locked_kb} kB");
}

#[test]
fn drop_releases_the_mapping() {
    // More regions than `vm.max_map_count` (65530 by default) allows at
    // once: if a drop leaked its mapping (or its lock, against the limit),
    // a later `new` would fail. Not a check of one address after the drop,
    // which a concurrent test's mapping may legitimately reuse.
    let max = std::fs::read_to_string("/proc/sys/vm/max_map_count")
        .ok()
        .and_then(|s| s.trim().parse::<usize>().ok())
        .unwrap_or(65530);
    for i in 0..max + 1000 {
        let mut region = LockedRegion::new(1).unwrap_or_else(|e| panic!("region {i}: {e}"));
        region.as_mut_bytes()[0] = 1;
    }
}

#[test]
fn zero_length_maps_nothing_and_works() {
    let mut region = LockedRegion::new(0).expect("empty");
    assert!(region.is_empty());
    assert!(region.as_bytes().is_empty());
    assert!(region.as_mut_bytes().is_empty());
    region.wipe();
    assert!(region.is_locked(), "nothing held is vacuously locked");
}

#[test]
fn an_overflowing_length_is_an_error_not_a_panic() {
    assert!(LockedRegion::new(usize::MAX).is_err());
}

/// The region crosses threads like a `Box<[u8]>` does.
const _: () = {
    const fn send_sync<T: Send + Sync>() {}
    send_sync::<LockedRegion>();
};

#[test]
fn a_region_moves_to_another_thread_and_back() {
    let mut region = LockedRegion::new(8).expect("map");
    region.as_mut_bytes().copy_from_slice(b"12345678");
    let region = std::thread::spawn(move || {
        assert_eq!(region.as_bytes(), b"12345678");
        region
    })
    .join()
    .expect("thread");
    assert_eq!(region.as_bytes(), b"12345678");
}

#[test]
fn debug_names_flags_only() {
    let mut region = LockedRegion::new(16).expect("map");
    region.as_mut_bytes().copy_from_slice(b"hunter2hunter2!!");
    let debug = format!("{region:?}");
    assert!(!debug.contains("hunter"), "{debug}");
    assert!(!debug.contains("104"), "{debug}"); // 'h' as a number
    assert!(debug.starts_with("LockedRegion"), "{debug}");
}

const CHILD: &str = "SCOOTBG_MEM_UNLOCKABLE_CHILD";

/// Re-runs the named test in a child process (`--exact`), where `body`
/// runs; the parent checks the child passed and really ran it.
fn in_child(path: &str, body: impl FnOnce()) {
    if std::env::var_os(CHILD).is_some() {
        body();
        return;
    }
    let name = path.split_once("::").map_or(path, |(_, rest)| rest);
    let exe = std::env::current_exe().expect("this test binary");
    let out = Command::new(exe)
        .args([name, "--exact", "--nocapture", "--test-threads=1"])
        .env(CHILD, "1")
        .output()
        .expect("re-run as a child");
    let stdout = String::from_utf8_lossy(&out.stdout);
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert!(
        out.status.success(),
        "child failed ({:?}):\n{stdout}\n{stderr}",
        out.status
    );
    assert!(stdout.contains("1 passed"), "child ran nothing:\n{stdout}");
    println!("{stdout}");
}

#[test]
fn a_refused_lock_degrades_to_an_unlocked_region() {
    in_child(
        concat!(
            module_path!(),
            "::a_refused_lock_degrades_to_an_unlocked_region"
        ),
        || {
            // Drop CAP_IPC_LOCK (root, or a container, has it; it bypasses
            // the limit), then allow no locked memory at all.
            let mut caps = capabilities(None).expect("capget");
            caps.effective.remove(CapabilitySet::IPC_LOCK);
            set_capabilities(None, caps).expect("capset");
            setrlimit(
                Resource::Memlock,
                Rlimit {
                    current: Some(0),
                    maximum: getrlimit(Resource::Memlock).maximum,
                },
            )
            .expect("setrlimit");
            assert!(!may_lock(1), "premise: nothing may be locked now");

            let mut region = LockedRegion::new(1024).expect("the mapping still succeeds");
            assert!(!region.is_locked(), "mlock should have been refused");
            let protection = region.protection();
            assert!(protection.dont_dump, "MADV_DONTDUMP needs no privilege");
            assert!(protection.wipe_on_fork, "MADV_WIPEONFORK needs none either");
            assert!(!protection.is_complete());
            region.as_mut_bytes()[..6].copy_from_slice(b"secret");
            assert_eq!(&region.as_bytes()[..6], b"secret");
            let addr = region.as_bytes().as_ptr() as usize;
            let block = smaps_block(addr).expect("mapping");
            println!("degraded region smaps:\n{block}");
            assert!(!vm_flags(&block).contains(&"lo"));
            assert!(vm_flags(&block).contains(&"wf"));
            assert_eq!(field_kb(&block, "Locked:"), Some(0));
            region.wipe();
            assert!(region.as_bytes().iter().all(|b| *b == 0));
            // Drop must not munlock what was never locked (it is skipped);
            // either way it must not fail or panic.
            drop(region);
        },
    );
}
