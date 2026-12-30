---
title: Wallpaper from a link
description: "Point the wallpaper at a URL: download-once caching, sha256 pins, and every failure mode."
url: /scootbg/from-url/
sidebar_label: "Wallpaper from a link"
order: 4
---

## A wallpaper from a link

Point `set` (or scoot's `[wallpaper] image`) at an `http://` or `https://`
URL and the daemon downloads it once and caches it, then shows the file
like any other image. Until the download lands — and when it fails — the
compositor's background shows and the error says why.

```sh
scootbg set https://example.com/hills.jpg
scootbg set https://example.com/hills.jpg --sha256 9f86d081884c7d659a2feaa0c55ad015a3bf4f1b2b0b822cd15d6c15b0f00a08
```

| Key | Type | Default | Meaning |
|---|---|---|---|
| `image` (a URL) | string, `http(s)://`, at most 4096 bytes | — | Downloaded once, then shown. Needs `curl` on `PATH`; `file://` and other schemes are refused (give the path itself). |
| `--sha256` / `sha256` | 64 hex digits, as `sha256sum` prints | none | Pins the download's bytes: anything else fails instead of showing. With a path, refused. Applies live: changing it re-downloads. |

**The cache** is `$XDG_CACHE_HOME/scootbg/` (`~/.cache/scootbg/` when
`XDG_CACHE_HOME` is unset, empty or relative), one file per URL. A cached
file is shown as is (re-checked against `sha256` when one is pinned).
Otherwise the daemon runs `curl --fail --location` (at most five
redirects, 32 MiB and sixty seconds), checks the pin and that the bytes
are a PNG, JPEG, GIF or WebP, and caches the file; a failure caches
nothing. A failed download is tried again on a new `set`, any
`apply-config` (scoot sends one per reload), a reconfigured output, or a
restart; nothing polls. Prefer `https`, and pin `sha256` so a changed byte
fails loudly instead of landing on screen.

To re-download a link whose image changed upstream, remove its file from
the cache directory and `set` the URL again; to drop every download,
remove the directory. `query`'s `shows` names both the cached file
(`image`) and the link (`url`).

**When the link does not show**, `scootbg set` prints the reason (and the
daemon's stderr has it once):

| Message | Fix |
| --- | --- |
| no `curl` on `PATH` | install curl (the flake's `scootbg` package carries it) |
| `curl`'s exit for a host nothing resolves or answers | check the network and the URL |
| `exited 22` | an HTTP error such as 404: fix the URL |
| the bytes "do not start as a PNG, JPEG, GIF or WebP" | the link returned a page (a login wall, say), not an image |
| past 32 MiB | link something smaller |
| a `sha256` mismatch, with both hashes | copy the actual one into the config, or drop the pin |
| the cache directory cannot be written | fix its permissions |

Offline at startup, the background shows until the next `set`,
`apply-config`, reconfigure, or restart with the network back.

## From Nix: fetch at build time

A look's `image`, and a `settings.wallpaper.image` you write, takes
`{ url, hash }` as well as a path or a URL: the profile fetches it with
`pkgs.fetchurl` at build time, and scootbg sees an ordinary file. A plain
string URL is downloaded by scootbg at runtime (above).

```nix title="home.nix"
# Fetched at build time (verified, in the store, no network at runtime):
programs.scoot.settings.wallpaper = {
  image = {
    url = "https://example.com/hills.jpg";
    hash = "sha256-AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA=";
  };
  mode = "fill";
};
```

```nix title="home.nix"
# Or fetched by scootbg at runtime (cached under ~/.cache/scootbg/):
programs.scoot.settings.wallpaper = {
  image = "https://example.com/hills.jpg";
  sha256 = "9f86d081884c7d659a2feaa0c55ad015a3bf4f1b2b0b822cd15d6c15b0f00a08";
  mode = "fill";
};
```

A set without string `url` and `hash` fails evaluation. A per-output
`output.<name>.image` takes the same `{ url, hash }` set. Runtime
downloads need `curl` on `PATH`: the flake's `scootbg` package carries
it, after your own `PATH`.
