# Research B: polished desktop "looks" for scoot

Date: 2026-11-28. Method: shallow clones of the real sources where possible
(Omarchy, Nuxt UI, niri, Zed, ray.so, an Anysphere theme port) and the live
production CSS of linear.app and cursor.com, pulled with curl and grepped for
custom properties. Values marked **[src]** were read from source or shipped
CSS. Values marked **[mem]** come from memory and were not re-verified.

Context on scoot (read-only look at `/home/user/scoot`): looks already exist
(`looks/{moonrise,ginger-night,music-desk,radial-burst,vinyl-sunset}/look.toml`)
with `[palette]` (background, foreground, dim, accent, urgent, hover, focus,
border), `[terminal]` 16 colors, `[fonts]`, `[opacity] bar`, `[shape] radius /
ring-width`, `[wallpaper]`, `[night]`, `[apps.*]`. scootui already has
cached-table soft shadows (`paint/depth.rs`: soft (4,12,92), deep (10,28,140),
glow (0,16,130)), analytic rounded fills and gradient fills
(`paint/rounded.rs`), and ab_glyph for text. There is no blur anywhere. So the
concepts below use that schema, plus a few proposed tokens (surface levels,
hairline alpha, highlight).

---

## 1. Omarchy (basecamp/omarchy, `main` @ cafb698, 2026-11-27, version 4.0.0.alpha)

Source: https://github.com/basecamp/omarchy (`themes/*/colors.toml`,
`default/themed/*.tpl`, `default/hypr/looknfeel.lua`, `shell/Commons/Style.qml`,
`manual/43-making-your-own-theme.md`).

### How the theme system works now (big change since 2025)
- **One file per theme: `colors.toml`** [src]. It holds `mode`, `accent`,
  `selection`, `muted`, four background steps (`darker_background`,
  `dark_background`, `background`, `lighter_background`), four foreground steps
  (`dark_`, `light_`, `bright_foreground`, `foreground`), eight hues
  (red/yellow/orange/green/cyan/blue/magenta/brown) plus six `bright_*`, and an
  optional `hyprland_active_border` gradient.
- Everything else is **generated from templates** (`default/themed/*.tpl`, with
  `{{ accent }}`, `_strip` and `_rgb` modifiers, `{{ mix fg bg 34% }}`). The
  targets are foot, alacritty, ghostty, kitty, btop, chromium, hyprland,
  neovim, helix, vscode, obsidian, qt, the keyboard RGB, fcitx5, the AI tools,
  and `shell.toml`. Users can drop their own `.tpl` files into
  `~/.config/omarchy/themed/`.
- **Waybar, walker and mako are gone.** 4.0 runs **one Quickshell (QML)
  process**: bar, menu, launcher, notifications, OSD, polkit and lock all read
  `shell.toml`. This is the direct analogue of scootbar, scootlaunch and
  scootnotify sharing scootui. Security rule: themes installed from a repo
  lose `.lua`, terminal configs and `vscode.json`, so "a theme changes what
  your desktop looks like, never what it runs". scoot-look's allowlist should
  match this.
- Light mode: set `mode = "light"`. Per-theme extras: `preview.png`,
  `unlock.png` (transparent PNG for the lock screen), `backgrounds/`
  (installed separately by `omarchy-themes-backgrounds`), and `keyboard.rgb`.
- The GUI theme maker, **Aether**, builds a theme from colors and a
  background search.

### `shell.toml` defaults [src] (this is the whole visual grammar)
- **Bar:** opaque `background`, height 26 (top/bottom) or 28 (left/right) at
  font base 12, and it scales with the font. `active` = red for
  attention-seeking modules.
