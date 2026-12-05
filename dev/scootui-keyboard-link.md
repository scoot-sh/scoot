# `scootui`'s `keyboard` feature and libxkbcommon

The `keyboard` feature links libxkbcommon dynamically (`libxkbcommon.so.0`
in `NEEDED`) through the `xkbcommon` crate with `default-features = false`:
its `wayland` feature is only the memmap-based `new_from_fd`, and this crate
reads the keymap fd with an explicit size cap instead. It is the one C
library in the shell apps' link set, accepted by the maintainer
([decision](https://linear.app/yackey-labs/document/the-rest-of-the-shell-scootnotify-scootlaunch-and-scootgreet-4c6255b32aff),
[measurement](https://linear.app/yackey-labs/document/keyboard-stack-spike-kbvm-vs-xkbcommon-measured-419e64f75a8a)).

- **Builds, tests and CI** get it from the dev shell (`vm/compositor-deps.nix`
  already lists it for the compositor). The CI feature matrix covers
  `keyboard` alone and with `test-support`.
- **An app package that enables the feature** carries libxkbcommon in its
  Nix `buildInputs`, which sets RUNPATH (`nix/scootlaunch.nix`). `ldd` on
  the result shows exactly one new `NEEDED` entry.
- **An app that doesn't enable it links nothing new.** scootbar's CI `ldd`
  gate ("No libc crate, and what the release binary links") fails if that
  changes.

When the library is missing, the loader refuses the exec with
`libxkbcommon.so.0: cannot open shared object file` and exit status 127.
There is no fallback, since keyboard text cannot work without the decoder,
so a typing app's unit must not set `Restart=always` across this failure or
a supervisor will loop on it.
