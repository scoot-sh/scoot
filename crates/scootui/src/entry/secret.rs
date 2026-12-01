//! [`SecretBuf`]: an owned, fixed-capacity byte buffer for a secret (a
//! password, or the auth frame built from one), and [`SecretStore`], the
//! storage a [`PasswordEntry`](super::PasswordEntry) types into.
//!
//! A `SecretBuf` is sized once and never reallocates, so no stale copy of
//! its bytes is ever left in freed heap by a resize. It is wiped (volatile
//! stores, `scootbg_mem::wipe`) on [`SecretBuf::clear`] and on drop. It has
//! no `Clone`, `Copy`, `Display` or `Serialize`, and its `Debug` prints
//! neither the bytes nor how many are in use. Its bytes are reachable only
//! as scoped borrows ([`SecretBuf::as_bytes`], [`SecretBuf::as_mut_bytes`]).
//!
//! [`SecretBuf::new`] puts the bytes on the heap. With the
//! `locked-secret` feature, [`SecretBuf::locked`] puts them in a
//! `scootbg_mem::LockedRegion` instead: `mlock`ed (never swapped) and
//! `MADV_DONTDUMP` (never in a core dump). Locking degrades rather than
//! fails: when the kernel refuses it (a low `RLIMIT_MEMLOCK`), the buffer
//! still works and [`SecretBuf::is_locked`] is false, for the app to log
//! one warning about.
//!
//! The greeter owns two: the entry's, and a second the
//! `post_auth_message_response` frame is written into by hand, so neither
//! the secret nor the escaped frame ever sits in a `String`.

use super::line::MAX_ENTRY_BYTES;

/// The most bytes a [`SecretBuf`] holds. A larger capacity asked of
/// [`SecretBuf::new`] or [`SecretBuf::locked`] is **clamped silently** to
/// this, so a caller that needs an exact size checks
/// [`SecretBuf::capacity`], and a frame writer handles "does not fit" as
/// an error of its own. The same bound as [`Entry`](super::Entry)'s, and
/// sixteen times what Linux-PAM accepts as one response
/// (`PAM_MAX_RESP_SIZE`, 512), so a frame holding an escaped password
/// still fits.
pub const MAX_SECRET_BYTES: usize = MAX_ENTRY_BYTES;

/// Where a [`SecretBuf`]'s bytes live.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SecretStorage {
    /// The heap, as [`SecretBuf::new`] asks: never locked.
    Heap,
    /// The heap, because [`SecretBuf::locked`] could not map a region at
    /// all (out of memory or address space).
    HeapFallback,
    /// A `scootbg_mem::LockedRegion` (the `locked-secret` feature), with
    /// the flags below saying what the kernel granted.
    Region,
}

/// What protects a [`SecretBuf`]'s bytes ([`SecretBuf::protection`]). Not a
/// secret: when [`SecretProtection::is_complete`] is false for a buffer
/// that asked for [`SecretBuf::locked`], the app logs this once, as it is
/// (it names no byte of the secret).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SecretProtection {
    pub storage: SecretStorage,
    /// `mlock`ed: no byte is written to swap.
    pub locked: bool,
    /// `MADV_DONTDUMP`: a core dump leaves the bytes out.
    pub dont_dump: bool,
    /// `MADV_WIPEONFORK`: a forked child reads zeros.
    pub wipe_on_fork: bool,
}

impl SecretProtection {
    /// In a region, with every protection granted.
    pub fn is_complete(&self) -> bool {
        self.storage == SecretStorage::Region && self.locked && self.dont_dump && self.wipe_on_fork
    }

    const HEAP: Self = Self {
        storage: SecretStorage::Heap,
        locked: false,
        dont_dump: false,
        wipe_on_fork: false,
    };
}

/// An owned, fixed-capacity, wiped-on-drop byte buffer for a secret. See
/// the module docs.
pub struct SecretBuf {
    backing: Backing,
}

enum Backing {
    /// Allocated once, at exactly the capacity, never resized. `fallback`
    /// when a locked region was asked for and could not be mapped.
    Heap { bytes: Box<[u8]>, fallback: bool },
    #[cfg(feature = "locked-secret")]
    Locked(scootbg_mem::LockedRegion),
}

// Not derived: nothing about the contents, not even how much is in use,
// may reach a log or a panic message.
impl core::fmt::Debug for SecretBuf {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        f.debug_struct("SecretBuf")
            .field("protection", &self.protection())
            .finish_non_exhaustive()
    }
}

impl SecretBuf {
    /// `cap` zero bytes on the heap, `cap` clamped silently to
    /// [`MAX_SECRET_BYTES`] (check [`SecretBuf::capacity`]). The one
    /// allocation is here; nothing later resizes it.
    pub fn new(cap: usize) -> Self {
        Self::heap(cap, false)
    }

