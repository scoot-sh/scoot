# scoot test VM

A NixOS VM (aarch64) for developing **scoot**, a Wayland compositor, from
a Mac. The point is to get a *real* DRM/KMS device, real libinput devices and a
real seat — the things a compositor needs and macOS cannot provide — while you
keep editing code on the Mac.

```
vm/
  flake.nix           nixosConfigurations.scoot-vm + the Mac-native launcher
  configuration.nix   the guest: qemu-vm settings, wayland/DRM stack, rust, dev user
  run-vm.sh           where VM state lives and what gets shared in
  linux-builder.sh    one-time: the Linux builder that builds the guest closure
  authorized_keys     dropped into the VM for dev@ and root@
```

## One-time setup

macOS cannot build Linux derivations, and the guest's system closure is one, so
a Linux builder VM has to exist first. This is the standard `nixpkgs` builder;
its own closure is prebuilt upstream, so it does not need a builder itself.

```sh
./vm/linux-builder.sh setup     # installs keys, /etc/nix/machines, ssh config (sudo)
./vm/linux-builder.sh run       # leave this running in its own terminal
./vm/linux-builder.sh status    # in another terminal: proves the daemon can reach it
```

`setup` also writes three download settings to `/etc/nix/nix.custom.conf`
(Determinate Nix rewrites `nix.conf`, so user settings live next door):