- **State ladder, every control** (fill alpha / border alpha / border width):
  - normal: fg 0.04 / 0.40 / 1px
  - hover and keyboard cursor: fg 0.08 / 0.25 / 1px
  - focus: same as hover, on purpose ("mouse hover, keyboard cursor, and tab
    focus all read as the same state")
  - selected: fg 0.18 / 1.0 / 0px
  - pressed: 0.22
  - selection: 0.35
  
  All states are foreground at an alpha, never a new color.
- **Spacing scale (px):** xxs 2, xs 3, sm 4, md 6, lg 8, xl 10, xxl 12,
  xxxl 14, huge 18.
  - Controls: gap 8, padding 10×6, height 28; popup row 28.
  - Rows: gap 8, padding-x 12.
  - Panels: gap 14, padding 18; popup padding 14.
  - Widths: dropdown 240.
  
  A single `scale` multiplies all of these, and the whole scale tracks
  font size.
- **Type scale from base 12:** caption 10, body-small 11, body 12, subtitle
  13, title 14, heading 16, display 24, display-large 28; icons 11/14/18. The
  family is whatever `monospace` resolves to (JetBrainsMono Nerd Font by
  default). Omarchy is mono everywhere, and that is part of its look.
- **Borders link every surface to the window border.** Popups,
  notifications, lock and polkit use `hyprland.active-border` (the same
  gradient as the focused window). The launcher and menu use
  `active-border-foreground`.
- **Launcher and menu:** card at 0.95 alpha over a full-screen scrim of `bg`
  at 0.5. The selected row is fg at 0.08 fill, `accent` text and a 0.25
  border. Tooltip 0.97. Lock input card 0.8, selection accent 0.45.
- **Corner radius** in the shell mirrors Hyprland `decoration:rounding`.
  `gapsOut` is **half** of Hyprland's `gaps_out`, because the full value
  "feels too cavernous" from a panel to the screen edge.

### Hyprland look-and-feel defaults [src]
- **Geometry:** gaps_in 5, gaps_out 10, border 2, **rounding 0**. Shadow
  off, blur off.
- **Default active border:** gradient `rgba(33ccffee) → rgba(00ff99ee)` at
  45°. Inactive `rgba(595959aa)`.
- **Motion curves:** easeOutQuint (0.23,1,0.32,1), quick (0.15,0,0.1,1),
  almostLinear (0.5,0.5,0.75,1).
- **Durations** (tenths of a second, cut 20% from the old values because
  250 ms "felt rushed, the originals a touch slow"): windows 303 ms;
  windowsIn 328 ms popin 87%; windowsOut 119 ms linear; fadeIn 138 ms;
  border 431 ms; layersIn 320 ms fade; layersOut 120 ms. Workspace animation
  is **off**.
- **Glassy toggle** (`glass.lua`): blur size 4, passes 2, brightness 0.75,
  noise 0.01, vibrancy 0.35. **Off automatically when Hyprland renders on
  llvmpipe/softpipe** (`software-rendering.lua` makes it "Animations Off: no
  animations, blur or shadows"). Omarchy itself treats blur and shadow as
  GPU-only luxuries. scoot needs cheaper stand-ins (see §6).
- **Floating-workspace shadow:** range 16, power 3, `rgba(00000035)`.

### Bundled themes (24 as of 2026-11-27) [src: colors.toml]
| theme | mode | bg | lighter bg | fg | accent | notes |
|---|---|---|---|---|---|---|
| tokyo-night | dark | #1a1b26 | #24283b | #a9b1d6 | #7aa2f7 | darker #0e0e14, muted #414868, sel #292e42; the default; mono lock overrides |
| catppuccin | dark | #1e1e2e | #313244 | #cdd6f4 | #89b4fa | mocha |
| catppuccin-latte | light | #eff1f5 | #dce0e8 | #4c4f69 | #1e66f5 | |
| rose-pine | **light** | #faf4ed | #f2e9e1 | #575279 | #56949f | Dawn variant |
| kanagawa | dark | #1f1f28 | #223249 | #dcd7ba | #dcd7ba | accent = fg (no hue accent); border rgb(dcd7ba); terminal opacity .99 |
| everforest | dark | #2d353b | #343f44 | #d3c6aa | #7fbbb3 | |
| gruvbox | dark | #282828 | #3c3836 | #d4be98 | #7daea3 | material variant |
| nord | dark | #2e3440 | #3b4252 | #d8dee9 | #81a1c1 | |
| matte-black | dark | #121212 | #1e1e1e | #bebebe | #e68e0d | single amber accent on near-black |
| ristretto | dark | #2c2525 | #3d2f2a | #e6d9db | #f38d70 | Monokai Pro Ristretto, warm brown-black |
| flexoki-light | light | #FFFCF0 | #E6E4D9 | #100F0F | #205EA6 | paper/ink |
| hackerman | dark | #0B0C16 | #151828 | #ddf7ff | #82FB9C | border gradient 26a269→2ec27e 45° |
| ethereal | dark | #060B1E | #131a3a | #ffcead | #7d82d9 | peach text on deep navy |
| jade-horse | dark | #142620 | #203b31 | #dfede5 | #8bcbb1 | jade green |
| lumon | dark | #16242d | #1b2d40 | #d6e2ee | #8bc9eb | Severance; border #f2fcff; **tinted shadow** #6fb8e3 range 6 power 4; monochrome blues |
| retro-82 | dark | #05182e | #0a2540 | #f6dcac | #faa968 | synthwave sunset on navy |
| last-horizon | dark | #0c0b0c | #0c0b0c | #FAFCFB | #b59790 | grey gradient border 8a8588→e2dddc |
| solitude | dark | #101315 | #101315 | #cacccc | #798186 | rounding 6, rounding_power 3 (squircle) |
| starship | dark | #1c1c1e | #2c2c2e | #f5f5f7 | #ff9f0a | **Apple system colors** (systemGray6/5, orange) |
| vantablack | dark | #000000 | #1a1a1a | #ffffff | #8d8d8d | pure greyscale |
| white | light | #ffffff | #c0c0c0 | #000000 | #6e6e6e | pure greyscale |
| lupine | light | #fafafa | #f5f5f5 | #212121 | #3264eb | |
| miasma | dark | #222222 | #2c2c2c | #c2c2b0 | #78824b | olive/earth |
| anduril-bluechip | dark | #0a0b0c | #1a1c1e | #d6d4cd | #3d7bff | ships a `hardware/` dir |

Osaka Jade has **moved out of the repo** into
`github.com/omacom/omarchy-osaka-jade-theme` (migration 1787481314.sh
reinstalls it for users who had it). Extra themes are listed at
https://omarchy.org/themes/.

**Most admired and why** [mem, community consensus]:
- Tokyo Night: the coherent default, cool and calm.
- Matte Black: DHH's showcase. Near-black with one amber accent, the
  restraint is the point.
- Osaka Jade and Ristretto: unusual hue families (jade-teal, coffee brown)
  that do not look like yet another blue-purple theme.
- Kanagawa: ink-wash wallpaper and paper-colored text.
- Lumon, Retro-82 and Last Horizon: strong wallpaper-led concepts.

What makes them land is less the palette than: (1) a **hand-picked wallpaper
that shares the palette**; (2) the **window border, popup border, notification
border and lock input share one gradient**; (3) everything else is opaque,
square and mono. A theme reads as a single object.

---

## 2. Nuxt UI v4 (nuxt/ui `main` @ 2026-11-26)

Sources: https://ui.nuxt.com/docs/getting-started/theme/css-variables,
https://ui.nuxt.com/docs/getting-started/theme/design-system, `src/theme/*.ts`,
`src/runtime/index.css` in https://github.com/nuxt/ui.

- **Semantic colors** [src]: primary green, secondary blue, success green,
  info blue, warning yellow, error red, **neutral slate**. Each is a full
  Tailwind 50–950 ramp.
  - Light uses shade **500**, dark uses **400** (a lighter shade in dark mode
    for contrast).
  - Nuxt brand green: 400 `#00DC82`, 500 `#00C16A`, 600 `#00A155`.
- **Text ladder from one neutral ramp** [src], shown as light → dark:
  - dimmed 400 → 500
  - muted 500 → 400
  - toned 600 → 300
  - default 700 → 200
  - highlighted 900 → white
  - inverted white → 900
- **Surfaces** [src], light → dark:
  - bg white → 900
  - bg-muted 50 → 800
  - bg-elevated 100 → 800
  - bg-accented 200 → 700
  - bg-inverted 900 → white
- **Borders** [src], light → dark: border 200 → 800; muted 200 → 700;
  accented 300 → 700.
- **Base values** [src]: `--ui-radius: 0.25rem` (4px base, so
  rounded-md = 6, rounded-lg = 8). Container 80rem, header height 4rem.
  Example `--ease-out: cubic-bezier(0.16,1,0.3,1)` (expo-like).
- **Tailwind v4 slate** [partly src via cursor.com CSS, partly mem]: 200
  #e2e8f0, 300 #cad5e2, 400 #90a1b9, 500 #62748e, 600 #45556c, 700 #314158,
  800 #1d293d, 900 #0f172b, 950 #020618.
- **Component recipes** [src]:
  - Button: `rounded-md font-medium`; md `px-2.5 py-1.5 text-sm gap-1.5`.
    - *outline* `ring-inset ring-{c}/50`, hover `bg-{c}/10`
    - *soft* `bg-{c}/10`
    - *subtle* `ring-{c}/25 bg-{c}/10`, hover /15
    - *neutral outline* `ring-accented bg-default hover:bg-elevated`
    - focus `outline-3 outline-{c}/25`
  - Card: `rounded-lg`; *outline* `bg-default ring ring-default divide-y`;
    *subtle* `bg-elevated/50 ring`.
  - Modal: `rounded-lg shadow-lg ring ring-default`, overlay `bg-elevated/75`,
    open `scale-in 200ms ease-out`.
  - Toast: `bg-default shadow-lg rounded-lg ring ring-default p-4 gap-2.5`.
  - Tooltip: `h-6 px-2.5 text-xs rounded-sm ring shadow-sm`,
    `scale-in 100ms`.
  - Kbd md: `h-5 min-w-20px text-[11px] rounded-sm font-medium uppercase`.
  - CommandPalette:
    - input h-12 (md)
    - item `p-1.5 text-xs`, highlight is a `before:` pseudo with
      `inset-px rounded-md bg-elevated/50`
    - leading icon `text-dimmed`, turning `text-default` when highlighted
    - kbd hints joined by "·"
- **Why it feels polished:**
  - Every surface carries a **1px ring (inset box-shadow) instead of a
    border**, so it never shifts layout.
  - **Alpha-tints of the semantic color** do every state (/10, /15, /25,
    /50, /75).
  - There are only 3 neutral surface steps.
  - Dark mode lifts color shades by one stop.
  - Motion is short (100–200 ms) and uses one ease-out curve.

---

## 3. Cursor (cursor.com and the editor)

Sources: production CSS behind https://cursor.com (curl of
`/marketing-static/_next/static/immutable/chunks/*.css`),
https://cursor.com/help/customization/themes, and
https://github.com/hasokeric/cursor-anysphere-theme (a port of the original
Anysphere theme).

