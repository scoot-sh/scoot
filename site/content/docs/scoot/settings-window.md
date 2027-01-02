---
title: Settings window
description: "Set displays, touchpad, mouse and keyboard with clicks, also when Nix writes your config."
url: /scoot/settings-window/
sidebar_label: "Settings window"
order: 3
---

Open **Settings** from the launcher, or run `scootsettings`. It comes with
scoot, so there is nothing to install.

![The settings window on its Displays page in the afterglow look: two screens to drag, then the resolution and the size of text and windows](/images/settings-window.webp)

Every change counts at once. There is no Apply button, and **Reset this page**
at the bottom goes back to the defaults.

| Page | What you set |
|---|---|
| Displays | Where each screen is, its resolution and its scale |
| Touchpad | Tapping, right click, typing guard, pointer speed, scrolling direction, gestures |
| Mouse | Pointer speed and acceleration, scrolling direction, left-handed buttons |
| Keyboard | Layouts and their order, how keys repeat |

Drag a screen to where it stands on your desk. It snaps to the nearest edge,
so the pointer can always get across.

**A new resolution is tried first.** If you do not press **Keep** within 15
seconds, the old one comes back by itself, so a black screen needs no rescue.
What else you change for the screens meanwhile is kept or goes back with it.

## Where your settings are saved

scoot saves them in `~/.config/scoot/settings.toml`
([the settings file](./configure.md#the-settings-file)), and the window names
that file at the bottom. Your `config.toml` is never written.

What `config.toml` sets wins. The window shows such a row with a lock, and you
change it in that file.

**With Nix or home-manager** it works the same, with no rebuild for a change.
Rows that come from `programs.scoot.settings` have the lock. To commit what you
set with your dotfiles, name the file once:

```nix title="home.nix"
programs.scoot.settingsFile = "~/dotfiles/scoot/settings.toml";
```

See [Keep settings in your dotfiles](../reference/nix.md#keep-settings-in-your-dotfiles).

## Without a mouse

| Key | Does |
|---|---|
| `Tab`, `Shift+Tab` | Next and previous control |
| `Return`, `Space` | Use it: turn a switch, open a list or a page, choose a line or a scale |
| `Up`, `Down` | Move in a list, or to the previous and next control |
| `Left`, `Right` | Move a slider, or go to the previous and next control |
| `Shift` and an arrow | Send the chosen screen to that side |
| `Delete` | Remove the chosen layout |
| Letters, `Space` | Search in the list of layouts |
| `Escape` | Close a list, or go back from a new resolution |
| `Ctrl+W`, `Ctrl+Q` | Close the window |

Open one page directly with `scootsettings --page keyboard` (`displays`,
`touchpad`, `mouse` or `keyboard`). To bind that, use `spawn` in
[`[binds]`](./keybindings.md).

## Not in the window yet

Refresh rate and rotation, looks, and everything else in
[`config.toml`](./configure.md). [`scoot msg set`](../msg/requests.md) reaches
every other setting that applies live.

## Symptoms

> **Symptom:** "Settings" is not in the launcher.
> It only shows inside scoot. Started another way, a launcher needs
> `XDG_CURRENT_DESKTOP=scoot`, which scoot sets for what it starts.

> **Symptom:** the window says that scoot is not there.
> `scootsettings` talks to scoot over its socket. Run it inside the session, or
> set `SCOOT_SOCKET` as for [`scoot msg`](../msg/index.md).

> **Symptom:** the changes are gone after a restart.
> A `--headless` session, or one with `--config PATH` that names no settings
> file, does not save. The window says so at the bottom.

> **Symptom:** the window shows an old value after a change made elsewhere.
> Point at it or focus it: it reads the settings again then.

> **Symptom:** the window says that the running scoot is older.
> You updated scoot, and the session still runs the one from before. Log out
> and in again.
