---
title: Look and theme
description: "Pick a look, theme every app from it, and fetch a wallpaper from a link."
---

## Pick a look

`look` names the declared default, one entry of `programs.scoot.looks`
(default: every shipped look; add paths to your own look directories
beside the names). The default is `afterglow`. Each look renders into
the catalog at build time, and each activation runs `scoot look sync`:
the declared default wins when it changed, otherwise the live choice
stays. A swap (`scoot look apply`, the look-cycle key, the IPC
request) reloads each running app's look at once.

`programs.scoot.lookPackage` is the `scoot-look` binary that renders
the catalog: a package or null (default `pkgs.scoot-look`, from the
flake's overlay; without it, use
`inputs.scoot.packages.${system}.scoot-look`). Null installs no
catalog and no sync step.

| Look | Compositor ring / background | Bar |
|---|---|---|
| `afterglow` (default) | gold ring `#f2b35c`, violet charcoal `#15131a` | violet charcoal, white and gold (80 % opaque) |
| `hearth` | clay ring `#d97a54`, warm graphite `#1c1b1a` | graphite, warm white and clay |
| `linen` | violet ring `#4b4588`, cloud white `#f5f1f4` | cloud white, violet ink and violet |
| `nocturne` | periwinkle ring `#7da6ff`, indigo `#16161f` | indigo, lavender and periwinkle |
| `sumi` | paper ring `#dcd7ba`, ink `#1f1f28` | ink, paper and gold |
| `frostline` | rose-peach ring `#ffb199`, navy `#151b2e` | navy, white and rose-peach (55 % opaque) |
| `graphite` | indigo ring `#7170ff`, near-black `#0f1011` | near-black, white and indigo |
| `matte-ink` | amber ring `#e68e0d`, black `#121212`, square | black, grey and amber |

