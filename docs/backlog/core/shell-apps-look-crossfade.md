---
title: "scootnotify and scootlaunch cross-fade with the wallpaper on a look change"
status: "open"
area: "core"
priority: "low"
blocked: null
---

# scootnotify and scootlaunch cross-fade with the wallpaper on a look change

Filed 2026-12-01. Serves **daily-drive**: "the default is the product" means the notification cards and the launcher change with the rest of the desktop.

## The gap

On a look change the wallpaper, the window chrome and the bar cross-fade over the look's transition, but a shown scootnotify card or an open scootlaunch panel snaps to its new palette. The fade is in shared code (`scootui::theme_fade::ThemeFade`, OKLab with the ink rule), but nothing carries the timing to those apps: `scoot look apply` reloads only the compositor and the bars (`crates/scootctl/src/look/reload.rs`), and scootnotify has no `reload-look` verb (`crates/scootnotify/src/control/protocol.rs`).

## What to do

Carry the compositor's `Response::Reloaded.fade` to scootnotify's look reload (and to scootlaunch when it has a live look reload), then step each surface's theme with `ThemeFade` on the app's poll timeout, as the bar does (`crates/scootbar/src/daemon/fade.rs`). The notifier's palette has roles beyond `Theme`'s six (`surface`, `border`, `focus`, ...): either extend `ThemeFade` to a generic token array or map those roles through it. Zero wakeups after the fade, and no allocation per step.

## Not in this ticket

Restyling client apps at the midpoint (`core/look-apply-client-restyle-midpoint`).