- **cursor.com 2025–26 brand: warm paper neutrals and one hot accent** [src]
  - Dark: bg `#14120b`; cards `#1b1913` → `#1d1b15` → `#201e18` → `#26241e`
    → `#2b2923` (about 2–3 L* per step, all tinted warm yellow-brown); fg
    `#edecec`, fg-02 `#d7d6d5`.
  - Light: bg `#f7f7f4`; cards `#f2f1ed` → `#f0efeb` → `#ebeae5` →
    `#e6e5e0` → `#e1e0db`; fg `#26251e`; a warm card `#f3ede6`.
  - **Every border, secondary text and fill is fg mixed in OKLab at an
    alpha.**
    - borders: 2.5%, 5%, 10% (default), 20% (bright), 60% (info)
    - text: sec 60%, mid 50%, tertiary 40%; product text 92%
    - fills: 1, 2.5, 5, 7.5, 8, 10, 15, 20%
  - Accent `#f54e00` (orange), accent-bg 10%, strong 25%. ANSI green
    `#1f8a65`, red `#cf2d56`; diff lines green 8%, red 6%.
  - **Shadow is almost nothing:** `--shadow-flyout: 0 0 1rem #00000005,
    0 0 .5rem #00000002`. Outline instead of shadow:
    `0 0 0 1px border-02`.
  - Type: sans `CursorGothic` (custom), `cursorDisplay`, mono `berkeleyMono`
    / `cursorMono`, serif **EB Garamond** for editorial text (70 uses).
    Weights 300/400/500/600/700.
  - Radii: 2, 4, 8 (md), 0.5rem, 0.75rem, 1rem, 1.5rem.
  - Motion: `--duration: .14s`, slow `.25s`; ease-out (0,0,.2,1); spring-ish
    (.25,1,.5,1).
