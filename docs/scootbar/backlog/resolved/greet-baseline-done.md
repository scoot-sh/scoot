---
title: "scootgreet baseline: measure ReGreet + cage, and verify cage's GPU-free path and the tty2 escape"
status: "resolved"
area: "resolved"
priority: null
blocked: null
milestone: "M7"
resolved: "2026-12-01"
---

# scootgreet baseline

Filed 2026-10-12 from the [scootgreet design](../../../dev/design/scootgreet.md#goals-non-goals-and-the-case-for-it).
Serves **daily-drive**. Measurement only, and unblocked.

## Already known (#579 review, pinned nixpkgs `8ce4ef6c`)

- ReGreet's closure is 956.7 MiB; ReGreet ∪ cage is 1,018.5 MiB. cage stays the host, and cage
  alone is 380.2 MiB, so what scootgreet could remove is ReGreet's paths beyond cage: **638.4 MiB
  (166 paths)** at most. That is the package union: it leaves out greetd, dbus and
  accounts-daemon, and it is not marginal over the installed profile.
- cage 0.3.1 returns the app's exit status (`cage.c:111,658-660`) and has no layer-shell.

## What to do

On the dev VM and the M2, with today's `programs.scoot.greeter.enable`:

- RSS of each process at the login screen;
- time from greetd start to first frame, **including the slow case**: QEMU without KVM and with
  no GPU (the scoot-iso test's setup). The supervisor's startup deadline is set from this number;
- **the marginal closure over the installed desktop profile** that scootgreet would remove
  (ReGreet's paths beyond cage, minus what the profile already carries). The go condition in
  `greet-prototype` needs at least about 300 MiB here, or the ISO still over its cap;
- cage on a GPU-less dev VM: does it draw in software, and with what setting? **If it fails,
  that unblocks `greet-scoot-kiosk-spike`**;
- `Ctrl+Alt+F2` reaches a getty with greetd on tty1;
- whether ReGreet localizes its labels.

## Results (2026-12-01)

Measured against scoot `e3571f9f` and its pinned nixpkgs `78cc855f` (ReGreet 0.5.0, cage 0.3.1
with wlroots 0.20.2, greetd 0.10.3, GTK 4.24.1). The machine was an x86_64 Ubuntu 24.04
container with 4 cores, no KVM, no GPU and no `/dev/dri`. It was not the dev VM or the M2, so
the rows that need either are marked unverified. Raw output and commands are in the PR that
added this section.

| Row | Result | Method |
|---|---|---|
| ReGreet closure | 908.8 MiB, 272 paths (x86_64); 966.2 MiB, 274 paths (aarch64) | `nix path-info -r --json --store https://cache.nixos.org`, summing `narSize` |
| cage closure | 342.5 MiB, 141 paths (x86_64); 380.1 MiB, 141 paths (aarch64) | same |
| ReGreet ∪ cage | 967.1 MiB, 304 paths (x86_64); 1,028.1 MiB, 306 paths (aarch64) | same |
| ReGreet beyond cage (package level) | 624.6 MiB, 163 paths (x86_64); 648.1 MiB, 165 paths (aarch64) | same |
| **Marginal over the installed desktop profile** | **11.3 MiB, 1 path (the `regreet` package itself)** | ReGreet's paths minus cage's, greetd's and the profile's (x86_64, below) |
| Whole-system saving of dropping ReGreet | **37.6 MiB gross, 35 paths; 30.6 MiB net** (4,028.1 → 3,997.5 MiB) | system closure with ReGreet minus a stand-in with greetd running a greeter under cage and no ReGreet (below) |
| What `greeter.enable` adds to the profile | 1,774.1 MiB, 91 paths. Not ReGreet's: greetd sets `services.displayManager.enable`, which turns on `graphical-desktop` (speech synthesis 645 MiB of mbrola voices, Mesa 272 MiB plus LLVM 550 MiB, default fonts) | system closures with and without the greeter |
| RSS at the login screen, Mesa absent (GTK falls back to cairo) | regreet 99–201 MiB, cage 18 MiB, dbus-run-session 2 MiB, session dbus-daemon 4 MiB, xdg-desktop-portal 16 MiB, xdg-desktop-portal-gtk 26 MiB, xdg-permission-store 7 MiB, accounts-daemon 8 MiB, greetd and its worker 3 MiB each. Total 192–294 MiB over 6 runs | `ps` RSS 8 s after the first frame, every greeter-user process plus greetd and accounts-daemon |
| RSS, Mesa present as on NixOS (`/run/opengl-driver`) | **regreet 488–537 MiB** (GTK picks `GskVulkanRenderer` on lavapipe), others as above. Total 581–629 MiB over 5 runs | same, with `/run/opengl-driver` linked to the system's `graphics-drivers` |
| RSS, Mesa present, `GSK_RENDERER=cairo` | regreet 414–489 MiB over 3 runs: the cost is GDK loading Mesa, not the renderer | same |
| RSS, Mesa present, `GDK_DISABLE=gl,vulkan` | regreet 164–178 MiB over 3 runs (cairo) | same |
| First frame, Mesa absent | 0.32–0.47 s from greetd start (6 runs) | `grim` over cage's screencopy every poll until the frame is not one color |
| First frame, Mesa present | 1.09–1.36 s from greetd start (5 runs) | same |
| First frame, slow case (QEMU without KVM, no GPU) | **unverified: needs dev VM/hardware** | |
| cage GPU-free | **Draws in software with no setting.** With `WLR_BACKENDS=headless` and `WLR_RENDERER` unset, wlroots logs `drmGetDevices2 failed` and creates the pixman renderer; `WLR_RENDERER=pixman` gives the same. Whether the DRM backend on a GPU-less VM (simpledrm or virtio-gpu without 3D) also falls back is **unverified: needs dev VM/hardware** | this container, headless backend only |
| `Ctrl+Alt+F2` reaches a getty with greetd on tty1 | **unverified: needs dev VM/hardware** | |
| M2 rows (RSS, first frame) | **unverified: needs dev VM/hardware** | |
| ReGreet localizes its labels | **No.** "User:", "Session:", "Cancel", "Login", "Reboot" and "Power Off" are English literals (`src/gui/templates.rs:75,83,141,148,215,220`). Only the clock is locale-formatted (`src/gui/widget/clock.rs:76-86,227`) | ReGreet 0.5.0 source from nixpkgs' `regreet.src` |

**The profile.** A NixOS evaluation of scoot's `nixosModules.scoot` at `e3571f9f` with
`programs.scoot.enable`, `desktop.enable` and `greeter.enable` set to true or false, built with
the scoot Cachix as a substituter. The stand-in for scootgreet adds, to the greeter-off profile,
`services.greetd.enable` with `cage -s -d -m last -- agreety` as `default_session.command`, so it
carries greetd, cage and what greetd itself turns on. Only the NixOS side is measured. The
home-manager side can only add paths the profile already carries, so it can only shrink the
marginal further.

**What the 37.6 MiB is:** adwaita-icon-theme 12.6, regreet 11.3, the greeter's PNG backdrop 5.0
(scootgreet would draw the same image), system-path churn 5.8, the cursor theme 1.1,
accountsservice 0.8, and config files.

**ReGreet's runtime needs, found running it:** it panics without AccountsService on the system
bus (`src/gui/model.rs:136-139`, `.expect("Couldn't read available users and sessions")`, after
`list_cached_users` in `src/sysutil.rs:57-61`), and accounts-daemon fails to start without
polkit.

## Acceptance

A table in this entry with the SHA and the method, and the design updated where a fact differs.

## Evidence the review needs

Raw command output for each item.

## Not in this ticket

Any code.
