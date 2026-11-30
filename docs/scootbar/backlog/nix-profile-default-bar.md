---
title: "Nix desktop profile: give the bar the built-in default layout"
status: "open"
area: "scootbar"
priority: "medium"
blocked: null
---

# Nix desktop profile: give the bar the built-in default layout

Filed 2026-11-30 from item 2u. Serves **daily-drive**: the desktop profile
is how most Nix users get the bar.

## The gap

scootbar's built-in default (`crates/scootbar/default-bar.toml`) applies
only when no `bar.toml` exists. The home-manager profile always writes one
(`nix/modules/scootbar.nix`: `push.notifications`, `bar.font`, the
pickers' commands), and a file replaces the default whole, so profile
users get the plain default layout (the clock alone) instead of the
three-section bar.

## What to do

Set the default's lists and module tables in the profile at `mkDefault`
(or read them from the embedded file at build time so they cannot drift),
placing `notifications` as the bell. This overlaps
[nix-profile-bell](nix-profile-bell.md): do both together. Update
`nix/tests.nix` and the reference page.

## Not in this ticket

Changing what the binary does with a file present.
