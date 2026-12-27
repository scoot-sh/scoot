---
title: Use the binary cache
description: "Skip compiling Smithay: point Nix at the public Cachix cache and download scoot's prebuilt binaries."
---

Every merge to `main` pushes built binaries for `x86_64-linux` and
`aarch64-linux` to the public Cachix cache `scoot-sh`. Without it, Nix
compiles Smithay and scoot's crates on your machine (minutes); with it,
you download. Opt in once:

## Use it

NixOS (`configuration.nix`):

```nix title="configuration.nix"
nix.settings = {
  extra-substituters = [ "https://scoot-sh.cachix.org" ];
  extra-trusted-public-keys = [
    "scoot-sh.cachix.org-1:QMj7CMw8uqZxrvqqm6SggdxTHz6Q4prt30ydDcXJXCo="
  ];
};
```

Home Manager (your home config; it writes the same `nix.conf` for your user):

```nix title="home.nix"
nix.settings = {
  extra-substituters = [ "https://scoot-sh.cachix.org" ];
  extra-trusted-public-keys = [
    "scoot-sh.cachix.org-1:QMj7CMw8uqZxrvqqm6SggdxTHz6Q4prt30ydDcXJXCo="
  ];
};
```

Per user without the modules (`~/.config/nix/nix.conf`), the same two lines:

```ini
extra-substituters = https://scoot-sh.cachix.org
extra-trusted-public-keys = scoot-sh.cachix.org-1:QMj7CMw8uqZxrvqqm6SggdxTHz6Q4prt30ydDcXJXCo=
```

Then check it worked with `nix show-config | grep substituters`.

Non-interactive (scripts, containers): the flake itself carries these two
values as `nixConfig`, and Nix asks whether to accept them on first use.
Answer once, or pass the flag (`--accept-flake-config` skips the prompt):

```sh
nix run --accept-flake-config github:scoot-sh/scoot#scootbar -- --version
```

The flake's `nixConfig` applies only to trusted users. A per-user
`nix.conf` is **not** enough on a multi-user (daemon) install either: Nix
ignores the key from an untrusted user ("ignoring the client-specified
setting ... you are not a trusted user"). The system-level `nix.settings`
lines above are the reliable path (or add yourself to `trusted-users`).

## What you are trusting

Binaries built by CI from reviewed merges to `main`, signed by the key
above. Check that the key Cachix reports matches:

```sh
curl -s https://app.cachix.org/api/v1/cache/scoot-sh
```

Its `publicSigningKeys` must equal the key in the config above. Whoever
holds that key can make your Nix accept any binary, so trusting the cache
trusts CI's builds the way installing the flake already trusts its source.
Cachix holds the signing key; the project holds none.

## What the cache holds

What the modules install, the programs in Blood, and of the Rust ones
`scoot`, `scootbg`, `scootbar` and `scootbar-demo`, for `x86_64-linux` and
`aarch64-linux`, as of `main`. Each is at most a few MB to download. Not cached:
the minimal `cargo build --no-default-features` build, the docs site, the
dev shell and macOS builds.

One `follows` warning: the flake pins its own nixpkgs revision, and
Cachix holds binaries built from exactly that revision. With
`scoot.inputs.nixpkgs.follows = "nixpkgs"`, every store path differs,
the cache misses, and you compile locally. Leave `follows` off unless
you mean to pay that cost. (More in [the desktop
page](../desktop/index.md#set-up-the-flake).)

## If it compiles anyway

> **Symptom:** Smithay scrolls past for minutes.
> The cache only has `main`'s exact store paths, so any difference
> misses.

Check the config is active:

```sh
nix show-config | grep -E "substituters|trusted-public-keys"
```

- **Empty, or missing `scoot-sh`:** the two config lines are not
  active. Re-check which file you edited and rebuild or restart the
  shell.
- **The flake asked about `nixConfig` and you said no:** re-run with
  `--accept-flake-config`, or use the `nix.settings` lines so no
  prompt is needed.
- **`follows` is on:** turn it off or accept the compile (see above).
- **A local change, or a commit ahead of `main`:** those store paths land
  on the cache with the next merge to `main`.
- **macOS, or the docs site:** never cached.

To check whether one store path is cached without downloading it:

```sh
curl -s https://scoot-sh.cachix.org/HASH.narinfo | head -5
```

A `StorePath:` reply means cached; `404 - Not Found` means it is not.
`HASH` is the first part of `/nix/store/HASH-name`.

Packaging notes for distro builders are in [Package scoot
offline](../reference/packaging.md).
