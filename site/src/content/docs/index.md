---
title: knocks your windows sideways.
description: "A scrolling-tiling Wayland compositor that runs without a GPU."
template: splash
pagefind: false
hero:
  title: knocks your windows sideways.
  tagline: A scrolling Wayland compositor. Windows tile in sideways-scrolling columns, it runs without a GPU, and agents can drive it over IPC.
  image:
    html: '<picture class="hero-art"><source type="image/avif" srcset="./hero-cat-960.avif 960w, ./hero-cat-1440.avif 1440w" sizes="(max-width: 1280px) 100vw, 1280px" /><source type="image/webp" srcset="./hero-cat-960.webp 960w, ./hero-cat-1440.webp 1440w" sizes="(max-width: 1280px) 100vw, 1280px" /><img src="./hero-cat-960.jpg" width="960" height="640" fetchpriority="high" decoding="async" alt="scoot — a grumpy ginger cat swats terminal windows sideways off a black background, under a huge white scoot wordmark" /></picture>'
  actions:
    - text: Try it in Docker
      link: '#try-it-now'
      icon: rocket
    - text: Install
      link: start/install/
      icon: download
      variant: minimal
---

<figure class="home-tour"><video controls muted loop playsinline preload="metadata" width="1280" height="720" poster="./tour/tour-poster.webp" aria-label="A tour of the scoot desktop in the afterglow look: from a bare desktop under a low sun over rust rock, terminals open into sideways-scrolling columns running fastfetch, Helix, btop, yazi and lazygit, a notification arrives, the strip scrolls, the window switcher cycles, and the lock screen comes and goes"><source src="./tour/tour.webm" type="video/webm" /><source src="./tour/tour.mp4" type="video/mp4" /></video><figcaption>Wallpaper: <a href="https://www.eso.org/public/images/eso1629a/">ESO/M. Kornmesser</a>, <a href="https://creativecommons.org/licenses/by/4.0/">CC BY 4.0</a> (cropped, mirrored). Recorded on scoot <a href="https://github.com/scoot-sh/scoot/commit/4d47b7b855c527acb6f0f1c07fcac36c56959425"><code>4d47b7b8</code></a> with release builds.</figcaption></figure><script>{const v=document.querySelector(".home-tour video"),q=matchMedia("(prefers-reduced-motion: reduce)"),f=()=>{if(q.matches)v.pause();else v.play().catch(()=>{})};f();q.addEventListener("change",f)}</script>

## Try it now

One command. No install, no GPU.

```sh
docker run --rm -p 127.0.0.1:6080:6080 ghcr.io/scoot-sh/try-scoot
```