- **Editor:**
  - Themes are Default Dark Modern, **Cursor Dark**, and Cursor Dark
    Midnight [src help page, forum].
  - The original Anysphere Dark [src port] is **one surface for everything**:
    editor, sidebar, activity bar, title bar, panel and tabs all `#181818`.
  - Structure comes **only from hairlines**: tab border `#292929`, sidebar
    border `#383838`. Input `#212121`, hover `#2a282a`, selection `#163761`,
    line numbers `#535353`, fg `#d6d6dd`, accent `#228df2`.
  - `focusBorder` is transparent: no focus rings in chrome.
- **App chrome** [mem]:
  - Cursor 2.x: agents-first layout, with an agent sidebar, a chat pane on
    `editor.background` (on purpose, per the forum), and a compact tab strip.
  - The command palette is VS Code's, recolored.
  - The look is "flat monochrome slab, hairline-separated, one blue".

---

## 4. Linear (app and linear.app)

Sources: https://linear.app/now/how-we-redesigned-the-linear-ui (2024-03-28)
and production CSS of https://linear.app (10 stylesheets, curl).

- **Theme generator** [src blog]: themes moved from HSL to **LCH**, and from
  98 hand-set variables to **3 inputs: base color, accent color, contrast**.
  Contrast runs about 30–100 and gives high-contrast themes for free. The
  same generator now makes the built-in light and dark themes. Elevations
  (background, foreground, panels, dialogs, modals) are LCH lightness
  offsets. In polish they **limited how much "chrome" (blue) feeds the
  neutrals**, for a more neutral grey. Text and icons were pushed further
  from the background in both modes.
- **Typography** [src]: `"Inter Variable"` with `font-feature-settings: "cv01",
  "ss03"` and `"opsz" auto`. Mono is **Berkeley Mono** with `"cv01","ss02"`.
  Serif display is Tiempos Headline. Headings in the app use Inter Display.
  - **Odd variable weights:** normal 400, **medium 510, semibold 590, bold
    680**, light 300. These sit between the stock instances and are a big
    part of why Linear text looks "crisp but not heavy".
  - **Sizes (rem):** micro .6875/.75, mini .75/.8125, small .8125/.875,
    regular .9375/1, large 1.0625–1.125. Titles: 1.0625, 1.25, 1.5, 2, 2.5,
    3, 3.5.
  - **Tracking tightens with size:** regular -0.011em, mini -0.01em,
    titles -0.012em up to 1.5rem, then -0.022em. Line height 1.6 for body,
    1.1–1.33 for titles.
- **Surface ladder (dark)** [src]:
  - Marketing bg `#010102`.
  - levels 0–3: `#08090a`, `#0f1011`, `#141516`, `#191a1b` (about 1.5–2 L*
    steps).
  - bg-secondary `#1c1c1f`, tertiary `#232326`, quaternary `#28282c`; panel
    `#0f1011`.
  - Translucent variants: `#ffffff08`, `#ffffff12`, `#ffffff26`, `#ffffff0d`.
- **Surface ladder (light)** [src]: `#fff`, `#f8f8f8`, `#f4f4f4`, `#f0f0f0`;
  secondary `#f9f8f9`; borders `#e9e8ea`, `#e4e2e4`, `#dcdbdd`.
- **Borders and lines (dark)** [src]: border-primary `#23252a`, i.e.
  `#ffffff14` (8% white); secondary `#34343a` (12%); tertiary `#3e3e44`
  (15%). Translucent `#ffffff0d` (5%). Lines `#37393a`, `#202122`,
  `#18191a`, `#141515`.
- **Text (dark)** [src]: primary `#f7f8f8`, secondary `#d0d6e0` or
  `#b4bcd0`, tertiary `#8a8f98`, quaternary `#62666d`. The cool blue-grey
  secondary text is the "chrome" tint they kept.
- **Accent** [src]: `#7170ff` (hover `#828fff`), tint `#18182f`; brand bg
  `#5e6ad2`.
- **Radii** [src]: 4, 6, 8, 12, 16, 24, 32, circle, pill.
- **Shadows (dark)** [src]: low `0 2px 4px #0000001a`, medium `0 4px 24px
  #0003`, high `0 7px 32px #00000059`. **stack-low** is a 5-layer stack plus
  an **inset `0 -1px 1px #0000001c`**, i.e. the inner bottom-edge shade
  that makes buttons feel pressed in.
- **Motion** [src]: `--duration: .18s`, the full Penner ease set; the app
  favors ease-out-quint (.23,1,.32,1), the same curve Omarchy uses.
- **Density and chrome** [src blog, mem]: an "inverted L" (sidebar plus
  header) that wraps the content.
  - Sidebar rows about 28px, 13px text, 16px icons. Icons and labels sit on
    a strict vertical rhythm "using Apple standards as reference".
  - Header height 57–72px on marketing; page inline padding 24px.
  - Cmd-K: a centered card about 640px wide on level-2 bg with a 1px
    8%-white border and shadow-high. Rows about 36–40px with an icon, a
    label and right-aligned shortcut kbds. The selected row is a 5% white
    fill, not an accent color.

---

## 5. Bonus references

