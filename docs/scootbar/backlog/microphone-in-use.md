---
title: "scootbar: a microphone module that shows only while a source is in use"
status: "open"
area: "scootbar"
priority: "medium"
blocked: null
---

# scootbar: a microphone module that shows only while a source is in use

Filed 2026-11-30 from item 2u (unify the bar and notifications). Serves
**daily-drive**: a privacy cue people expect on a laptop.

## The gap

The built-in default bar (`crates/scootbar/default-bar.toml`) leaves the
`microphone` module out. That module always shows the default source's
level and mute state; it has no way to show only while an app records, so
placing it would put a permanent icon in the status group.

## What to do

A `microphone.in-use-only` option (or a separate indicator) that shows the
module only while a PipeWire/Pulse source-output stream is running, with
the recording app's name in the tooltip. Read stream state from the
existing pulse connection (`modules/pulse`), subscribed, no polling. Add it
to the default's status group once it exists.

## Not in this ticket

Camera and screen-capture indicators.