Open `http://127.0.0.1:6080`. Click the desktop. Press `Alt+Return` for a second terminal. No Docker? [Use Nix](./start/install.md#or-in-a-window-on-linux-nix). To keep it: [Install](./start/install.md#use-it-every-day), including [the scoot desktop](./desktop/index.md).

## Looks

Eight looks ship with the desktop. Picking one themes the compositor,
the bar and the wallpaper together (the default is afterglow):

<div class="looks">
<a href="./scoot/theming/"><img src="./looks/afterglow-480.webp" alt="The afterglow look: dark cards and a gold ring over a low sun on rust rock under a violet sky" loading="lazy" decoding="async" /><span>afterglow (default)</span></a>
<a href="./scoot/theming/"><img src="./looks/hearth-480.webp" alt="The hearth look: warm graphite, a clay ring and desert spires against a banded sun" loading="lazy" decoding="async" /><span>hearth</span></a>
<a href="./scoot/theming/"><img src="./looks/linen-480.webp" alt="The linen look: cloud-white windows and violet ink over a lilac cloudy sky" loading="lazy" decoding="async" /><span>linen</span></a>
<a href="./scoot/theming/"><img src="./looks/nocturne-480.webp" alt="The nocturne look: deep indigo and periwinkle, a lit harbor city under aurora, its landmark tower and a crescent moon in the open third" loading="lazy" decoding="async" /><span>nocturne</span></a>
<a href="./scoot/theming/"><img src="./looks/sumi-480.webp" alt="The sumi look: ink, paper and gold, a red sun and a pagoda behind the terminals, a pine in the open third" loading="lazy" decoding="async" /><span>sumi</span></a>
<a href="./scoot/theming/"><img src="./looks/frostline-480.webp" alt="The frostline look: navy and rose-peach, a snow peak and a lit cabin behind the terminals, a crescent moon in the open third" loading="lazy" decoding="async" /><span>frostline</span></a>
<a href="./scoot/theming/"><img src="./looks/graphite-480.webp" alt="The graphite look: near-black and indigo, a faint bloom over a dot grid" loading="lazy" decoding="async" /><span>graphite</span></a>
<a href="./scoot/theming/"><img src="./looks/matte-ink-480.webp" alt="The matte-ink look: black and amber, square corners, an amber halftone field" loading="lazy" decoding="async" /><span>matte-ink</span></a>
<a href="./scoot/theming/#add-on-looks"><img src="./looks/evergreen-480.webp" alt="The evergreen add-on look's chrome: a near-black bar and terminals and a pine-green ring over a flat snow-grey fill standing in for its photo" loading="lazy" decoding="async" /><span>evergreen (add-on)</span></a>
</div>

*Wallpapers: afterglow, [ESO/M. Kornmesser](https://www.eso.org/public/images/eso1629a/), [CC BY 4.0](https://creativecommons.org/licenses/by/4.0/); linen, photo by [Rodion Kutsaiev](https://unsplash.com/photos/8P-uQaTd8rw), [CC0](https://creativecommons.org/publicdomain/zero/1.0/); both cropped and mirrored. evergreen is an [add-on](./scoot/theming.md#add-on-looks) that wears "snowy pine", a photo by [Cristina Gottardi](https://unsplash.com/photos/4L-AyDJM-yM) under the [Unsplash License](https://unsplash.com/license), which is not free, so it is shown here over its fill.*

To make your own, open the [design lab](https://www.scoot.sh/lab/) in a browser: pick colors and fonts, generate a wallpaper, and export the look ([how to use it](./scoot/theming.md#make-a-look)).

The default look on a real session: the bar, two terminals and a
notification:

![The scoot desktop in the afterglow look: a translucent capsule bar, two dark terminal cards with a gold focus ring, a notification card, and a low sun over a rust-red rocky plain under a violet sky in the open third](../../assets/afterglow-desktop.webp)

*Wallpaper: [ESO/M. Kornmesser](https://www.eso.org/public/images/eso1629a/), [CC BY 4.0](https://creativecommons.org/licenses/by/4.0/) (cropped, mirrored).*

- **No GPU required.** The CPU renderer draws without a GPU, so scoot runs on a webtop container, a VM, and real hardware alike — and the same build scans out from the GPU where there is one ([picking takes one look](./start/install.md#which-build-do-i-need)).
- **Scriptable to the core.** Every action in [Keybindings](./scoot/keybindings.md) is also an IPC action an agent can send — windows, screenshots, input, the lot.

*Home-page art: the project logo (`docs/assets/logo.png`). The tour: a real scoot session recorded by `scripts/promo-shots.sh` (muted; it starts on its own unless your system asks for reduced motion). Look previews: screenshots of each shipped look on a headless scoot session. afterglow's wallpaper is ESO/M. Kornmesser's artwork under CC BY 4.0 and linen's is Rodion Kutsaiev's photo under CC0 ([NOTICE](https://github.com/scoot-sh/scoot/blob/main/NOTICE)); the others are drawn by scoot's [design lab](https://www.scoot.sh/lab/) ([source](https://github.com/scoot-sh/scoot/tree/main/lab)) and ship under its MIT license.*
