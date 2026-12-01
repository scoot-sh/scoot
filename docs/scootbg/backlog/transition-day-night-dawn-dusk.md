---
title: "Day/night switch picks dawn or dusk automatically"
status: "open"
area: "scootbg"
priority: "medium"
blocked: null
---

# Day/night switch picks dawn or dusk automatically

Filed 2026-12-01. Serves **daily-drive**. Split out of [wallpaper-transitions](wallpaper-transitions.md).

## The gap

PR #1032 ships the `dawn` (highlights first) and `dusk` (shadows first) transitions. The concept review reserved them for the automatic light/dark switch (`scoot look auto`, `crates/scootctl/src/look/auto.rs`), where a slow, ambient change is right. Today `look auto` applies the look with that look's own default transition, so the pair is reachable only by setting it by hand.

## What to do

- When `_auto-fire` applies a look, override the wallpaper transition: `dawn` going to a light look, `dusk` going to a dark one (`scoot_look::schema::Polarity`), with a longer duration (about 1.4 s or more).
- Carry the override without editing the look's files, for example an override on `LookApply` or `ReloadLook` that scoot passes on to the `[wallpaper]` hand-over and to the chrome fade's timing (PR #1053's `Reloaded.fade`).
- Add an opt-out flag on `look auto` and document it on the site.
- Mirror it in the lab (a day/night toggle in the transition player).
