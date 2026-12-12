---
title: scootbar theming
description: "Theme the bar from a look or Stylix — colors, fonts, and what wins per key."
---

The bar reads a look layer under its own file: `<state>/look/bar.toml`
merged per key, with the file winning every key it sets. A value set in
`settings` (Nix) or `bar.toml` always wins — per key, never wholesale.

## From a look

The layer carries colors, the popup state tints, the `[bar]` style keys
(including `shadow`, `fill` and `motion`, see [Shape, opacity and
depth](./configure.md#shape-opacity-and-depth)), the workspaces pill keys
and the per-module glyph icons; the full list is in [Look
layer](./configure.md#look-layer). It never carries geometry, placement,
module lists, commands or actions. `afterglow` (the default) takes a soft
shadow and a 240 ms spring over an 80 % opaque bar; `matte-ink` takes no
shadow and no motion. To keep the look's effects off (or on) whatever the
look says, use [`[effects]`](./configure.md#effects-over-any-look).

A bar without scoot has no state link. It pins a rendered fragment
instead:

```toml
[look]
layer = "/run/current-system/sw/share/scoot/rendered/hearth/bar.toml"
```

Without Nix, render the fragment with `scoot-look build` and point
`[look] layer` at it.

The shipped looks, and what each gives the bar:

| Look | Bar colors |
|---|---|
| `hearth` | graphite, warm white and clay |
| `linen` | cloud white, violet ink and violet |
| `nocturne` | indigo, lavender and periwinkle |
| `afterglow` (default) | violet charcoal, white and gold, 80 % opaque |
| `sumi` | ink, paper and gold |
| `frostline` | navy, white and rose-peach, 55 % opaque |
| `graphite` | near-black, white and indigo |
| `matte-ink` | black, grey and amber |

To opt out per target while the rest follows the look, use
`programs.scoot.desktop.theme.targets.<name>.enable`, the namespace every
desktop piece uses (as with the [lock screen](../desktop/idle-lock.md)).

## From Stylix

Without scoot, a bar under Stylix themes from the `stylix` look
instead of eval-time values: nothing from Stylix lands in `settings`.
With a scoot catalog in the configuration, the bar follows the
`stylix` look like any look (through `scoot look sync`) and this
path stays off.

- `programs.scootbar.stylix.enable` — Type: bool. Default: `true`.
  With Stylix enabled and no scoot look catalog in this configuration,
  render the `stylix` look's bar fragment at build time and pin it as
  the `[look] layer` in the rendered `bar.toml`. `false` turns the layer
  off. A `look.layer` you set in `settings` wins over the pinned one.
  ```nix title="home.nix"
  programs.scootbar.stylix.enable = false;
  ```

The fragment carries the regular face found in the Stylix sans package
(`DejaVuSans.ttf` for "DejaVu Sans", `Family-Regular.ttf` for Noto or a
Nerd Font). Variable fonts, `.ttc` collections and odd namings are not
resolved: the bar then keeps its default face, with a build-time warning.

With a catalog present the option does nothing and warns at evaluation,
because the bar follows the active look. Set it to `false` to silence the
warning.

Your file and flags win per key over the layer, as with any look. The six
tokens, and how icons follow them, are in [Colors](./configure.md#colors)
and [Icons](./modules.md#icons).