Every look ships its wallpaper. An old look name (`ginger-night`,
`moonrise`, `music-desk`, `radial-burst`, `vinyl-sunset`) still
evaluates as the look that replaced it, with a warning (see
[Theming](../scoot/theming.md#looks-from-before-08)).

`look = null` themes nothing. A look is presentation only (colors,
fonts, opacity, shape, cursor, wallpaper); layout (gaps, column
widths, module lists, binds) stays yours. Most shipped looks round
window corners; to keep them square, set
`settings.appearance.corner_radius = 0`.

**Precedence**, highest first, per key: a value you set (in
`settings`, in `theme.settings`, or in an app's own module), then the
active look, then the app default. So
`settings.appearance.background_color = "#123456"` beside
`look = "linen"` replaces that one color and keeps the rest. Keys that
Stylix sets in `settings` also sit above the look, so a live swap
cannot change them. A `[wallpaper]` key of yours replaces the look's
whole `[wallpaper]` section, and a `wallpaper.color` beside a look's
shipped `image` is refused: set your own `image`, or use
`look = null`.

Every look is previewed in [Theming](../scoot/theming.md), which also
covers making your own.

## Look targets (any app)

`programs.scoot.lookTargets.<name>` themes any app from a template you
give, rendered with the active look's tokens on every apply. It works
like a hand-written target (see [Look
targets](../reference/look-targets.md)) and needs neither the catalog
nor the profile.

| Option | Type / default | Effect |
|---|---|---|
| `lookTargets.<name>.template` | path or text, required | the template |
| `lookTargets.<name>.output` | string, required | where the rendered file lands, relative to the config home (`kitty/colors.conf`); ASCII only, no `..`, no absolute path, no hidden segments |
| `lookTargets.<name>.reload.argv` | list of string, default `null` (no reload) | the program and arguments run after a successful swap, never through a shell; a bare name on `PATH` or an absolute path |
| `lookTargets.<name>.reload.timeout_secs` | 1 to 300, default `null` (30 s) | when a hung reload is killed; a failed reload is a note, never a rollback |

```nix title="home.nix"
programs.scoot.lookTargets.kitty-colors = {
  template = ./kitty-colors.tmpl;
  output = "kitty/colors.conf";
  reload.argv = [ "kitty" "@" "set-colors" "--all" ];
  reload.timeout_secs = 10;
};
```

A name outside `[a-z0-9-]{1,32}` or a bad output fails evaluation.
`scoot look validate` checks the rest (symlinks out of the config
home, the reload program).

## App theme

One look themes every app: picking `linen` sets the GTK theme, the Qt
style, the cursor, the fonts and dark mode together. It applies on
rebuild/switch: new apps pick it up, running GTK apps re-read
`settings.ini` where the toolkit watches it, the rest on restart, the
greeter at the next login. The theme is files and session variables
only, with no daemon.

| Piece | Option | Type | Default | Notes |
|---|---|---|---|---|
| GTK apps | `desktop.theme.targets.gtk.enable` | bool | `true` | `settings.ini` (GTK 3 and 4): Adwaita or Adwaita-dark with the look's sans, cursor and dark preference, plus `gtk.css` with the look's accent and surfaces; dark mode reaches libadwaita through dconf `color-scheme` |
| Qt apps | `desktop.theme.targets.qt.enable` | bool | `true` | `qt6ct.conf` through `QT_QPA_PLATFORMTHEME=qt6ct`: the Adwaita Qt style in the look's polarity, Adwaita icons, and a color scheme from the look's palette |
| Cursor | `desktop.theme.targets.cursor.enable` | bool | `true` | Mocu at 24 px, for the compositor and, through `XCURSOR_THEME`/`XCURSOR_SIZE`, for X11 apps |
| Fonts | `desktop.theme.targets.fonts.enable` | bool | `true` | the look's sans for sans-serif and system-ui and its mono for monospace, through fontconfig; installs the faces the look names. A family still missing falls back with a note |
| Web-page fonts | `desktop.theme.fonts.compatPackages` | list of package | `[ pkgs.liberation_ttf pkgs.gyre-fonts ]` (`[ ]` off Linux) | metric-compatible stand-ins for Arial, Helvetica, Times and Courier, so pages that name them keep their layout; `[ ]` skips them (about 9 MB) |
| Login screen | `desktop.theme.targets.greeter.enable` | bool | `true` | the session wallpaper, dark setting, CSS and font on the login screen; needs `greeter.enable` |
| Terminal | `desktop.theme.targets.terminal.enable` | bool | `true` | the look's `foot.ini` |
| Prompt | `desktop.theme.targets.shell.enable` | bool | `true` | the look's `starship.toml` |
| Editor | `desktop.theme.targets.editor.enable` | bool | `true` | the look's Helix config and theme, plus a Neovim colorscheme named `scoot-look`, installed but not selected |
| Editor select | `desktop.theme.targets.editor.nvim.enable` | bool | `false` | select `scoot-look` in Neovim at startup; with home-manager's `programs.neovim`, select it in your own init instead |
| Monitor | `desktop.theme.targets.monitor.enable` | bool | `true` | the look's btop config and theme |
| Input method | `desktop.theme.targets.inputMethod.enable` | bool | `true` | an fcitx5 classic-UI theme from the look's palette; needs `inputMethod.enable` |
| Extra GTK keys | `desktop.theme.settings` | attrs of str | `{ }` | merged over the generated `settings.ini`, winning per key |

The look's fonts apply only when an app asks for a generic family
first (`sans-serif`, `system-ui`, `monospace`), as toolkits and
terminals do. A page or app that names a family (`Helvetica`,
`DejaVu Sans`) gets that family or its metric substitute. One that
names a missing family before the generic gets the system default for
that generic, not the look's face.

On NixOS the profile turns on `programs.dconf.enable` (your `false`
wins), which the dark-mode signal needs. With the profile only in your
home config, set `programs.dconf.enable = true;` in the system config.

Set a target to `false` to keep that app's own style while the rest
follows the look:

```nix title="home.nix"
programs.scoot.desktop.theme.targets.gtk.enable = false;  # my GTK is hand-tuned
```

The cursor is [Mocu](https://github.com/sevmeyer/mocu-xcursor), the
same art scoot draws as its [built-in
cursors](../scoot/appearance.md#the-built-in-cursors); busy cursors do
not animate. For another theme, set `desktop.theme.cursor.package` and
name it in `settings.appearance.cursor_theme`; set
`targets.cursor.enable = false` to leave the cursor alone.

If you theme an app through its own home-manager module
(`programs.foot`, `programs.starship`, `programs.helix`,
`programs.btop`, `gtk.enable`, `qt.enable` with `qt6ctSettings`), that
module owns its files and wins; the look stays out of them and themes
the rest.

`QT_PLUGIN_PATH`: a value you set in the systemd user environment
replaces the theme's whole. Put extra plugin directories in
`home.sessionSearchVariables` instead, so they compose with the
theme's.

> **Symptom:** a Qt app ignores the theme (default fusion look, wrong
> colors).
>
> Check `QT_QPA_PLATFORMTHEME` in the app's environment
> (`systemctl --user show-environment | grep QT_QPA`) and that
> `targets.qt` is on. A light palette in a dark look means the scheme
> did not apply: `custom_palette=true` and `color_scheme_path` in
> `~/.config/qt6ct/qt6ct.conf` should point at
> `colors/scoot-look.conf`. If Qt apps lose the theme from a launcher
> but not from a terminal, your own `QT_PLUGIN_PATH` is replacing the
> theme's; move it to `home.sessionSearchVariables`. Apps started
> before the switch keep the old theme until restarted.

> **Symptom:** a libadwaita app stays light under a dark look (or dark
> under the light one).
>
> Read the dconf key: `dconf read
> /org/gnome/desktop/interface/color-scheme` says `'prefer-dark'` for a
> dark look and `'prefer-light'` for the light one. If it is right, the
> app started before the switch; restart it.

> **Symptom:** a Flatpak app ignores the theme.
>
> The sandbox hides your config: `flatpak override
> --filesystem=xdg-config/gtk-3.0:ro --filesystem=xdg-config/gtk-4.0:ro
> <app-id>` (plus `--filesystem=/nix/store:ro` on NixOS), or install the
> matching `org.gtk.Gtk3theme.*` extension. Fonts and cursor need the
> same.

X11 apps read the same `settings.ini` and `qt6ct.conf` and follow the
output scale; the theme sets no `Xft.dpi`.

## Look-independent effects

Effects (shadow, fill, motion, card style, title weight) come from the
look, but the notifier's and launcher's own files win per key.
`desktop.theme.overrides` writes those keys for you, so one setting
applies to every look:

```nix title="home.nix"
programs.scoot.desktop.theme.overrides = {
  effects = { shadow = "soft"; motion = "spring"; };
  card.mark = "stripe";
  title.weight = 600;
};
```

| Option | Type / default | Written to |
|---|---|---|
| `desktop.theme.overrides.effects` | attrs of strings, numbers and booleans, `{ }` | `[effects]` of `notify.toml` and `launch.toml` |
| `desktop.theme.overrides.card` | same | `[card]` of `notify.toml` |
| `desktop.theme.overrides.title` | same | `[title]` of `notify.toml` |

The keys are listed in the notifier's
[Effects over any look](../scootnotify/configure.md#effects-over-any-look)
and the launcher's
[Effects over any look](../scootlaunch/panel.md#effects-over-any-look);
a bad value is ignored with a log line. `programs.scootnotify.settings`
and `programs.scootlaunch.settings` still win per key. A change reloads
the notifier in place; the launcher reads it at its next open.

> **Symptom:** the overrides are set and the launcher ignores them.
>
> `launch.toml` is only written when `programs.scootlaunch` is
> imported and enabled. The profile enables it when
> `desktop.launcher.daemon = "scootlaunch"`; otherwise import
> `homeModules.scootlaunch` and enable it.

## Wallpaper from a link

The session wallpaper ([scootbg](../scootbg/index.md)) can be an
`http(s)` URL: it downloads once, caches under `~/.cache/scootbg/`,
and shows like any image. Pin it with `sha256` so a changed file fails
instead of showing:

```nix title="home.nix"
programs.scoot.settings.wallpaper = {
  image = "https://example.com/hills.jpg";
  sha256 = "9f86d081884c7d659a2feaa0c55ad015a3bf4f1b2b0b822cd15d6c15b0f00a08";
  mode = "fill";
};
```

Until the download lands, or when it fails, the background color
shows and the log says why. Details are in [Wallpaper from a
link](../scootbg/from-url.md).