- `http2 = false`: parallel downloads freeze under HTTP/2 multiplexing
  ([NixOS/nix#3438](https://github.com/NixOS/nix/issues/3438))
- `stalled-download-timeout = 20`: a freeze costs 20 s instead of 300 s
- `builders-use-substitutes = false`: the Mac does all downloading and
  pushes to the builder over ssh, so the two settings above cover
  everything, and the builder keeps stock settings

To apply them by hand on an older builder setup, then restart the daemon
(it reads them at startup):

```sh
sudo sed -i '' -E '/^(http2|stalled-download-timeout|builders-use-substitutes)[[:space:]]*=/d' /etc/nix/nix.custom.conf
printf '%s\n' 'http2 = false' 'stalled-download-timeout = 20' 'builders-use-substitutes = false' \
  | sudo tee -a /etc/nix/nix.custom.conf
sudo launchctl kickstart -k system/systems.determinate.nix-daemon
nix config show | grep -E '^(http2|stalled-download-timeout|builders-use-substitutes) '
```

## Boot it

From the repo root, with the builder running:

```sh
nix run ./vm                 # first run builds the closure, then boots
nix run ./vm -- --reset      # throw the VM's disk away and start clean
nix run ./vm -- -snapshot    # extra args go straight to qemu
```

A QEMU window opens — that is the display scoot will drive. The terminal you
launched from is the serial console (`Ctrl-a x` quits, `Ctrl-a c` opens the
qemu monitor).

- login: `dev` / `dev`, or `root` / `root`; `dev` is auto-logged-in on tty1
- `ssh -p 2222 dev@localhost` from the Mac
- the directory you ran `nix run` from is shared into the VM at `/mnt/scoot`
  (override with `SCOOT_SRC=/path/to/repo`); the main checkout lives at
  `~/code/scoot`, so run it from there
- the VM's disk lives in `~/.local/state/scoot-vm/`

### A second VM

Two builds at once do not fit one VM's disk and cores, so the flake has a
second instance. It is the same guest on ssh port 2223 with a 64 GiB disk,
12 GiB of RAM, and its own state in `~/.local/state/scoot-vm-b/`:

```sh
nix run ./vm#vm-b            # boot it
nix run ./vm#vm-b -- --reset # start from a clean disk
ssh -p 2223 dev@localhost
```

It starts cold (an empty cargo target), so the first build takes a full
compile. Both VMs can run together; each needs its own `/mnt/scoot` source
(`SCOOT_SRC`) only if they must see different trees.

## Is the stack alive?

In the QEMU window:

```sh
drm_info                    # what virtio-gpu exposes
kmscube                     # DRM/KMS + GLES, no compositor involved
sudo libinput list-devices  # keyboard and tablet(=absolute mouse) from qemu
sway                        # reference compositor; WLR_RENDERER=pixman is quicker
```

`sway` is there only as a known-good comparison. Nothing claims the display at
boot, so scoot can take it.

## The scoot loop

Edit on the Mac, build and run in the VM:

```sh
ssh -p 2222 dev@localhost
cd /mnt/scoot && cargo build           # CARGO_TARGET_DIR is /var/cargo-target,
                                       # i.e. on the guest disk, not over 9p
```

Run it from the QEMU window's tty1 or over ssh: an ssh-started `--tty` run
takes DRM master and scans out to the QEMU window either way.

The seat is **seatd, not logind**, and seatd's `seat0` is VT-bound: it binds
any client to whichever VT is in the foreground (normally tty1's autologin
console), however the client was started. The ssh session itself has no
seat, and `LIBSEAT_BACKEND=logind scoot --tty` over ssh fails with
`Failed to open session: No data available`. Two consequences:

- seatd allows one client on the seat at a time. A second `--tty` (or sway)
  while one is up exits 1 with ``scoot: the session refused every DRM device
  on seat `seat0` …`` and `Failed to open device: Operation not permitted
  (os error 1)`; `journalctl -u seatd` says `seat is VT-bound and has an
  active client`.
- It needs `XDG_RUNTIME_DIR` for the Wayland socket. ssh and tty1's
  autologin provide it; a bare `su dev -c ...` does not.

`cargo build` works without `nix develop`: the
wayland/libinput/libxkbcommon/gbm/udev/seatd `.pc` files are in the system
profile and `PKG_CONFIG_PATH` points at it.

## Changing the guest config

Edit `configuration.nix` and either relaunch (`nix run ./vm`, which rebuilds
only the system closure — no image build) or push the change into the running
VM without rebooting:

```sh
NIX_SSHOPTS="-p 2222" nixos-rebuild switch \
  --flake ./vm#scoot-vm --target-host root@localhost
```

## Why it is built this way

- **NixOS's own `qemu-vm` module, not a hand-rolled disk image.** Setting
  `virtualisation.host.pkgs` to darwin pkgs makes `config.system.build.vm` an
  *aarch64-darwin* derivation — a native Mac launcher. It packs the store into
  an erofs image on the host at launch and boots the kernel directly. This is
  the same mechanism `nixpkgs`' own darwin linux-builder uses.

  The trade-off: there is no standalone bootable disk, so it will not boot
  in UTM as-is.

- **QEMU rather than Apple's Virtualization.framework.** `vz` is faster, but
  nixpkgs' vz backend has no display support, and a compositor needs one.

- **Software rendering.** QEMU's Cocoa display has no host GL passthrough, so
  virtio-gpu runs without virgl and Mesa falls back to llvmpipe. KMS, atomic
  commits, input and seats are all real; only the GPU is not.

- **Passwords in the config.** A throwaway local VM, kept off the network
  by `forwardPorts`' `host.address = "127.0.0.1"`. Keep `host.address` on
  every forwarded port: the `/mnt/scoot` 9p share can't be read-only in
  this module, so anyone who reached the VM could write to the host
  checkout.

## Making it faster

- **Boot time is dominated by packing the store into erofs**, which happens on
  every launch and scales with the closure. Keeping the guest lean matters:
  `documentation` is off, and anything added to `environment.systemPackages` is
  paid for on each boot.
- **For near-instant boots**, set `virtualisation.mountHostNixStore = true` and
  `useNixStoreImage = false` in `configuration.nix`. The guest then 9p-mounts
  the Mac's `/nix/store` and nothing is packed at all, at the cost of slower
  reads inside the VM.
- **Never rebuild to change config** — use the `nixos-rebuild --target-host`
  line above; it pushes only the closure delta.

## Troubleshooting

**Substitution crawls, `less than 1 bytes/sec … (attempt 1/5)`.** Nix's download
pool hung a stream. Check the network is actually fine with
`curl -o /dev/null -w '%{speed_download}\n' https://cache.nixos.org/nix-cache-info`,
then apply the download settings above. `--option` on the command line is
ignored (`restricted setting … you are not a trusted user`): the daemon
downloads, so they go in `/etc/nix/nix.custom.conf`.

**Stall warnings still say `the last 300 seconds`.** Those are the builder's
downloads, relayed over ssh, which means `builders-use-substitutes` is still
`true` — the builder is fetching with its stock settings. Set it to `false` as
above. Do not try to fix the builder's own `nix.settings` through the
`linux-builder` override in `flake.nix`: that changes the builder's guest
closure, which then needs a Linux builder to build, so the builder can no
longer start (`Failed to find a machine for remote build!`). Only host-side
options like `diskSize` are safe there.

**The builder runs out of disk / garbage-collects mid-build.** Its stock disk is
20G and its `min-free` GC trips at 1G free. `flake.nix` asks for 60G, which
applies when the disk is created: stop the builder, delete
`~/.local/state/nix-linux-builder/*.qcow2`, and start it again.

**The VM window is black but the serial console shows a login prompt.** The
framebuffer only lights up once something drives KMS. Log in on tty1 in the
window and run `kmscube`.

**`--tty` logs `Unable to become drm master, assuming unprivileged mode`.**
Smithay logs this for every non-root compositor whose DRM fd a session
daemon opened, over ssh and on a VT alike. It means scoot may not call
`SET_MASTER` itself (the kernel allows that only from the process that
owns the file, and seatd opened it), not that master isn't held. seatd is
normally the first opener and calls `SET_MASTER` on that file, so scoot
inherits a master fd and Smithay's `privileged = false` is correct: seatd
handles master on every VT switch. The same warning also fires when
something else already held master and seatd's own `SET_MASTER` failed;
that case fails at modeset. Check it while `--tty` runs:

```sh
sudo cat /sys/kernel/debug/dri/0/clients  # master=y, listed under seatd's pid
sudo cat /sys/kernel/debug/dri/0/state    # plane fb=N, "allocated by = scoot"
```

A `drm: modeset (full commit)` line in scoot's log with no following
`WARN … drm commit/page flip failed` also proves master was held: atomic
commits are master-gated.

**Two agents (or two shells) verifying `--tty` at once.** The seat takes one
client, so anything holding it (a benchmark, a forgotten
`timeout 30 scoot --tty`, sway) makes every other `--tty` fail at
`Session::open` with `Operation not permitted`, which reads like a bug in
whatever you were testing. Check before you start, and again if an errno
surprises you:

```sh
pgrep -a scoot; pgrep -a sway             # nothing should be holding it
sudo journalctl -u seatd -n 5 --no-pager  # "Removed client N" = seat free now
```

Wait for the other run or coordinate; don't "fix" the symptom.

**A change you just made doesn't show up in the binary you just ran.**
`CARGO_TARGET_DIR` is `/var/cargo-target` for every checkout on this VM, so
two trees built concurrently share one `debug/scoot`. Check the binary is
newer than your edit (`ls -l --time-style=full-iso
/var/cargo-target/debug/scoot`); `scripts/smoke-test.sh` prints each
binary's path, source and mtime first. Rerun a raced `cargo test` rather
than debugging it.

**`nix run ./vm` wants to build aarch64-linux paths and fails.** The builder is
not running or the daemon cannot reach it: `./vm/linux-builder.sh status`.

**The builder fails on first boot with `Problem with the SSL CA cert ...
error adding trust anchors from file:`.** The generated launcher shares a CA
bundle into the builder only when `NIX_SSL_CERT_FILE` points at a file in
the invoking shell; it does not read `nix.conf`'s `ssl-cert-file`. Set it in
your shell profile:

```sh
export NIX_SSL_CERT_FILE=/etc/nix/macos-keychain.crt
```

**`nix build` fails with `error adding trust anchors from file:
/etc/ssl/certs/ca-certificates.crt`.** That build ran inside the builder VM,
which has no CA setup. Run `nix build .#scoot` on the Mac from a shell with
`NIX_SSL_CERT_FILE` set; the daemon hands the build to the builder. No
builder restart is needed.

**`nix run ./vm &` is "suspended (tty output)", and a retry fails with
`Failed to get "write" lock`.** qemu's `-serial mon:stdio` gets SIGTTOU when
backgrounded from the shell's terminal, and the stopped process still holds
the disk lock. Kill it (`ps aux | grep qemu-system-aarch64`) and relaunch
with stdio redirected (the same works for `vm/linux-builder.sh run`):

```sh
nix run ./vm </dev/null >/tmp/scoot-vm.log 2>&1 &
```
