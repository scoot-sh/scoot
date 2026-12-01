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

/// The most bytes a [`SecretBuf`] holds: a larger capacity is clamped to
/// this. The same bound as [`Entry`](super::Entry)'s, and eight times what
/// Linux-PAM accepts as one response (`PAM_MAX_RESP_SIZE`, 512), so a
/// frame holding an escaped password still fits.
pub const MAX_SECRET_BYTES: usize = MAX_ENTRY_BYTES;

/// An owned, fixed-capacity, wiped-on-drop byte buffer for a secret. See
/// the module docs.
pub struct SecretBuf {
    backing: Backing,
}

enum Backing {
    /// Allocated once, at exactly the capacity, never resized.
    Heap(Box<[u8]>),
    #[cfg(feature = "locked-secret")]
    Locked(scootbg_mem::LockedRegion),
}

// Not derived: nothing about the contents, not even how much is in use,
// may reach a log or a panic message.
impl core::fmt::Debug for SecretBuf {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        f.debug_struct("SecretBuf")
            .field("locked", &self.is_locked())
            .finish_non_exhaustive()
    }
}

impl SecretBuf {
    /// `cap` zero bytes on the heap (clamped to [`MAX_SECRET_BYTES`]). The
    /// one allocation is here; nothing later resizes it.
    pub fn new(cap: usize) -> Self {
        let cap = cap.min(MAX_SECRET_BYTES);
        Self {
            backing: Backing::Heap(vec![0u8; cap].into_boxed_slice()),
        }
    }

    /// `cap` zero bytes (clamped to [`MAX_SECRET_BYTES`]) in a locked,
    /// never-dumped region. Never fails: if the region cannot be mapped at
    /// all, the bytes go on the heap, and if it cannot be locked, it is
    /// used unlocked. [`SecretBuf::is_locked`] tells which.
    #[cfg(feature = "locked-secret")]
    pub fn locked(cap: usize) -> Self {
        let cap = cap.min(MAX_SECRET_BYTES);
        match scootbg_mem::LockedRegion::new(cap) {
            Ok(region) => Self {
                backing: Backing::Locked(region),
            },
            Err(_) => Self::new(cap),
        }
    }

    /// Whether the bytes are locked in RAM (never swapped). Always false
    /// for [`SecretBuf::new`]. Not a secret: a caller logs it.
    pub fn is_locked(&self) -> bool {
        match &self.backing {
            Backing::Heap(_) => false,
            #[cfg(feature = "locked-secret")]
            Backing::Locked(region) => region.is_locked(),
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
            Backing::Heap(bytes) => bytes,
            #[cfg(feature = "locked-secret")]
            Backing::Locked(region) => region.as_bytes(),
        }
    }

    /// Every byte, writable, for the scope of the borrow: what a frame
    /// writer fills.
    pub fn as_mut_bytes(&mut self) -> &mut [u8] {
        match &mut self.backing {
            Backing::Heap(bytes) => bytes,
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
