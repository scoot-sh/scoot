---
title: Reference hub
description: "Every complete reference in one place, and what each is for."
url: /reference/
sidebar_label: "Reference hub"
order: 1
section_title: "Reference"
section_order: 14
section_hint: "Every option and command"
---

Every complete reference in one place. Start with the guide for your
task; use these for the exact shape of everything.

| Reference | What it pins down |
|---|---|
| [scoot configure](../scoot/configure.md) | config file, reload report, autostart, full example |
| [Layout](../scoot/layout.md) · [Appearance](../scoot/appearance.md) · [Outputs](../scoot/outputs.md) | every field, type/default/reload |
| [Keybindings](../scoot/keybindings.md) | every default, the cheat sheet, the bind grammar |
| [Windows](../scoot/windows.md) | floating fields, rule matchers |
| [Backends](../scoot/backends.md) | backend and renderer flags, `[tty] gpu` |
| [Protocols](../scoot/protocols.md) | every Wayland protocol, versions, edges |
| [Requests and replies](../msg/requests.md) | every request, `type` vs `key`, every reply field |
| [Actions](../msg/actions.md) | the full action grammar |
| [Events](../msg/events.md) | every event tag and field |
| [scootbar configure](../scootbar/configure.md) | layout, fonts, colors, layers, outputs, shape |
| [scootbar modules](../scootbar/modules.md) | every module's keys |
| [scootbar CLI](./../scootbar/cli.md) | flags, `msg`, agent interface, exit statuses |
| [scootbg CLI](../scootbg/cli.md) | commands, `apply-config`, `query`, exit statuses |
| [Builds and renderers](./builds.md) | which package: CPU or GPU, XWayland, the renderer rules |
| [Nix flake reference](./nix.md) | outputs, overlay, apps, macOS split |
| [Versions and compatibility](./versions.md) | what each `--version` prints, which versions work together |
| [Releases](./releases.md) | get a release, which file is which, verify it |
| [Cut a release](./cut-a-release.md) | maintainer: version, tag, dry-run, recover |
| [Package scoot](./packaging.md) | the `.deb`, `.rpm` and Arch packages: build them, what they depend on, licenses |
| [Generated CLI pages](./cli.md) | the help every binary prints, its topics, exit codes and environment |

Machine-readable twins of all of the above: [Agents](../agents/index.md#machine-readable-docs).
