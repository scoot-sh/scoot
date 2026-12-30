---
title: Versions and compatibility
description: "What a scoot version means, which builds work together, and how to check."
url: /reference/versions/
sidebar_label: "Versions and compatibility"
order: 6
---

Every scoot binary shares one version and prints it with the protocol
it speaks. When something disagrees after an upgrade, this page tells
you which half to check.

## Ask each binary what it is

```sh
scoot --version
scootbg --version
scootbar --version
```

Each prints one line and exits without starting anything:

```text
scoot 0.2.1 (ipc protocol 11)
scootbg 0.2.1 (protocol 1)
scootbar 0.2.1
```

`0.2.1` is the release, the same for every binary. `(ipc protocol 11)`
is the control protocol `scoot msg` speaks, so a client can check
compatibility before it uses newer requests; `scootbg` names its
wallpaper protocol the same way. `scootbar` prints none: it speaks
standard Wayland protocols to the compositor.

A build that is not a release (from a git checkout or an Arch `-git`
package) adds where it came from:

```text
scoot 0.2.1+14.g615608c (ipc protocol 11)
```

That reads "14 commits past v0.2.1, at commit `615608c`". The protocol
number decides compatibility, not the suffix. Below 1.0, a breaking
change bumps the minor version, anything else the patch.

## Which versions work together

- **Everything from one release:** the supported way. Install and
  upgrade every binary together, at one version.
- **Bar against compositor:** any pair works: the bar uses standard
  Wayland protocols and one request (`quit`) every IPC protocol knows.
- **Compositor against wallpaper daemon:** the protocol must match;
  `scoot` checks it on every reload. A version mismatch with a matching
  protocol only warns. A daemon too old to answer is refused with the
  fix (`scootbg kill`, then reload).
- **Client against compositor:** compare the `(ipc protocol N)` in
  `scoot --version` with the running session's. A mismatch means the
  client's verbs may not match the session's grammar; upgrade the older
  half.

## After an upgrade looks wrong

> **Symptom:** the wallpaper did not change after upgrading one half.

Run `scootbg --version` beside `scoot --version`. If the protocols
differ, the compositor's log names the refusal; kill the old daemon
(`scootbg kill`) and reload, which starts the new one.

> **Symptom:** one binary prints a different version from the others.

Something was upgraded on its own. Upgrade the rest to the same
release, then restart the session so every daemon runs the new build.
Each release's changelog lists changes by component.