- **niri** (https://github.com/YaLTeR/niri `resources/default-config.kdl`)
  [src]:
  - Layout: gaps 16. Focus ring width 4, active `#7fc8ff`, inactive
    `#505050`. Border (off by default) active `#ffc87f`, urgent `#9b0000`.
  - Shadow: softness 30, spread 5, offset 0,5, `#0007`.
    `geometry-corner-radius 12` in the example window rule.
  - Animations [mem]: springs (damping 1.0, stiffness 800) for
    horizontal-view movement; window-open 150 ms ease-out-expo.
  - What to steal: **the focus ring is drawn outside the window, so it is
    a cheap 9-slice ring**, plus springs for the column scroll.
- **Zed One Dark** (`assets/themes/one/one.json`) [src]:
  - Colors: background/title/status `#3b414d`; surface/panel/tab bar
    `#2f343e`; editor and active tab `#282c33`; border `#464b57`, variant
    `#363c46`, focused `#47679e`; text `#dce0e5`, muted `#a9afbc`,
    placeholder `#878a98`, accent `#74ade8`; hover `#363c46`, selected
    `#454a56`.
  - Fonts: UI `.ZedSans` 16 weight 400, buffer `.ZedMono` 15. [mem: ZedSans
    = IBM Plex Sans, ZedMono = Lilex, both OFL.]
  - What to steal: **the active tab is the same color as the editor**, so it
    "opens into" the content. There are three surface steps only, and Zed
    renders all of this with a GPU-free-friendly flat model.
- **Raycast** (themes at https://themes.ray.so, schema from
  https://github.com/raycast/ray-so) [src schema]:
  - A theme is just `background`, `backgroundSecondary`, `text`,
    `selection`, `loader` plus 7 hues. Example Vesper Dark: bg `#101010`,
    text `#F2F2F2`, selection `#FFFFFF`, orange `#FFC799`.
  - The Raycast manual says the editor takes "background, primary text,
    support color". That is the same 3-input idea as Linear.
  - [mem] Window about 750×475, radius about 12, search 18px, rows 40px,
    footer action bar with kbd hints.
  - What to steal: **the selection is white at a low alpha, not the accent**,
    and the footer hint bar makes it feel like an app, not a list.
- **macOS 26 Tahoe, Liquid Glass** [mem, WWDC 2025]:
  - Translucent material with specular edge highlights and lensing.
  - **Concentric radii:** an inner radius equals the outer radius minus the
    padding.
  - Menu bar fully transparent; floating, inset sidebars.
  - What to steal without the GPU: **concentric radii**, the **1px top-edge
    specular highlight** (white about 15–25% fading to 0), floating
    sidebars and bars inset from the screen edge, and a "Reduce
    transparency" fallback that becomes the default on CPU.
- **Arc** [mem]: the window "frame" is a tinted wallpaper-like gradient and
  the content is an inset rounded card with a soft shadow, so the chrome
  *is* the theme color. What to steal: **an output background as a 2-stop
  gradient tinted from the look, with windows as inset cards on it.** This
  is cheap: the gradient is the wallpaper.
- **r/unixporn standouts (Hyprland/niri, 2025–26)** [mem]: what recurs:
  - a thin floating pill bar with 8–12px margin
  - one hero wallpaper with the palette pulled from it (matugen/pywal style)
  - mono-and-sans pairing
  - 2px rings in an accent gradient
  - a big clock or calendar widget in serif or condensed display type
  - generous gaps (12–20)

---

## 6. Polish techniques, with software-rasterizer cost

Cost assumes pixman or scootui CPU painting, damage-limited, 1080p–4K.

1. **1px hairline borders at low alpha** (Linear 5/8/12/15% white, Cursor
   2.5/5/10/20% fg, Nuxt `ring`). **Cheap.** Only perimeter pixels get one
   blend each. Also prefer an inset "ring" that does not change layout.
2. **Layered surfaces with tiny luminance steps.** Linear's levels are about
   1.5–2 L* apart, Cursor's 2–3 L*, Nuxt and Zed use 3 surfaces. **Cheap,
   effectively free.** These are opaque solid fills (store, no blend). Keep
   surfaces opaque and get "depth" from the step plus the hairline, not from
   alpha.
3. **Tinted neutrals generated from 3 inputs** (Linear base/accent/contrast in
   LCH, Raycast bg/text/support, Omarchy's 4 bg and 4 fg steps). **Free at
   runtime.** Compute it once in scoot-look at load (OKLCH). Linear's lesson:
   cap how much accent hue leaks into the neutrals (chroma ≤ about 0.01–0.02).
4. **One alpha ladder for all interactive states** (Omarchy 0.04 / 0.08 /
   0.18 / 0.22 / 0.35; Nuxt /10 /15 /25 /50 /75; Cursor 1–20%). Selection is
   fg at an alpha, not the accent. **Free.** It is one blend per state rect.
   It also guarantees one consistent state language across bar, launcher and
   notifications.
5. **Restrained single accent.** Matte Black amber, Cursor orange, Linear
   indigo. The accent is used only for the focused ring, the active workspace
   dot, the caret and the primary button. **Free.**
6. **Inner top-edge highlight and bottom shade** (Linear stack-low inset
   `0 -1px 1px #0000001c`; Tahoe specular edge). A 1px row of white at about
   6–12% on the top edge of cards and bar, optionally a 1px darker bottom
   row. **Cheap.** It is one row per surface. Use a horizontal fade to 0 at
   the corners via the existing gradient code.
7. **Typography craft.** Inter Variable with cv01/ss03, weights 510/590
   instead of 500/600, negative tracking (-0.011em body, -0.022em display),
   tabular numerals for clock, battery and CPU in the bar, opsz. **Moderate**
   on ab_glyph:
   - GSUB features (tnum, cv01) need a shaper, and variable weights need
     instancing.
   - **Cheaper:** pick static instances once at load (or ship pre-instanced
     Inter 510/590 TTFs; Inter is OFL).
   - Do *manual* tabular digits: advance every digit by the max digit
     advance and center it in the cell. No shaper needed, zero per-frame
     cost.
   - Apply tracking as a fixed advance delta at layout.
   - Cache rasterized glyphs (already effectively done).
8. **Soft drop shadows** (Linear high `0 7px 32px #00000059`, niri softness 30
   spread 5, Nuxt `shadow-lg`). **Moderate.** A naive Gaussian per frame is
   expensive. **scootui already does the right thing** (cached
   per-(radius, blur) falloff tables, only shadow pixels written). For
   compositor window shadows, use the same 9-slice idea:
   - build the corner and edge strips once per (radius, blur)
   - paint only on damage
   - never paint under the opaque window
   - skip shadows entirely in tiled columns and keep them for
     floating/overlay surfaces (what Omarchy does)
9. **Backdrop blur, "glass"** (Hyprland glassy: size 4, passes 2,
   brightness 0.75, vibrancy 0.35; Tahoe). **Expensive.** It is per pixel,
   multi-pass, and must re-run whenever anything underneath changes.
   Omarchy turns it off on llvmpipe. **Cheaper:**
   - **Pre-blurred wallpaper snapshot.** scootbg (or scoot-look) blurs the
     wallpaper once when it is set: downsample 4×, 3 box-blur passes, which
     is O(n) and a few ms per 1080p frame once. Then hand bar and panels the
     matching region.
   - A layer-shell bar with an exclusive zone **only ever sits over
     wallpaper**, so this is *exactly* correct for the bar.
   - For the launcher or notifications over windows, either freeze a
     one-shot blurred snapshot at open (one-time cost, then static) or use a
     tinted scrim with baked grain.
   - Add 1–2% grain noise from a pre-generated 64×64 tile (cheap, tiled) to
     hide banding.
10. **Gradient accent borders and rings** (Omarchy default 33ccff→00ff99 at
    45°, hackerman, last-horizon). **Cheap** when static: a per-pixel lerp
    on perimeter pixels only. Animated or rotating gradients are **moderate**,
    since the ring redraws every frame (damage = perimeter only, fine). Keep
    the niri-style outside ring so it never touches client pixels.
11. **Rounded corners, concentric radii.** Inner radius = outer radius minus
    padding. UI fills are **cheap** (analytic coverage only in the 4 corner
    squares). Clipping *client windows* to rounded corners is **moderate**:
    mask only the 4×r² corner pixels, keep everything else a straight
    pixman composite, and skip the mask for fullscreen and maximized
    windows.
12. **Short, consistent motion.** 100–200 ms UI, 140 ms Cursor, 180 ms
    Linear, about 300 ms Omarchy windows, ease-out-quint (.23,1,.32,1),
    niri springs. UI-element motion (ring slide, workspace pill slide,
    toast fade) is **cheap**, because damage is small. **Expensive:**
    full-window motion at 4K in software (column scroll or pop-in scale,
    since every frame is full damage and scaling needs filtering). **Cheaper:**
    - translate-only (no scale) at integer pixel positions, so it stays a
      pixman blit
    - cap at about 150 ms
    - animate the ring or indicator ahead of the content
    - fade new windows in place instead of popin-scale
    - honor a `reduce-motion` / `animations = off` look default on CPU, as
      Omarchy does
13. **Scrim dim behind modals** (Omarchy bg@0.5, Nuxt elevated/75).
    **Moderate**, once: a full-output solid OVER is about 1–2 ms at 1080p in
    pixman SIMD. It is a static frame after that, so it costs nothing per
    frame. It is fine to keep.
14. **Hero wallpaper that sources the palette** (Omarchy themes, unixporn,
    Arc gradient frame). **Free per frame** (it is the wallpaper). A
    procedural 2-stop or mesh gradient wallpaper rendered once by scootbg
    makes every look "ship" without an image licence.

---

## 7. Proposed scoot looks

All are expressed in the current look schema, plus these proposed tokens:
- `surface.0..3` (levels)
- `hairline-alpha`
- `highlight` (top-edge alpha)
- `state` (alpha ladder)
- `bar.shape` (flush | island | pill)
- `glass` (prebaked)

Fonts are restricted to free or OFL ones: Inter, Inter Display, Geist, IBM
Plex Sans and Mono, JetBrains Mono, EB Garamond, Fraunces, Lilex. Berkeley
Mono and CursorGothic are commercial, so they are excluded.

### 1. Graphite (Linear-grade neutral dark)
- **Mood:** quiet, precise, "pro tool".
- **Palette:**
  - Surfaces: wallpaper/root `#08090a`; surface.1 `#0f1011` (bar, cards);
    surface.2 `#141516` (launcher card); surface.3 `#191a1b` (hover and
    inputs).
  - Text: fg `#f7f8f8`, dim `#8a8f98`, quaternary `#62666d`.
  - Hairlines: `#ffffff14`, strong `#ffffff1f`.
  - Accent `#7170ff`, hover `#828fff`, urgent `#eb5757`, focus `#7170ff`.
  - Terminal base on `#0f1011`.
- **Type:** Inter 13px; medium 510, titles 590; tracking -0.011em; manual
  tabular digits in the bar; mono JetBrains Mono 12.
- **Radii:** 8 cards, 6 controls, 12 launcher, 4 kbd; windows 10, ring
  outside.
- **Gaps:** 10 between columns, 10 outer.
- **Bar:** flush full-width, 28px, surface.1, 1px hairline bottom.
  Workspaces are dim numbers, and the active one is fg plus a 2px accent
  underline.
- **Stunning because** nothing is decorated, yet every edge is exact: 1.5
  L* steps, 8% hairlines, a 1px top highlight (white 6%), and accent only on
  the focused ring (1.5px).
- **Perf:** all opaque fills and hairlines. Shadows only on the launcher
  (deep) and toasts (soft). Near-zero cost.

### 2. Ember Paper (Cursor warm, with a light twin)
- **Mood:** editorial, warm, cozy.
- **Palette (dark):** bg `#14120b`; surfaces `#1b1913`, `#201e18`,
  `#26241e`; fg `#edecec`; dim fg at 60% = `#9a9893`; hairline fg at 10%;
  accent `#f54e00`; urgent `#cf2d56`; success `#1f8a65`; focus `#f54e00`.
- **Palette (light twin):** bg `#f7f7f4`; surfaces `#f2f1ed`, `#ebeae5`;
  fg `#26251e`; hairline `#26251e1a`.
- **Type:** Geist or Inter 13; **EB Garamond 22 italic** for the
  bar/notification clock and the launcher's empty-state heading; mono
  JetBrains Mono.
- **Radii:** 8 / 12. **Gaps:** 12.
- **Bar:** an island floating 8px from the top, radius 10, surface.1, 10%
  hairline.
- **Stunning because** warm neutrals plus one hot orange plus a serif accent
  font look "designed", not "riced". The polarity follows the sun (scoot-look
  already has `sun`).
- **Perf:** free (flat). The serif is just another cached face.

### 3. Mint Slate (Nuxt UI)
- **Mood:** fresh, friendly, developer-docs clean.
- **Palette:**
  - Surfaces: bg slate-950 `#020618`; surface slate-900 `#0f172b`;
    elevated slate-800 `#1d293d`; accented slate-700 `#314158`.
  - Borders: slate-800 `#1d293d`.
  - Text: `#e2e8f0` (200); dim `#90a1b9` (400); highlighted `#ffffff`.
  - Accent `#00dc82` (green-400), soft fill accent at 10%, ring accent at
    25%.
  - Info `#51a2ff`, warning `#fcc800`, urgent `#ff6467`.
- **Type:** Public Sans or Inter 13 medium; JetBrains Mono for kbd and code.
- **Radii:** base 4, so 6 controls, 8 cards, 12 launcher.
- **Gaps:** 8.
- **Bar:** flush, 30px. Modules are "subtle buttons" (`accent/10` fill plus
  `accent/25` ring) on the active workspace only.
- **Stunning because** the semantic-color system gives notifications,
  battery and errors a coherent soft-tint vocabulary.
- **Perf:** free. The launcher open uses scale-in 200 ms ease-out (0.16,1,0.3,1)
  on the launcher's own surface only (small damage).

### 4. Monolith (Anysphere/Zed "one slab")
- **Mood:** brutally minimal, code-first.
- **Palette:** everything `#181818`; input `#212121`; hover `#2a282a`;
  hairlines `#292929` and `#383838`; fg `#d6d6dd`; dim `#535353` to
  `#8b8b8b`; selection `#163761`; accent `#228df2`; urgent `#f14c4c`.
- **Type:** IBM Plex Sans 12 for UI; Lilex or JetBrains Mono 12.
- **Radii:** 0 for windows, 4 for popups.
- **Gaps:** 6 (tight).
- **Bar:** flush, 24px, same color as the windows, separated only by a
  `#292929` hairline. The focused window has **no ring, only a 1px
  `#383838` border**, with the accent saved for the caret and the
  workspace dot.
- **Stunning because** of its total calm. It reads like one app spanning the
  monitor.
- **Perf:** the cheapest possible look. It should be the default for
  webtop/no-GPU sessions.

### 5. Frostline (glass, done the CPU way)
- **Mood:** airy, macOS-Tahoe-ish, luminous.
- **Palette:** hero wallpaper: a soft dusk gradient `#1e2a4a` → `#5b4a7a` →
  `#e9a6a6`.
  - Pre-blurred wallpaper under the bar and panels, tinted `#0b1020` at 45%.
  - fg `#f4f6fb`, dim `#b8c0d6`.
  - Hairlines white at 14%; **top highlight white at 22% fading to 0 at the
    corners**.
  - Accent `#8fb8ff`, urgent `#ff8a8a`.
- **Type:** Inter Display 13 (590 for titles); mono Lilex.
- **Radii:** concentric: windows 14, bar pill 18, chips inside the bar 18
  minus 4 padding = 14, launcher 20 with rows 20 minus 8 = 12.
- **Gaps:** 14; outer gap 10 = gaps_out/2 (Omarchy's rule).
- **Bar:** a floating pill, 32px, 10px from the edge.
- **Stunning because** it gives glass, specular edges and nested radii
  without blur at runtime.
- **Perf:**
  - The blur is baked once per wallpaper change by scootbg.
  - The bar samples the baked region, which is exact, since the bar only
    covers wallpaper.
  - The launcher over windows uses a one-shot frozen blur at open, or a
    scrim plus a grain tile.
  - Moderate one-time cost, zero per frame.

### 6. Matte Ink (Omarchy matte-black, sharpened)
- **Mood:** stealth, monospace hacker-chic.
- **Palette:** root `#0a0a0a`; surface `#121212`, `#1e1e1e`; hairline
  `#2a2a2a`; fg `#bebebe`; dim `#6b6b6b`; **single accent `#e68e0d` amber**;
  urgent `#d35f5f`.
- **Type:** JetBrains Mono everywhere, 11px body, 10 caption, 14 title;
  bold for the active workspace. This is Omarchy's mono grammar.
- **Radii:** 0.
- **Gaps:** 5 in / 10 out (Omarchy defaults).
- **Bar:** flush, 26px, square.
- **Ring:** 2px amber on focus, `#2a2a2a` 2px inactive. Notifications,
  launcher and lock all reuse the **same 2px amber border** (Omarchy's
  shared-border trick).
- **Stunning because** of discipline: one hue, square, mono. Pair it with a
  photographic wallpaper (black and white, high contrast).
- **Perf:** free.

### 7. Sumi (Kanagawa ink-wash, wabi-sabi)
- **Mood:** calm, organic, paper and ink.
- **Palette:** bg `#1f1f28`; darker `#17171e`; surface `#2a2a37`; fg
  `#dcd7ba` (paper); dim `#727169`; muted `#54546d`; accent `#c0a36e`
  (aged gold); secondary `#7e9cd8`; urgent `#c34043`; seal-red `#e82424` for
  the active-workspace "hanko" dot.
- **Type:** Inter 12 for UI; **Fraunces or EB Garamond 28** for a desktop
  clock and the launcher heading.
- **Radii:** 6 with a squircle-ish feel (Omarchy solitude uses
  rounding_power 3).
- **Gaps:** 12.
- **Bar:** a vertical left rail, 28px wide (niri-friendly: it leaves the
  scroll axis free).
- **Ring:** 1.5px fg `#dcd7ba` (Kanagawa uses fg as the border, not a hue).
- **Stunning because** of the paper-colored type on ink, with the
  wallpaper as a procedural sumi-e gradient plus grain baked by scootbg.
- **Perf:** free. The grain is baked into the wallpaper.

### 8. Daylight (Flexoki paper light)
- **Mood:** bright, print-like. It fills the gap: all current scoot looks
  are dark.
- **Palette:** bg `#FFFCF0`; surface `#F2F0E5`, `#E6E4D9`; hairline
  `#100F0F14`; fg `#100F0F`; dim `#6F6E69`; muted `#B7B5AC`; accent
  `#205EA6`; urgent `#D14D41`; success `#879A39`; warning `#D0A215`.
- **Type:** IBM Plex Sans 13; Plex Mono.
- **Radii:** 6 / 10.
- **Gaps:** 12.
- **Bar:** flush, 28px, `#F2F0E5`, bottom hairline.
- **Shadows:** for paper cards, Linear light `0 3px 12px #00000017` (soft)
  instead of dark-mode depth.
- **Stunning because** a well-done warm light theme is rare on tiling
  desktops. Pair it with Ember Paper or Graphite via `sun` for an automatic
  day/night swap.
- **Perf:** free. Light-mode shadows are lighter (lower alpha), which hides
  banding.

### Cross-cutting recommendations
- **Derive looks from 3 inputs** (base, accent, contrast) in OKLCH inside
  scoot-look, as Linear and Raycast do. Hand-tuned looks then override
  single tokens.
- **Adopt one state alpha ladder** in scootui (Omarchy's 0.04 / 0.08 / 0.18
  / 0.22 / 0.35 is a good default). Make focus equal hover unless a look
  overrides it.
- **Share the focused-window ring color or gradient** with the launcher,
  notification and lock borders.
- **Shell outer gap = window gaps_out / 2**, and **concentric radii**.
- **On the CPU tier, default to** no window shadows in columns, no scale
  animations, translate-only motion of 150 ms or less, and baked glass. The
  "beauty" then comes from techniques 1–7 and 14, which cost almost nothing.

## Sources
- Omarchy: https://github.com/basecamp/omarchy (themes/, default/themed/,
  default/hypr/looknfeel.lua, glass.lua, software-rendering.lua,
  shell/Commons/Style.qml, manual/43-making-your-own-theme.md);
  https://omarchy.org/themes/;
  https://github.com/omacom/omarchy-osaka-jade-theme
- Nuxt UI: https://ui.nuxt.com/docs/getting-started/theme/css-variables;
  https://ui.nuxt.com/docs/getting-started/theme/design-system;
  https://github.com/nuxt/ui (src/theme/*.ts)
- Linear: https://linear.app/now/how-we-redesigned-the-linear-ui; production
  CSS from https://linear.app (static.linear.app/web/_next/static/css/*)
- Cursor: production CSS from https://cursor.com (marketing-static chunks);
  https://cursor.com/help/customization/themes;
  https://github.com/hasokeric/cursor-anysphere-theme;
  https://forum.cursor.com/t/themes-in-new-cursor/158973
- niri: https://github.com/YaLTeR/niri/blob/main/resources/default-config.kdl
- Zed: https://github.com/zed-industries/zed (assets/themes/one/one.json,
  assets/settings/default.json)
- Raycast: https://github.com/raycast/ray-so (themes JSON);
  https://manual.raycast.com/themes