    fn heap(cap: usize, fallback: bool) -> Self {
        let cap = cap.min(MAX_SECRET_BYTES);
        Self {
            backing: Backing::Heap {
                bytes: vec![0u8; cap].into_boxed_slice(),
                fallback,
            },
        }
    }

    /// `cap` zero bytes (`cap` clamped silently to [`MAX_SECRET_BYTES`];
    /// check [`SecretBuf::capacity`]) in a locked, never-dumped,
    /// wiped-on-fork region. Never fails: if the region cannot be mapped at
    /// all, the bytes go on the heap ([`SecretStorage::HeapFallback`]), and
    /// a protection the kernel refuses is done without.
    /// [`SecretBuf::protection`] tells which.
    #[cfg(feature = "locked-secret")]
    pub fn locked(cap: usize) -> Self {
        let cap = cap.min(MAX_SECRET_BYTES);
        match scootbg_mem::LockedRegion::new(cap) {
            Ok(region) => Self {
                backing: Backing::Locked(region),
            },
            Err(_) => Self::heap(cap, true),
        }
    }

    /// Whether the bytes are locked in RAM (never swapped). Always false
    /// on the heap. Not a secret: a caller logs it.
    pub fn is_locked(&self) -> bool {
        self.protection().locked
    }

    /// Where the bytes live and what protects them. Not a secret.
    pub fn protection(&self) -> SecretProtection {
        match &self.backing {
            Backing::Heap { fallback, .. } => SecretProtection {
                storage: if *fallback {
                    SecretStorage::HeapFallback
                } else {
                    SecretStorage::Heap
                },
                ..SecretProtection::HEAP
            },
            #[cfg(feature = "locked-secret")]
            Backing::Locked(region) => {
                let granted = region.protection();
                SecretProtection {
                    storage: SecretStorage::Region,
                    locked: granted.locked,
                    dont_dump: granted.dont_dump,
                    wipe_on_fork: granted.wipe_on_fork,
                }
            }
        }
    }

    /// The capacity, fixed for life. Not a secret: it is the caller's own
    /// choice, not how much is in use.
    pub fn capacity(&self) -> usize {
        self.as_bytes().len()
    }

    /// Every byte, used or not, for the scope of the borrow. Never log or
    /// display these.
    pub fn as_bytes(&self) -> &[u8] {
        match &self.backing {
            Backing::Heap { bytes, .. } => bytes,
            #[cfg(feature = "locked-secret")]
            Backing::Locked(region) => region.as_bytes(),
        }
    }

    /// Every byte, writable, for the scope of the borrow: what a frame
    /// writer fills.
    pub fn as_mut_bytes(&mut self) -> &mut [u8] {
        match &mut self.backing {
            Backing::Heap { bytes, .. } => bytes,
            #[cfg(feature = "locked-secret")]
            Backing::Locked(region) => region.as_mut_bytes(),
        }
    }

    /// Zero every byte (volatile stores). The buffer stays usable.
    pub fn clear(&mut self) {
        scootbg_mem::wipe(self.as_mut_bytes());
    }
}

impl Drop for SecretBuf {
    /// Wipes the heap bytes before they are freed. (A locked region wipes
    /// itself before it is unmapped; wiping here too costs a microsecond
    /// and keeps the rule in one place.)
    fn drop(&mut self) {
        self.clear();
    }
}

// A secret buffer and the entry over it may live in state a worker thread
// owns, under every feature set: the locked region is `Send + Sync` like the
// `Box<[u8]>` it replaces, and this fails to compile the day it is not.
const _: () = {
    const fn send_sync<T: Send + Sync>() {}
    send_sync::<SecretBuf>();
    send_sync::<super::PasswordEntry>();
    send_sync::<super::PasswordEntry<&'static mut [u8]>>();
};

pub(super) mod sealed {
    /// The storage operations a [`PasswordEntry`](super::super::PasswordEntry)
    /// needs. Private (this module is unnameable outside the crate), so no
    /// caller can reach the bytes through it, and no foreign type can be a
    /// store.
    pub trait Store {
        fn bytes(&self) -> &[u8];
        fn bytes_mut(&mut self) -> &mut [u8];
    }
}

/// What a [`PasswordEntry`](super::PasswordEntry) types into: an owned
/// [`SecretBuf`] (what an app holds for its life, with no lifetime to
/// carry), or a caller's `&mut [u8]` (the caller keeps the memory, and can
/// read it after the entry is dropped: what the wipe tests do). Sealed:
/// these two are the only stores.
pub trait SecretStore: sealed::Store {}

impl sealed::Store for SecretBuf {
    fn bytes(&self) -> &[u8] {
        self.as_bytes()
    }

    fn bytes_mut(&mut self) -> &mut [u8] {
        self.as_mut_bytes()
    }
}

impl SecretStore for SecretBuf {}

impl sealed::Store for &mut [u8] {
    fn bytes(&self) -> &[u8] {
        self
    }

    fn bytes_mut(&mut self) -> &mut [u8] {
        self
    }
}

impl SecretStore for &mut [u8] {}
