---
title: Theming
description: "Pick one of the eight looks, see what each file does, and make your own."
---

Make the whole desktop match one look: compositor ring and
background, bar colors, session wallpaper, GTK and Qt apps, cursor,
fonts, dark mode, the login screen, and the terminal, prompt, editor
and monitor configs, all from one `look` choice. Set it in [the desktop
profile](../desktop/look.md#pick-a-look):

```nix title="configuration.nix and home.nix"
programs.scoot = {
  desktop.enable = true;
  look = "linen";   # "afterglow" (default) | "hearth" | "nocturne" | "sumi" | "frostline" | "graphite" | "matte-ink" | null (no theming)
};
```

The default is `afterglow`; set `look = null` to theme nothing.
`programs.scoot.looks` lists the catalog (default: every shipped look; add
paths to your own look directories, or a flake's `lookPacks.<name>`).
Each activation runs [`scoot look sync`](../looks/index.md#scoot-look-sync):
a swap you make (`scoot look apply`, the `Mod+Shift+T` cycle, the IPC
request) takes effect at once and stays, and the declared `look` wins
again only when you change it.

| Look | Ring / background | Wallpaper | |
|---|---|---|---|
| [`afterglow`](https://github.com/scoot-sh/scoot/tree/main/looks/afterglow) (default) | gold `#f2b35c` on violet charcoal `#15131a` | dusk on Proxima b: a gold sun low over rust rock under a violet sky (ESO/M. Kornmesser, CC BY 4.0) | ![The afterglow look: a translucent capsule bar over two dark terminal cards, a gold ring, a low sun over a rust-red rocky plain under a violet sky](../../../assets/afterglow-preview.webp) |
| [`linen`](https://github.com/scoot-sh/scoot/tree/main/looks/linen) | violet ink `#4b4588` on cloud white `#f5f1f4` | a lilac cloudy sky with a rose-white cumulus (photo by Rodion Kutsaiev, CC0) | ![The linen look: a paper capsule bar over two light terminal columns, a violet focus ring, soft lilac and rose clouds in the open third](../../../assets/linen-preview.webp) |
| [`nocturne`](https://github.com/scoot-sh/scoot/tree/main/looks/nocturne) | periwinkle `#7da6ff` on deep indigo `#16161f` | a lit harbor city under aurora curtains | ![The nocturne look: a mono bar over two indigo terminal columns, a periwinkle ring, a lit harbor city under green and violet aurora in the open third, its landmark tower beside a crescent moon](../../../assets/nocturne-preview.webp) |
| [`hearth`](https://github.com/scoot-sh/scoot/tree/main/looks/hearth) | clay `#d97a54` on warm graphite `#1c1b1a` | desert spires against a banded ember sun | ![The hearth look: a floating capsule bar over two terminal columns on warm graphite, a clay focus ring, desert spires and a banded sun in the open third](../../../assets/hearth-preview.webp) |
| [`sumi`](https://github.com/scoot-sh/scoot/tree/main/looks/sumi) | paper `#dcd7ba` ring, gold `#c0a36e` accent, on ink `#1f1f28` | a hanko-red sun over misty ink ridges, a pagoda and a pine | ![The sumi look: a capsule bar over two ink-dark terminal columns, a paper-colored ring, a red sun and a pagoda behind the terminals, a gnarled pine in the open third](../../../assets/sumi-preview.webp) |
| [`frostline`](https://github.com/scoot-sh/scoot/tree/main/looks/frostline) | rose-peach `#ffb199` on navy `#151b2e` | a rose-lit snow peak, a crescent moon and a lit cabin | ![The frostline look: a frosted capsule bar over two navy terminal columns, a rose-peach ring, a snow peak and a lit cabin behind the terminals, a crescent moon in the open third](../../../assets/frostline-preview.webp) |
| [`graphite`](https://github.com/scoot-sh/scoot/tree/main/looks/graphite) | indigo `#7170ff` on near-black `#0f1011` | an indigo bloom over a dot grid | ![The graphite look: a flush bar over two near-black terminal columns, an indigo ring, a dark wallpaper with a faint indigo bloom](../../../assets/graphite-preview.webp) |
| [`matte-ink`](https://github.com/scoot-sh/scoot/tree/main/looks/matte-ink) | amber `#e68e0d` on black `#121212`, square corners | an amber halftone sun | ![The matte-ink look: a flush square bar over two black terminal columns, an amber ring, an amber halftone dot field](../../../assets/matte-ink-preview.webp) |

Each look's wallpaper is a WebP at 2560x1440. `fill` mode scales it to the
output, so on a 4K output fine detail is softer than at 1440p. Afterglow and
linen also ship 16:10, 21:9 and 9:16 crops, and scootbg picks the one
nearest each output's shape. Their photos are not MIT: the credit and
licence are in each look's `look.toml` and in the repository's `NOTICE`.

### Where the wallpaper's subject sits

Each wallpaper puts its subject (a sun, a moon, a peak, spires or a
building) in one third of the output. scoot opens new columns from the
left edge, so the side decides when you see it:

| Side | Empty workspace | One window open (default 1/2 column) | Looks |
|---|---|---|---|
| right | shows | shows | afterglow, linen, hearth, matte-ink, nocturne |
| left | shows | covered; the right half shows the rest of the scene | frostline, sumi |
| center | shows | covers about half of a subject at the center | none of the shipped looks |

Two default columns fill the output, so no side shows then. graphite has
no focal subject.

The side is the `composition` field of the look's `wallpaper.scene.json`:

| Field | Type | Default | Applies |
|---|---|---|---|
| `composition` | `"left"`, `"center"` or `"right"` | `"right"` | when the WebP is baked again |

```json
{ "version": 1, "composition": "left", "layers": [{ "type": "sky" }, { "type": "sun", "x": "focus" }] }
```

The `focus` anchor is the middle of that third. scoot loads only the WebP,
so a changed scene takes effect once it is baked again. The [design
lab](https://www.scoot.sh/lab/) bakes one in the browser with nothing to
install: paste a scene into the editor's **Scene** tab, **Validate** it and
**Apply to A**, or use the **Generate** tab to pick a scene and style,
compare variants and download the look's bundle (or the wallpaper alone,
2560 or 3840 pixels wide, where the scene is cheap enough to draw at that
size). The [lab README](https://github.com/scoot-sh/scoot/tree/main/lab#scoot-design-lab)
covers baking from a checkout.

### The example desktops

The desktop around each look (gaps, bar geometry and modules, launcher
and notification sizes, terminal size and padding) is in
[`docs/examples/<name>/`](https://github.com/scoot-sh/scoot/tree/main/docs/examples).
These are your own config files, not part of the look. To use one, copy
them to where each program reads its config:

```sh
ex=docs/examples/afterglow   # in a checkout of the repository
cp $ex/scoot.toml  ~/.config/scoot/config.toml
cp $ex/bar.toml    ~/.config/scoot/bar.toml
cp $ex/launch.toml ~/.config/scoot/launch.toml
cp $ex/notify.toml ~/.config/scoot/notify.toml
cp $ex/foot.ini    ~/.config/foot/foot.ini
```

Each replaces a file you may already have; merge by hand to keep your own
settings (`$XDG_CONFIG_HOME` replaces `~/.config` when it is set).
`config.toml` takes effect with `scoot msg reload`, the bar with
`scootbar msg reload`, the launcher at its next open, notifications with
`scootnotify msg reload`, foot in new terminals. The bar file names icon
glyphs from a Nerd Font: uncomment its `fallback-fonts` hint and point it
at a symbols font for them.

The example `foot.ini` carries a fixed palette. To have foot follow look
swaps, replace its `[colors]` section with
`include=~/.local/state/scoot/look/foot.ini`. That fragment also sets
foot's `background` and `foreground`; set them after the `include` line
to keep your own.

**foot needs no file of yours.** Inside a scoot session, a terminal
started without a `~/.config/foot/foot.ini` takes the active look's
colors, its `fonts.mono` at `fonts.terminal-size` (fontconfig's
`monospace` if that font is not installed), and a 12 px padding. scoot
puts `~/.local/state/scoot/look/xdg` first in `XDG_CONFIG_DIRS` (and in
`SCOOT_LOOK_XDG`) for the programs it starts. A `foot.ini` of your own
replaces that default whole. A swap reaches new terminals; running ones
keep their colors. More in [Terminal (foot)](../looks/index.md#terminal-foot).

> **Symptom:** foot is not themed in a scoot session.
> You have a `foot.ini` (it wins), the terminal was not started by scoot,
> or no look has been applied yet. Only programs scoot starts (keybindings,
> the launcher, `scoot msg action spawn`) get its `XDG_CONFIG_DIRS`;
> programs systemd starts do not, among them `foot --server` as a user
> unit and anything the scootbar unit spawns. `echo $XDG_CONFIG_DIRS` shows
> whether the look's entry is first. For a systemd-started foot, include
> `~/.local/state/scoot/look/foot.ini` from a `foot.ini` of your own.

### Looks from before 0.8

These names were retired in 0.8. Each keeps working everywhere a look is
named (the Nix options, `scoot look` and `scoot msg look-apply`, a look's
`extends`), as the look that replaced it, with a note:

| Retired | Now applies |
|---|---|
| `ginger-night` | `hearth` |
| `moonrise` | `sumi` |
| `music-desk` | `linen` |
| `radial-burst` | `afterglow` |
| `vinyl-sunset` | `frostline` |

`scoot look sync` (run by every Nix activation) moves a retired live choice
to its replacement; if you were still on the old default, `ginger-night`,
you move to `afterglow`. Re-running `install.sh --look NAME` applies that
look and removes the retired looks it installed earlier. On a plain binary
install, run `scoot look sync`. A look of your own with a retired name is
still yours and wins; rename it in your config to stop the note.

### Add-on looks

An add-on look ships outside the eight, so it is never scoot's default and
nothing installs it unless you ask. There is one:

| Look | Ring / background | Wallpaper | |
|---|---|---|---|
| [`evergreen`](https://github.com/scoot-sh/scoot/tree/main/addons/looks/evergreen) | pine `#2b8a55` ring, mint-pine `#5cc58a` accent, on near-black `#121212` | a lone fir on a white snowfield ("snowy pine", photo by Cristina Gottardi, [Unsplash License](https://unsplash.com/license)) | ![The evergreen look's chrome: a near-black capsule bar over two near-black terminal columns and a pine-green focus ring, over a flat snow-grey fill standing in for the photo](../../../assets/evergreen-preview.webp) |

evergreen is high contrast: near-black bar, windows, popups, launcher and
notifications over bright snow, text at 15.7:1, and one green. Its polarity
is `dark`, because polarity describes the chrome, not the wallpaper. The
preview above shows the chrome over the look's fill, not the photo: this
site carries only free images.

The Unsplash License lets anyone use and share the photo, but it is not a
free licence: it forbids selling it unmodified and compiling photos into a
service like Unsplash. So the add-on is its own package, and nixpkgs
counts it unfree (redistributable). Allow it by name:

```nix title="configuration.nix (or home.nix with standalone home-manager)"
nixpkgs.config.allowUnfreePredicate = pkg: builtins.elem (lib.getName pkg) [ "scoot-look-evergreen" ];
```

Then add it to the catalog from the flake's overlay and pick it:

```nix title="configuration.nix and home.nix"
programs.scoot = {
  looks = [ "afterglow" "linen" pkgs.scoot-look-evergreen ];
  look = "evergreen";
};
```

`looks` replaces the default list (every shipped look), so name the shipped
looks you keep. Without the allowance, evaluation stops with nixpkgs'
refusal, naming `scoot-look-evergreen`; nothing else changes. On NixOS,
`environment.systemPackages = [ pkgs.scoot-look-evergreen ];` alone also
makes it a choice for `scoot look apply evergreen` and the picker.

Without Nix, copy it from a checkout of the repository into your own
looks:

```sh
mkdir -p ~/.local/share/scoot/user-looks
cp -r addons/looks/evergreen ~/.local/share/scoot/user-looks/
scoot look apply evergreen
```

Its example desktop is in
[`addons/examples/evergreen/`](https://github.com/scoot-sh/scoot/tree/main/addons/examples/evergreen),
used like the [example desktops](#the-example-desktops) above.

### Where looks live

Each look's tokens live in `looks/<name>/look.toml`, in the [look
format](../reference/look-format.md), the same on a Nix install and a
plain binary install.

A headless session (`scoot --headless`) starts on a private copy of your
look choice, so swaps inside it never touch your desktop. `--tty` and
`--nested` sessions use your choice directly; `--private-look` gives any
session a private copy. See [Backends](./backends.md#private-look-state).

## What one look sets

The compositor and the bar read the active look as a layer under your own
files: per key, your file wins, then the look, then the app default
(`[wallpaper]` is one unit: a key of yours there keeps your whole
section). A swap never rewrites your files. GTK, Qt and the rest read the
files below, so a look change reaches newly started apps, and running ones
where their toolkit watches:

| File the profile writes | From the look | Takes effect |
|---|---|---|
| the look layer (`~/.local/share/scoot/rendered/<name>`, pointed at by the state link) | ring colors and widths, background, corners, cursor, bar colors and style, the wallpaper | live, on apply or sync |
| `~/.config/gtk-3.0/settings.ini`, `~/.config/gtk-4.0/settings.ini` | Adwaita (Adwaita-dark for a dark look), Adwaita icons, the look's proportional sans and cursor, the dark preference | Next launch; running apps do not re-read it (the keys that also live in dconf follow live, next row) |
| `~/.config/gtk-3.0/gtk.css`, `~/.config/gtk-4.0/gtk.css` | the look's text selection (GTK 3) and accent and surfaces (libadwaita) | Next launch: GTK 3 selection plus libadwaita follow; plain GTK 4 keeps its stock accent; running apps keep their palette (`gtk.css` is never re-read) |
| dconf `org.gnome.desktop.interface` (`color-scheme`, `gtk-theme`, `icon-theme`, `cursor-theme`, `cursor-size`, `font-name`), written by `scoot look apply` | `prefer-dark` for a dark look, `prefer-light` for the light one, the Adwaita theme in the look's polarity, Adwaita icons, the Mocu cursor at 24, the proportional sans | Live: GTK 4 and libadwaita follow through the portal; GTK 3 follows the theme, icons, cursor and font through GSettings directly (`color-scheme` means nothing to GTK 3) |
| `~/.config/qt6ct/qt6ct.conf` (through `QT_QPA_PLATFORMTHEME=qt6ct`) | the Adwaita Qt style in the look's polarity, Adwaita icons, and `custom_palette` pointing at the scheme below | Next launch for the style; running Qt apps keep their palette (an in-place scheme change fires no watcher in qt6ct 0.11) |
| `~/.config/qt6ct/colors/scoot-look.conf` | a color scheme generated from the look's palette (dark looks get a dark palette, the light look a light one) | Next launch; under the Adwaita style QWidget apps keep Adwaita's fixed palette instead; a style honoring `custom_palette` paints the scheme |
| `~/.config/fontconfig/conf.d/10-scoot-look.conf` | the proportional sans for sans-serif and system-ui, the terminal face for monospace, each only when it is the first family a client asks for | Next font lookup (fontconfig rescans lazily); `fc-cache` is not needed |
| `~/.config/foot/foot.ini` | the example's own file | foot on restart |
| `~/.config/starship.toml` | the example's own file | next prompt |
| `~/.config/helix/config.toml` + `themes/<look>.toml` | the example's own files | Helix on restart |
| `~/.config/nvim/colors/scoot-look.lua` (+ `plugin/scoot-look.lua` with `targets.editor.nvim.enable`) | the look's own colorscheme (loaded on demand; selected only with `nvim.enable`) | running nvim recolors live (its own file watcher); new nvim reads it at startup |
| `~/.config/btop/btop.conf` + `themes/<look>.theme` | the example's own files | btop on restart |
| `~/.local/share/fcitx5/themes/scoot-look/theme.conf` (needs `inputMethod.enable`) | a classic-UI theme generated from the look's palette (accent selection, background surfaces) | fcitx5 on restart (the unit restarts into a new theme) |
| `~/.config/fcitx5/conf/classicui.conf` (needs `inputMethod.enable`) | `Theme=scoot-look` (plus `DarkTheme=scoot-look` for the portal dark path) | fcitx5 on restart |
| ReGreet (NixOS, needs `greeter.enable`) | the session wallpaper behind the login card, the dark setting, the look's CSS and proportional sans | next login |

A home-manager module that writes one of these paths owns it: `gtk.enable`
owns the `settings.ini` files (and `gtk.css` with its `extraCss` or
theme), `qt.enable` with `qt6ctSettings` owns `qt6ct.conf`. The look
leaves an owned path alone and themes the rest. A key you set under
`org.gnome.desktop.interface` stays yours too.

The shipped looks carry their shape: rounded windows (square for
`matte-ink`), ring widths, bar padding and spacing. To keep square
windows, set `settings.appearance.corner_radius = 0`; your file wins per
key.

Two session variables carry the theme into Qt apps:
`QT_QPA_PLATFORMTHEME=qt6ct` and `QT_PLUGIN_PATH` (the qt6ct and
Adwaita-Qt plugin dirs). A value you set for the user session wins whole.
To add plugin dirs and keep the theme's, put them in
`home.sessionSearchVariables`.

Each themed piece can be turned off on its own, every one on by default.
See the [option table](../desktop/look.md#app-theme) for the full list:

```nix title="home.nix"
programs.scoot.desktop.theme.targets.lock.enable = false;  # with a swaylock daemon: keep swaylock's own style
```

`desktop.bar.enable` means "manage the bar at all" and is never a theme
switch.

## What stays a static file, and why

Generated from the look's palette, where the format is mechanical:
`settings.ini`, `gtk.css`, `qt6ct.conf` and its color scheme, the
fontconfig snippet, the ReGreet dark setting, the cursor and font names.
Installed as the example's own file, where the palette is placed by hand:
`foot.ini`, `starship.toml`, the Helix config and theme, the Neovim
colorscheme, the btop config and theme, and `regreet.css`. A terminal
palette is sixteen hand-placed hues, not six bar roles projected wider.

Writing your own `regreet.css`? Scope card rules to `frame.background`
(and `frame.background > border` for the inner border), never bare
`frame`, as the shipped sheets do.

> **Symptom:** an empty rounded card above Reboot/Power Off on the login screen.
>
> The greeter CSS styles bare `frame`, which also matches ReGreet's
> empty notification bar. Scope the card rules to `frame.background`.

The app accent is the bar's own accent, and the app surfaces are the bar's
background and foreground, so app text contrast equals bar text contrast.
Semantic colors (destructive, success, warning, error) stay the toolkit
defaults.

The looks set Inter for the bar and UI text (GTK and Qt apps, the greeter,
fontconfig sans-serif) and JetBrains Mono for terminals and editors;
`nocturne` and `matte-ink` put the bar in JetBrains Mono, and `matte-ink`
uses it everywhere. The profile installs the faces the look names.

## Dark mode, X11 and Flatpak

Each look is dark or light (`linen` light, the other seven dark). That
drives `gtk-application-prefer-dark-theme`, the Adwaita variant on both
toolkits, the toolkit keys `apply` and `sync` write, and the greeter's
dark setting. X11 apps through XWayland read the same `settings.ini` and
`qt6ct.conf`; no settings daemon runs for them, and the compositor
publishes the output scale. Flatpak apps need the config files exposed
into the sandbox; see the [Flatpak symptom](../desktop/look.md#app-theme).

## Stylix

With Stylix on (`stylix.enable`), the catalog gains a look named `stylix`,
made from the Stylix palette at build time, and the declared default
follows it. Nothing here needs Stylix, and nothing changes without it.

The `stylix` look carries the sixteen base16 slots, the sans-serif and
monospace faces, the `desktop` / `popups` / `applications` / `terminal`
sizes, the `popups` and `terminal` opacity, the cursor name and size, and
`stylix.image` with its scaling mode. Everything else (the wallpaper when
no image is set, the terminal hues and editor files, the night
temperature, the shape) comes from the base look. Dark or light follows
`stylix.polarity`. A face or cursor name the look format cannot carry is
left out with a warning, falling back to the base look's.

- `programs.scoot.stylix.enable` — Type: bool. Default: `true`.
  Make the `stylix` look and make it the declared default. Set to `false`
  to leave it out with Stylix present.
  ```nix title="home.nix"
  programs.scoot.stylix.enable = false;
  ```
- `programs.scoot.stylix.extends` — Type: null or string. Default:
  `"afterglow"` with the desktop profile on, null otherwise. The base look
  it extends; it resolves through `looks`, so list a custom base there.
  Null extends nothing: the Stylix palette alone.
  ```nix title="home.nix"
  programs.scoot.stylix.extends = "sumi";
  ```
- `programs.scoot.stylix.wallpaper.enable` — Type: bool. Default:
  `true`. Carry `stylix.image` into the look. Set to `false` for a solid
  color.
  ```nix title="home.nix"
  programs.scoot.stylix.wallpaper.enable = false;
  ```

The declared default, highest first: a `look` you set, then `stylix`, then
the profile's `afterglow`. To pin a look under Stylix, set `look`.

**One look everywhere needs the Stylix targets off.** scoot never writes a
path an upstream module owns, so with `stylix.targets.<app>.enable` on,
that app's files stay Stylix's whatever the look, and with an explicit
`look` the desktop stays split. `scoot look apply` names the apps Stylix
owns (the module lists them in `~/.config/scoot/look-stylix-targets`).
Turn off each target you want themed:

```nix title="home.nix"
stylix.targets.mako.enable = false;
```

A direct-module setup without the flake's overlay has no `scootbg`
package, so the wallpaper stays off. Set
`programs.scoot.wallpaper.enable = false` to run your own wallpaper daemon
(point `settings.wallpaper.command` at it, or leave the section to find
`scootbg` on `PATH`).

## Make a look

To try colors before writing any file, open the [design
lab](https://www.scoot.sh/lab/). It draws the desktop, bar, launcher,
notifications and lock screen from a look's tokens, checks each color
pair's contrast, and exports the `look.toml` with its wallpaper. It runs
in the page; nothing is uploaded.

Or start from a catalog look and watch the directory while you edit it.
No step needs Nix. See [Authoring](../looks/index.md#authoring) for the
full pass.

```sh
scoot look new my-green --from sumi       # writes user-looks/my-green/look.toml
scoot look new dusk --from-image dusk.jpg # or a whole look from your own wallpaper
scoot look watch ./my-green --no-toolkit  # validate and apply on every save
scoot look preview my-green --capture     # screenshot the look into preview.png
```

`new NAME --from BASE` writes a look with `extends = "BASE"`, inheriting
every token. `BASE` names a shipped, declared or user-authored look.
`new NAME --from-image PATH` builds a complete look from an image, every
contrast pair passing (see [From your own
wallpaper](../looks/index.md#from-your-own-wallpaper)). `watch DIR`
validates and applies on every save; an invalid save is refused and the
last good look stays. `preview --capture` renders the look in a private
headless session and writes `preview.png` beside its `look.toml`.

`scoot look validate DIR` checks a directory and `scoot look build DIR
--out OUT` renders it without applying. The manifest is the
[format](../reference/look-format.md). Your own looks live in
`~/.local/share/scoot/user-looks/`.
