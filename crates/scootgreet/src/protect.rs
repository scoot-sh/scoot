//! Keeping what this process tree sees out of core dumps and other
//! processes' reach.

/// Marks this process non-dumpable and sets its core size limit to 0, soft
/// and hard.
///
/// Non-dumpable: no `ptrace` or `/proc/PID/mem` from other processes of the
/// greeter's uid. Core size limit 0: no core file either, which
/// non-dumpable alone does not give where `fs.suid_dumpable` is 2 (systemd
/// sets it, and systemd-coredump then stores root-only cores; it honors
/// `RLIMIT_CORE`, as the kernel does for a file `core_pattern`).
///
/// The limit is inherited and cannot be raised again, so cage and the
/// greeter, which see every key typed at the login screen, dump no core
/// either; a `execve` resets the non-dumpable mark, which each program sets
/// for itself.
pub fn refuse_dumps() -> Result<(), String> {
    rustix::process::set_dumpable_behavior(rustix::process::DumpableBehavior::NotDumpable)
        .map_err(|error| format!("could not mark the process non-dumpable ({error})"))?;
    rustix::process::setrlimit(
        rustix::process::Resource::Core,
        rustix::process::Rlimit {
            current: Some(0),
            maximum: Some(0),
        },
    )
    .map_err(|error| format!("could not set the core size limit to 0 ({error})"))
}
