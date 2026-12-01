---
title: "ReGreet on GPU-less systems: set GDK_DISABLE=gl,vulkan (about 0.5 GiB to 170 MiB RSS)"
status: "resolved"
area: "resolved"
priority: null
blocked: null
resolved: "2026-12-01"
---

# ReGreet on GPU-less systems: set GDK_DISABLE=gl,vulkan (about 0.5 GiB to 170 MiB RSS)

Filed 2026-12-01 from [greet-baseline](../../scootbar/backlog/resolved/greet-baseline-done.md#results-2026-12-01).
Serves **daily-drive**: ReGreet stays the default greeter until
[greet-default-flip](../../scootbar/backlog/greet-default-flip.md), and on a GPU-less machine
its login screen holds half a GiB of RAM.

## The gap

`programs.scoot.greeter.enable` runs ReGreet 0.5.0 (GTK 4.24.1) under cage. greetd turns on
`hardware.graphics`, so Mesa is loadable even with no GPU. GTK then refuses Vulkan ("device is
CPU") and GL ("renderer is llvmpipe"), and falls back to `GskVulkanRenderer` on lavapipe anyway.
Measured at scoot `e3571f9f`, nixpkgs `78cc855f`, x86_64 container with no `/dev/dri`, cage on
the headless backend (raw output in PR #1044):

| Variant | regreet RSS | first frame |
|---|---|---|
| Mesa installed (as on NixOS), 5 runs | 488–537 MiB | 1.09–1.36 s |
| same, `GSK_RENDERER=cairo`, 3 runs | 414–489 MiB | 0.55–0.59 s |
| same, `GDK_DISABLE=gl,vulkan`, 3 runs | 164–178 MiB | 0.37–0.45 s |
| no Mesa at all (cairo), 6 runs | 99–201 MiB | 0.32–0.47 s |

`GSK_RENDERER=cairo` barely helps: RSS 414–489 MiB against 488–537, though the first frame
roughly halves. Most of the cost is GDK loading Mesa and LLVM, not the renderer.
`GDK_DISABLE=gl,vulkan` keeps GDK off Mesa entirely.

## What to do

Set `GDK_DISABLE=gl,vulkan` in ReGreet's environment on systems with no GPU, from the scoot
NixOS module (the greetd command, or a wrapper around `regreet`). Pin:

- how "no GPU" is decided. A build-time option, defaulting off and documented, is the simple
  shape. A runtime check (no render node under `/dev/dri`) in a wrapper script is the automatic
  one. Either way, a machine with a GPU must keep GTK's GPU renderer;
- that the variable reaches `regreet` and not only `cage`. cage picks pixman with no GPU on the
  headless backend (measured); whether its DRM backend does the same on a GPU-less VM is
  unverified, and is checked on the dev VM here;
- a NixOS module test asserting the environment, and RSS re-measured on the dev VM with no GPU.

## Not in this ticket

scootgreet (the [epic](../../scootbar/backlog/scootgreet.md)); the 1.7 GiB that greetd's
`graphical-desktop` defaults add to the closure.

## Resolution (2026-12-01)

Landed in #1060: `programs.scoot.greeter.softwareRendering` (`"auto"` by default, `"on"`,
`"off"`) and a launcher that sets `GDK_DISABLE=gl,vulkan` for regreet only when no
`/dev/dri/renderD*` exists and the user has not set it. The eval pins check that greetd's
command is nixpkgs' apart from its last word. The fake-`/dev/dri` runs and a live cage run
(environment read from `/proc`) confirm regreet gets the variable and cage does not.
**Not verified here** (no dev VM, no KVM): the RSS re-measure on a GPU-less VM with Mesa (the
numbers above are #1044's, same variable, same nixpkgs), cage's DRM backend on a GPU-less VM,
and a NixOS VM test. Check them on the dev VM with `greet-nixos`.
