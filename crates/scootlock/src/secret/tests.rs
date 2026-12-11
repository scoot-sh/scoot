use scootui::entry::{PasswordEntry, SecretProtection, SecretStorage};

use super::{MAX_SECRET_BYTES, NoRegion, locked, require_region, weakness};

/// The `VmFlags` of the mapping holding `addr`, from /proc/self/smaps.
fn vm_flags(addr: usize) -> Option<Vec<String>> {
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
            return lines.by_ref().find_map(|l| {
                l.strip_prefix("VmFlags:")
                    .map(|f| f.split_whitespace().map(str::to_owned).collect())
            });
        }
    }
    None
}

#[test]
fn the_password_lives_in_a_mapped_region_of_the_full_capacity() {
    let buf = locked(MAX_SECRET_BYTES).unwrap();
    assert_eq!(buf.protection().storage, SecretStorage::Region);
    assert_eq!(buf.capacity(), MAX_SECRET_BYTES);
    assert!(buf.as_bytes().iter().all(|&b| b == 0), "starts zeroed");
}

#[test]
fn the_secret_pages_stay_out_of_swap_core_dumps_and_forks() {
    let buf = locked(MAX_SECRET_BYTES).unwrap();
    let protection = buf.protection();
    let flags = vm_flags(buf.as_bytes().as_ptr() as usize).expect("the mapping is in smaps");
    assert!(flags.iter().any(|f| f == "dd"), "MADV_DONTDUMP: {flags:?}");
    assert!(
        flags.iter().any(|f| f == "wf"),
        "MADV_WIPEONFORK: {flags:?}"
    );
    assert!(protection.dont_dump && protection.wipe_on_fork);
    // mlock can be refused (RLIMIT_MEMLOCK); the flag says whether it
    // held, and the kernel's own view must agree with it.
    assert_eq!(
        flags.iter().any(|f| f == "lo"),
        protection.locked,
        "VmFlags {flags:?} against {protection:?}"
    );
}

#[test]
fn the_field_types_into_the_locked_region() {
    let mut entry = PasswordEntry::new(locked(MAX_SECRET_BYTES).unwrap());
    entry.insert_text("hunter2");
    let at = entry.secret_bytes().as_ptr() as usize;
    let flags = vm_flags(at).expect("the field's bytes are in a mapping");
    assert!(flags.iter().any(|f| f == "dd"), "{flags:?}");
    assert_eq!(entry.secret_bytes(), b"hunter2");
    entry.clear();
    assert!(entry.secret_bytes().is_empty());
}

#[test]
fn a_heap_buffer_is_refused_so_scootlock_does_not_start() {
    for storage in [SecretStorage::Heap, SecretStorage::HeapFallback] {
        let protection = SecretProtection {
            storage,
            locked: false,
            dont_dump: false,
            wipe_on_fork: false,
        };
        assert_eq!(require_region(protection), Err(NoRegion));
    }
    let region = SecretProtection {
        storage: SecretStorage::Region,
        locked: false,
        dont_dump: true,
        wipe_on_fork: true,
    };
    assert_eq!(require_region(region), Ok(()));
}

#[test]
fn neither_the_buffer_nor_the_field_prints_the_secret() {
    let mut buf = locked(16).unwrap();
    buf.as_mut_bytes()[..8].copy_from_slice(b"hunter22");
    let shown = format!("{buf:?}");
    assert!(!shown.contains("hunter"), "{shown}");
    assert!(!shown.contains("104"), "{shown}");
    let mut entry = PasswordEntry::new(locked(16).unwrap());
    entry.insert_text("hunter22");
    let shown = format!("{entry:?}");
    assert!(!shown.contains("hunter"), "{shown}");
    assert!(!shown.contains('8'), "no length: {shown}");
}

#[test]
fn a_partial_protection_is_named_once_and_a_full_one_not_at_all() {
    let full = SecretProtection {
        storage: SecretStorage::Region,
        locked: true,
        dont_dump: true,
        wipe_on_fork: true,
    };
    assert_eq!(weakness(full), None);
    let unlocked = SecretProtection {
        locked: false,
        ..full
    };
    assert!(weakness(unlocked).unwrap().contains("RLIMIT_MEMLOCK"));
    let dumpable = SecretProtection {
        dont_dump: false,
        ..full
    };
    assert!(weakness(dumpable).unwrap().contains("MADV_DONTDUMP"));
    let forkable = SecretProtection {
        wipe_on_fork: false,
        ..full
    };
    assert!(weakness(forkable).unwrap().contains("MADV_WIPEONFORK"));
}
