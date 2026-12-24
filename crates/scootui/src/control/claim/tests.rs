//! The lock against a second handle on its fd, held where a child being
//! spawned would hold one: between its fork and its exec.

use super::*;

/// A runtime directory of its own, removed on drop.
struct Runtime(PathBuf);

impl Runtime {
    fn new(tag: &str) -> Self {
        let dir = std::env::temp_dir().join(format!("sui-lock-{tag}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).expect("a scratch dir");
        Self(dir)
    }

    fn paths(&self) -> Paths {
        super::super::paths::resolve("scootbar", Some("w".as_ref()), Some(self.0.as_os_str()))
            .expect("paths")
    }
}

impl Drop for Runtime {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

/// Every path that lets a lock go drops it, a claim refused for what sits
/// at the socket path included.
#[test]
fn a_dropped_lock_is_free_while_a_copy_of_its_fd_is_open() {
    let runtime = Runtime::new("drop");
    let path = runtime.paths().lock;
    let lock = take_lock(&path, "scootbar").expect("free");
    let _copy = lock.0.try_clone().expect("a second handle");
    drop(lock);
    take_lock(&path, "scootbar").expect("free again");
}

#[test]
fn a_release_frees_the_lock_while_a_copy_of_its_fd_is_open() {
    let runtime = Runtime::new("release");
    let paths = runtime.paths();
    let mut claim = Claim::acquire(&paths).expect("free");
    let held = claim.lock.as_ref().expect("held");
    let _copy = held.0.try_clone().expect("a second handle");
    claim.release();
    Claim::acquire(&paths).expect("free again").release();
}
