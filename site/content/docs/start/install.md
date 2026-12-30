---
title: Install
description: "Try scoot in your browser, install it on any Linux with one command, or get the whole desktop on NixOS with a flake and home-manager."
url: /start/install/
sidebar_label: "Install"
order: 2
section_order: 1
---

Two minutes from here to a scoot window.

## Try it in your browser

You need [Docker](https://docs.docker.com/get-started/get-docker/). Nothing else is installed.

{{< steps >}}

1. Start the container.

   ```sh
   docker run --rm -p 127.0.0.1:6080:6080 ghcr.io/scoot-sh/try-scoot
   ```

2. Open `http://127.0.0.1:6080` in your browser.

3. Click the desktop. One terminal is already open.

4. Press `Alt+Return`. A second terminal opens. This route uses `Alt`
   wherever the rest of the docs say `Super`, because your browser
   keeps `Super`.

5. To stop, press `Ctrl+C` in the terminal where you started the container. `--rm` deletes the container.

{{< /steps >}}

VNC has no password here, so the port stays on loopback (`127.0.0.1`).
To reach the desktop from another machine, tunnel over SSH: [Ports and
security](https://github.com/scoot-sh/try-scoot#ports-and-security).

## Or in a window on Linux (Nix)

Already have [Nix](https://nixos.org/download/)? This runs scoot inside
your current desktop and installs nothing:

```sh
nix shell --accept-flake-config github:scoot-sh/scoot nixpkgs#foot --command scoot --nested -- foot
```

Press `Super+Return` for a second terminal; close the window to quit.
If it compiles for minutes, your Nix does not trust the scoot cache
yet: see [Use the binary cache](../binary-cache/).

## Or boot the live ISO

[scoot-iso](https://github.com/scoot-sh/scoot-iso) is a NixOS live
and installer ISO built on the scoot compositor. Boot it from USB and you are in a
full scoot session with no login prompt: a scoot look, the
bar, Firefox, and a welcome window. The live session never locks or
blanks the screen, and nvim is the default editor. It has the same
hardware support and features as the stock NixOS graphical installer.

The installer writes a flake-based system with your choice of look
(afterglow or linen, as scoot entries on its Desktop page), the
[scootgreet](../../scootgreet/screen/) login screen, and the same nvim
default. The installed system locks like a normal desktop. The installer
needs the network: connect before you start it (a cable, or Wi-Fi with
`nmtui`).

There is no downloadable ISO yet: you build it. Flash the result with
`dd` or a GUI writer and boot the stick in UEFI mode. Apple Silicon Macs
need the Asahi installer instead, not this ISO.

Build the online ISO with Nix, for your machine's arch (`x86_64-linux` or
`aarch64-linux`):

```sh
nix build github:scoot-sh/scoot-iso#iso
```

Without Nix, run the same build in Docker from a clone of scoot-iso; the
`.iso` lands in `./scoot-iso-out/`:

```sh
scripts/build-iso-docker.sh
```

Allow about 20 GB free and some 30 minutes on a warm cache. The ISO is
about 2.7 GB.

### Build the offline ISO

The offline ISO is the online one plus the store paths of one fixed
reference system, so that system installs with the network cut. Build it
from the same clone:

```sh
scripts/build-iso-docker.sh --offline
```

or `nix build github:scoot-sh/scoot-iso#iso-offline`. It is about 3.1 GB
and its file name starts `nixos-scoot-offline-`. A real install on real hardware needs the
network on either ISO, because its hardware configuration never matches
the reference system. The [scoot-iso
README](https://github.com/scoot-sh/scoot-iso#the-offline-iso) has the
details and the sizes.

## Use it every day

Pick your system. The site remembers your choice.

{{< tabs sync="distro" >}}
{{< details summary="NixOS" >}}

A flake with home-manager gets you the whole
scoot desktop from one switch: the bar, wallpaper, lock, notifications
(scootnotify), launcher (scootlaunch), clipboard history, screenshots and screen sharing, all themed
by one look, and rolled back together if you change your mind.
Fuzzel stays one line away (see [Migrating from
fuzzel](../../desktop/launcher/#migrating-from-fuzzel)); mako stays one line
away too ([one switch](../../desktop/notifications/#migrating-from-mako)).

Three files. Change `myhost` to your host name and `alice` to your user
name everywhere below.

{{< steps >}}

1. `flake.nix` adds scoot and home-manager, and loads both sides of
   scoot for your user.

   ```nix title="flake.nix"
   {
     inputs = {
       nixpkgs.url = "github:NixOS/nixpkgs/nixos-unstable";
       home-manager.url = "github:nix-community/home-manager";
       home-manager.inputs.nixpkgs.follows = "nixpkgs";
       scoot.url = "github:scoot-sh/scoot";
     };

     outputs = { nixpkgs, home-manager, scoot, ... }@inputs: {
       nixosConfigurations.myhost = nixpkgs.lib.nixosSystem {
         system = "x86_64-linux";
         specialArgs = { inherit inputs; };
         modules = [
           ./configuration.nix
           scoot.nixosModules.scoot
           home-manager.nixosModules.home-manager
           {
             home-manager.useGlobalPkgs = true;
             home-manager.useUserPackages = true;
             home-manager.extraSpecialArgs = { inherit inputs; };
             home-manager.sharedModules = [
               scoot.homeModules.scoot
               scoot.homeModules.scootbar
             ];
             home-manager.users.alice = import ./home.nix;
           }
         ];
       };
     };
   }
   ```

2. `configuration.nix` is the system side: the login-screen entry and
   the system services. Add these lines to the one you have. The cache
   lines save compiling scoot on the first rebuild.

   ```nix title="configuration.nix"
   {
     programs.scoot = {
       enable = true;
       desktop.enable = true;
       look = "afterglow";  # the login screen and system fonts follow it
     };

     nix.settings = {
       extra-substituters = [ "https://scoot-sh.cachix.org" ];
       extra-trusted-public-keys = [
         "scoot-sh.cachix.org-1:QMj7CMw8uqZxrvqqm6SggdxTHz6Q4prt30ydDcXJXCo="
       ];
     };
   }
   ```

3. `home.nix` is your side: the config file, the per-user services,
   and the same look. Create it next to `flake.nix`. Set
   `home.stateVersion` to your NixOS release (do not copy the value
   blindly: it must match your release).

   ```nix title="home.nix"
   {
     programs.scoot = {
       enable = true;
       desktop.enable = true;
       look = "afterglow";
     };

     home.stateVersion = "26.05";
   }
   ```

4. Rebuild.

   ```sh
   sudo nixos-rebuild switch --flake .#myhost
   ```

5. Log out. Pick **scoot** on your login screen.

{{< /steps >}}

Your other sessions stay. To undo, set `desktop.enable = false;` in
both files and rebuild, or boot the previous generation.

Unlocking works with no extra setup: the NixOS module names the
locker's PAM service itself.

Every snippet on this site is titled with the file it goes in. Most
desktop options are titled **configuration.nix and home.nix**: each
side does its half (the system installs the service, your user runs
it), so set them in both.

On real hardware with a GPU, the same default package scans out through
it once the OS provides the drivers
(`hardware.graphics.enable = true;` on NixOS). There is nothing to pick.
VMs and containers stay on the default.

The login screen, every piece and every option: [The scoot
desktop](../../desktop/).

{{< /details >}}
{{< details summary="Nix on another Linux" >}}

Nix on another distro gets the themed desktop from home-manager on its
own: the config, the bar, the user services and the look. Your distro
keeps the login screen.

{{< steps >}}

1. Turn on the [binary cache](../binary-cache/) first, so Nix
   downloads instead of compiling.

2. A standalone home-manager flake:

   ```nix title="flake.nix"
   {
     inputs = {
       nixpkgs.url = "github:NixOS/nixpkgs/nixos-unstable";
       home-manager.url = "github:nix-community/home-manager";
       home-manager.inputs.nixpkgs.follows = "nixpkgs";
       scoot.url = "github:scoot-sh/scoot";
     };

     outputs = { nixpkgs, home-manager, scoot, ... }@inputs: {
       homeConfigurations.alice = home-manager.lib.homeManagerConfiguration {
         pkgs = nixpkgs.legacyPackages.x86_64-linux;  # aarch64-linux on ARM
         extraSpecialArgs = { inherit inputs; };
         modules = [
           scoot.homeModules.scoot
           scoot.homeModules.scootbar
           ./home.nix
         ];
       };
     };
   }
   ```

3. The same `home.nix` as on NixOS, plus who you are:

   ```nix title="home.nix"
   {
     programs.scoot = {
       enable = true;
       desktop.enable = true;
       look = "afterglow";
     };

     home.username = "alice";
     home.homeDirectory = "/home/alice";
     home.stateVersion = "26.05";
   }
   ```

4. Apply it.

   ```sh
   nix run home-manager -- switch --flake .#alice
   ```

{{< /steps >}}

To get scoot on your login screen too, also run the [Any
Linux](#use-it-every-day) script with `--system --no-bar`: it adds the
session entry, and home-manager keeps the bar and the config. The
login entry then runs the script's scoot, not the flake's, so keep the
two on one version (the flake follows `main`; the script installs the
newest tagged release, so they can differ). Two
pieces need your distro rather than home-manager: the lock screen's
locker (the profile's Nix-built one cannot check passwords outside
NixOS; see [Home-manager on another
distro](../../desktop/idle-lock/#home-manager-on-another-distro)) and backlight access (see [home-manager setup on the desktop page](../../desktop/#home-manager)).

{{< /details >}}
{{< details summary="Any Linux" >}}

One command installs scoot, the wallpaper daemon and the bar from
GitHub, checks each binary against the release's checksums, and tells
you which system libraries are missing. Any distro with glibc 2.36 or
newer (Debian 12, Ubuntu 24.04, current Fedora, Arch, openSUSE),
on any x86_64 or aarch64 processor. Musl-based distributions (Alpine, including the
default linuxserver webtop tag) are not supported: build from source
instead. It never replaces a scoot that a distro package
installed.

Two installs. `--system` is for all users and adds **scoot** to the
login screen. A plain run is for you only and adds no login-screen
entry.

```sh
curl -fsSL https://www.scoot.sh/install.sh | sh -s -- --system --look afterglow
```

```sh
curl -fsSL https://www.scoot.sh/install.sh | sh -s -- --look afterglow
```

You need `curl` (or `wget`) and `sh`: `sudo apt install curl` on
Debian and Ubuntu. Silence with a zero exit means the download failed and
the script never ran; check the network and run it again. When it fails,
read the `scoot-install: error:` line; a `curl: (23)` line above it is
only a side effect.

Minimal Fedora and Arch images ship no usable font, and the bar refuses
to start without one (`no font: none of the usual font files is usable`).
The script names the package for your distro (`fonts-dejavu-core` on
Debian and Ubuntu, `dejavu-sans-fonts` on Fedora, `dejavu-fonts` on
openSUSE, `ttf-dejavu` on Arch). Or point the bar at any font file with
`--font PATH`.

The command it prints waits for confirmation; for a non-interactive run,
add `-y` (`apt`, `dnf`) or `--noconfirm` (`pacman`). `--dry-run` lists
the missing libraries and fonts without changing anything.

If you used `--system`, log out and pick **scoot** on your login screen.

- `--system` installs under `/usr/local` (needs root) and writes
  `/usr/share/wayland-sessions/scoot.desktop` for the login-screen
  entry. Your greeter and its config are untouched.
- Without `--system` the script installs into `~/.local` with no root
  and no login-screen entry. Start a session from a text console with
  `scoot-session`. To get the login-screen entry later, run the
  `--system` command the script prints at the end (it carries your
  `--look`, `--no-bar`, `--launch` and `--notify` flags).
- The two installs coexist, but the per-user copy may shadow the system
  one for you (`~/.local/bin` is often first on `PATH`), so a login-screen
  session can mix old and new. The script warns when both exist. To remove
  the per-user copy: `install.sh --uninstall`.
- `--look` installs the shipped [looks](../../scoot/theming/) under
  `<prefix>/share/scoot/looks` and applies one with `scoot look apply`:
  the looks the release you install ships (v0.8.0 and v0.8.1 ship eight,
  later releases afterglow and linen). A retired name installs the look
  that replaced it (see
  [Theming](../../scoot/theming/#retired-looks)). Your own
  `config.toml` and `bar.toml` are left alone; `apply` names any keys in
  them that hide the look. Under `sudo` the apply runs as the invoking
  user. A re-run that is already up to date still applies a `--look` you
  name.
- Re-running the script updates to the newest tagged release, or says
  `already up to date (<version>)` (`--force` reinstalls anyway; a
  different `--prefix` is a separate install). `--check` only compares
  the installed version with the newest tag, or with the `--version` you
  name: exit 0 if current, 10 if an update exists. To run `main` instead
  of a tagged release, use the Nix flake above.
- `--uninstall` (with `--system` if you used it) removes exactly what
  the script installed. Your config stays.
- `--launch` also installs `scootlaunch`, the keyboard-first
  [launcher](../../scootlaunch/) (the default menu behind `Super+d`
  on Nix setups; the binary for hand-written ones, bound in [Build
  your desktop](../compose/#any-other-linux-the-parts)).
  The script's missing-library report names what it needs.
- `--notify` also installs `scootnotify`, the notification
  [daemon](../../scootnotify/) (the default daemon on Nix setups, the
  binary for hand-written ones, bound in [Build
  your desktop](../compose/#any-other-linux-the-parts)).
  Only one daemon can own notifications: the script refuses while
  another one (mako, dunst) runs, and names it; stop or disable it
  first.

Read the script before you run it:
[install.sh](https://www.scoot.sh/install.sh). Every option:
`sh install.sh --help`.

The lock,
notifications, launcher and screenshots come from your distro: [Build
your desktop](../compose/#any-other-linux-the-parts) has the one
command per distro.

{{< /details >}}
{{< details summary="From source" >}}

Building takes [Nix](https://nixos.org/download/), which brings the compiler
and every library. One command makes the packages for your distribution, one
the programs for a system with Nix:

```sh
git clone https://github.com/scoot-sh/scoot
cd scoot
nix build .#legacyPackages.x86_64-linux.scoot-blood-distro.amd64   # .deb, .rpm and Arch
nix build .#scoot-blood-all                                         # result/bin
```

On an ARM machine write `aarch64-linux` and `arm64`. The packages are in
`result/`; what they depend on is in
[Package scoot](../../reference/packaging/).

{{< /details >}}
{{< /tabs >}}
## The launcher and notifications

Both Nix setups above run [scootlaunch](../../scootlaunch/) and
[scootnotify](../../scootnotify/) out of the box. `Super+d` lists apps,
`Ctrl+Alt+Space` lists PATH executables, and `notify-send hello` draws a
card in the look. Their settings are `programs.scootlaunch.settings` and
`programs.scootnotify.settings`. To go back to fuzzel or mako, see
[Migrating from fuzzel](../../desktop/launcher/#migrating-from-fuzzel) and
[Migrating from mako](../../desktop/notifications/#migrating-from-mako).

## Check that it works

{{< steps >}}

1. Show the version. You do not need a running session for this.

   ```sh
   scoot --version
   ```

2. Start scoot in a window.

   ```sh
   scoot --nested -- foot
   ```

3. In the terminal inside scoot, ask scoot for its windows.

   ```sh
   scoot msg windows
   ```

   The output is JSON with one entry: the terminal you typed in.

4. Find the line that names the renderer. scoot prints it in the terminal where you did step 2.

   ```text
   renderer chosen requested=auto source=default tier=cpu reason=nested-unmeasured driver="-" gl_renderer="-"
   ```

   `tier=` is the renderer that draws. `reason=` says why.

{{< /steps >}}

If all four work, you are done.

## Which build do I need?

One build is enough for everyone: `scoot`. Its `auto` renderer uses the
GPU on real hardware and the CPU everywhere else, and X11 support is built
in. Every build and renderer rule is in [Builds and
renderers](../../reference/builds/); the binary cache is in [Use the binary
cache](../binary-cache/).

| You want to… | Get this |
|---|---|
| Run scoot on your machine | `scoot` (the `auto` default covers CPU and GPU) |
| Try without installing anything | Boot the [live ISO](#or-boot-the-live-iso) (`x86_64-linux` or `aarch64-linux`) |

## Where next

- **[First run](../first-session/)**: learn three keys today, then go full-screen.
- **[Build your desktop](../compose/)**: the lock, notifications, launcher and login screen.
- **[Keybindings](../../scoot/keybindings/)**: every key, and how to change it.
