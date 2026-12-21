# Hermetic checks for the scoot NixOS/home-manager modules, wired into
# `nix flake check` as `checks.<system>.scoot-modules`. No home-manager or
# NixOS installation needed: each module is evaluated standalone with stub
# options standing in for what those module systems provide
# (`xdg.configFile`/`home.packages` on the HM side,
# `environment.systemPackages`/`services.displayManager.*` on the NixOS
# side), and the rendered files are validated with python's tomllib.
#
# What this pins, per edge case:
# - empty settings render a valid minimal file (parses to `{}` -- the
#   compositor runs it as pure defaults, proven live, not just here);
# - `[binds]` keys needing TOML quoting round-trip byte-equal through
#   nix -> TOML -> python (then live through the real loader on Linux);
# - `enable = false` manages no files and installs nothing;
# - the session script is written beside the config: a relocated
#   `configFile` carries its script with it (nothing left at the
#   default path), the default keeps `scoot/session.sh`;
# - the session entry is additive (default session untouched) and carries
#   the `providedSessions` nixpkgs requires of every session package;
#   with no command it runs the `scoot-session` launcher (the session
#   wiring: user-manager import, `scoot-session.target` reaching
#   `graphical-session.target` past the display import, the
#   activation environment, teardown), whose user units
#   (`scoot.service` with `PartOf` the session target and an
#   `ExecStart` naming the package's binary, `scoot-session.target`
#   `BindsTo` the graphical target it pulls in only once the display
#   is imported, plus `scoot-shutdown.target` conflicting all three
#   session targets away) are installed beside the entry and absent
#   with it off;
# - `session.command` renders verbatim into `Exec=` (launcher default,
#   `-- COMMAND` append, wrapper-script path, quoting
#   with spaces/quotes/pipes intact), stays inert with the entry off,
#   and refuses empty/blank and package-less combinations at eval;
# - the greeter (Linux only: it imports nixpkgs' own regreet module):
#   `greeter.enable` turns on `services.displayManager.regreet`, forces
#   the session entry (and its units) on beside it, confines cage to one
#   output (`-m last`, which a user's own `cageArgs` overrides), ends the
#   greeter's processes with its session (`KillUserProcesses` scoped to
#   the greeter user through `KillOnlyUsers`, which a user's own
#   `KillUserProcesses` overrides and a user's own `KillOnlyUsers`
#   replaces outright), ties the settings' identity into logind's unit
#   (so a switch reloads, never restarts, the running logind), leaves
#   the backdrop alone by default and renders a set one as ReGreet's
#   `background.path`; off changes nothing (no logind change either);
#   cage execs ReGreet through the launcher (`softwareRendering`
#   "auto"/"on"; "off" and a user's own greetd command leave it out),
#   and the launcher sets `GDK_DISABLE=gl,vulkan` only with no render
#   node (or "on"), never over a set value (run against fake trees);
#   GDM/SDDM, an explicitly
#   disabled session entry, a missing `enable`, and a Stylix-owned
#   backdrop are each refused at eval, naming the conflict;
# - the two settings failure modes behave as documented (see below);
# - scootbg for `[wallpaper]` (ticket 10): the NixOS
#   `wallpaper.enable` follows `enable` and installs `wallpaper.package`,
#   off installs nothing, with no package it defaults off and only an
#   explicit `true` fails loudly at eval; the
#   home-manager side installs it whenever `settings.wallpaper` exists and
#   renders `command` as its store path (a user's own `command` wins); a
#   `{ url, hash }` image is fetched once at build time and renders as the
#   fetched file's store path (a set without both fails loudly), over a
#   `file://` fixture so the check needs no network;
#   a macOS home-manager config with a `[wallpaper]` table evaluates, with
#   no scootbg; and the overlay provides `pkgs.scootbg` (Linux only) and
#   is what the pure modules default to.
# - scootbar (https://linear.app/yackey-labs/issue/YAC-1022): the
#   overlay provides `pkgs.scootbar` on Linux, the flake's own build, and
#   no `scootbar-demo`; on Darwin neither the overlay nor `packages` has
#   one; its Cargo features reach the build through `.override`; the
#   demo is a separate derivation running the bare bar; and no input of
#   `scootbar` names a font (its built closure is checked by
#   .github/workflows/nix-build.yml).
# - scootlaunch (`https://linear.app/yackey-labs/issue/YAC-992`): the overlay
#   provides `pkgs.scootlaunch` on Linux, the flake's own build; on
#   Darwin neither the overlay nor `packages` has one; its Cargo
#   features reach the build through `.override` the same way; the
#   module renders only the user's `settings` (no look layer); and the
#   profile runs it by default (`desktop.launcher.daemon =
#   "scootlaunch"`) behind the launcher and every menu with no
#   color flags (`daemon = "fuzzel"` stays one line away).
# - scootlock as the locker (`desktop.idle.lock.daemon = "scootlock"`,
#   the default since swaylock-effects became the escape hatch): the
#   profile with nothing set runs it from the lock event and
#   before-sleep alike; the overlay and the flake wrappers make the
#   flake's own build the locker's package on both sides (and without
#   either, the lock refuses loudly naming the fix); `daemon =
#   "swaylock-effects"` keeps the swaylock config, package and script
#   it had as the default; no swaylock config with scootlock; the
#   NixOS side declares both the `scootlock` and `swaylock` PAM
#   services whenever scoot is on, and the home side warns through
#   `osConfig` when the chosen locker's is missing;
#   swaylock `lock.settings` beside it warn; and the locker script,
#   run for real against a stand-in, returns 0 quickly and quietly on
#   scootlock's `--ready-fd` line (never waiting for the unlock, never
#   polling `scoot msg locked`), passes scootlock's exits 1, 3 and 4
#   through, and exits 1 at its 5 s bound.
# - scootnotify (`https://linear.app/yackey-labs/issue/YAC-1034`): the overlay
#   provides `pkgs.scootnotify` on Linux, the flake's own build; on
#   Darwin neither the overlay nor `packages` has one; the module
#   renders only the user's `settings` (no look layer) and runs the
#   daemon as a `Type=dbus` user unit that reloads (never restarts) on
#   a config change, with `RestartPreventExitStatus=3` and the D-Bus
#   activation file; and the profile runs it by default
#   (`desktop.notifications.daemon = "scootnotify"`) behind the slot on
#   both sides (like the launcher's
#   lesson: every consumer default follows the toggle), moves the
#   three binds and the bar's on-click onto `scootnotify msg`, drops
#   mako and the feed script, keeps `daemon = "mako"` one line away,
#   and warns on a mako-shaped
#   `notifications.settings`.
# - the GlobalShortcuts portal backend (`programs.scoot-globalshortcuts-portal`,
#   checked in nix/scoot-globalshortcuts-portal-tests.nix): the overlay
#   provides `pkgs.scoot-globalshortcuts-portal` on Linux, the flake's
#   own build; on Darwin neither the overlay nor `packages` has one.
# - Stylix as a source of a look (`programs.scoot.stylix`, on by
#   default): with Stylix present and a render binary on hand the catalog
#   gains a synthesized look named `stylix` (the sixteen base16 slots,
#   the sans/mono faces, the four sizes, popups/terminal opacity, the
#   cursor name/size, the image plus mode, serialized through
#   `scoot-look import-base16`) and the declared default becomes
#   `stylix` at `mkDefault` (1000), above the profile's `mkOverride`
#   1200 and below the user. No settings carry Stylix: `settings` stays
#   the user's alone, and either switch off (`stylix.enable`,
#   `programs.scoot.stylix.enable`) is as if Stylix were absent. With
#   no `cursor`/`image` those halves stay out of the synthesis (a
#   `wallpaper.enable = false` leaves the image out while the rest
#   stays Stylix's, so a user `color` stands alone); `extends`
#   (default `afterglow` with the profile, else null) fills what
#   the palette does not set. The `stylix` look's compositor ring and
#   background equal today's leaves (`base0D`/`base03`/`base00`) and
#   its bar tokens equal today's six; the cursor package is never
#   installed (Stylix's own cursor target owns that); Stylix beside
#   the profile evaluates with no priority clash, on the
#   home-manager side and on the NixOS side (whose declared default
#   is `stylix` too, with the login screen following it, and whose
#   system catalog installs without the profile as well); an explicit
#   `look` wins over the synthesized default on both sides; a
#   non-grammar companion name (non-Latin, over-long, punctuated) is
#   left out with a warning naming the value instead of failing the
#   build (the faces fall back, the cursor half stays out); a literal
#   `stylix` in `looks` with synthesis off refuses loudly instead of
#   vanishing; and the module evaluates with
#   no Stylix option defined at all (every pre-existing evaluation
#   below does exactly that).
# - the desktop profile (`programs.scoot.desktop`, child
#   `desktop-profile`): `enable` turns on the session entry and its units
#   plus the wallpaper default on the NixOS side (staying additive: no
#   default session) and the portal config on the home-manager side, and
#   through `programs.scootbar` (when imported -- never required) the bar
#   with its unit; `look` (one name from `looks`, afterglow with the
#   profile alone) installs the catalog beside the configs (sources and
#   build-time renders), writes the declared default, and runs
#   `scoot look sync` after the links and dconf land — the compositor
#   and bar configs carry no look values themselves (a value the user
#   sets still renders there); every shipped look with an in-repo
#   wallpaper (afterglow and linen) installs its image through the
#   look; the `[xwayland]`
#   knob defaults on; the
#   idle policy (`desktop-idle-lock` child) runs with the profile -- dim
#   2 min to 10%, lock at 4, screens off at 5, lock-before-sleep, audio
#   hold -- each timeout overridable and each of the three switches
#   individually disable-able, the locker themed by the look unless
#   `theme.targets.lock.enable` opts out; an empty or quote-carrying
#   `lock.command`, and an out-of-range `dimLevel` while the dim step is
#   on, each fail eval; the shared keymap (`desktop-keys` child) runs
#   with the profile -- the twelve hardware and lock binds, each a
#   `mkDefault` a user `[binds]` entry wins over and each removable
#   through `binds.<name>.enable`, the eleven slot-gated binds only
#   while their slot is on, the volume, brightness and mic-mute binds
#   through the audio slot's scripts while that slot is on;
#   the notification daemon (`desktop-notifications` child) runs with
#   the profile -- scootnotify owning `org.freedesktop.Notifications`
#   through `programs.scootnotify` (a `Type=dbus` user unit,
#   activatable, reloaded never restarted on a config change, with the
#   daemon's own DND-and-unread push into the bar's `push` module
#   instead of the mako feed script: `daemon = "mako"` keeps the mako
#   unit, its overlay-layer config and the feed); a null package, and
#   a `features` list without `push` beside the feed, each fail eval;
#   the clipboard slot (`desktop-clipboard` child) runs with the
#   profile -- a lean cliphist watched by `wl-paste` (one watcher per
#   selection, into one history), `wl-copy`/`wl-paste` on PATH, the
#   history picker on the keymap's `Super+v` (cliphist through
#   the launcher's dmenu menu, themed by the look unless
#   `theme.targets.clipboard.enable` opts out) and the history wiped
#   on the idle policy's lock lines; a null tool, a zero `maxItems`
#   and a non-absolute or shell-special `dbPath` each fail eval;
#   the launcher (`desktop-launcher` child) runs with the profile --
#   the daemon behind `launcher.daemon` (`scootlaunch` by default,
#   `fuzzel` one line away) on the keymap's `Super+d` (drun: XDG apps)
#   and `Ctrl+Alt+Space` (run: PATH executables over scootlaunch's own
#   panel) through
#   one wrapper script, on the `overlay` layer (above fullscreen) with
#   exclusive keyboard, themed by the look unless
#   `theme.targets.launcher.enable` opts out, holding nothing when
#   closed; the same derivation sits behind the
#   launcher and every menu (no color flags: the look arrives through
#   the layer); a null package and an unknown `daemon` each fail eval;
#   the capture stack (`desktop-capture` child) runs with the
#   profile -- the portal backends (`xdg-desktop-portal-wlr` 0.8.4
#   or later for ScreenCast/Screenshot, `-gtk` for the rest, the
#   `scoot` backend selection on both the system and the per-user
#   config), PipeWire running for the cast, `grim` 1.5.0 or later
#   plus `slurp` for the keymap's three screenshot binds (`Print`
#   every output to file, `Shift+Print` a region to file,
#   `Ctrl+Print` a region to the clipboard), and the output chooser
#   xdpw asks before each cast (a dmenu list through the launcher's
#   menu by default, click-to-pick through slurp or no picker on a fixed
#   output, themed by the look unless
#   `theme.targets.capture.enable` opts out); a null tool, a
#   too-old backend or grim, a negative frame cap and an empty
#   fixed output each fail eval;
#   the night light (`desktop-nightlight` child) runs with the
#   profile -- wlsunset on the manual schedule (day 6500, the look's
#   own night warmth, 07:00/19:00 over 15 min, no location or network
#   needed) as a user unit, gammastep for location-based
#   sunrise/sunset, themed by the look unless
#   `theme.targets.nightlight.enable` opts out; a null tool, a
#   temperature outside 1000..10000, a night bluer than the day, a
#   sunrise/sunset outside 24-hour `HH:MM`, a transition outside
#   0..7200, a multiplier outside 0.1..10, a coordinate outside its
#   degrees, one coordinate without the other, and gammastep with no
#   location each fail eval;
#   the privilege prompt and the keyring (`desktop-auth-secrets`
#   child) run with the profile -- the polkit agent spawned in-scope
#   by the session leader (polkit-gnome by default,
#   lxqt-policykit-agent and hyprpolkitagent selectable through
#   `daemon`, each rendering its own entry command; a user unit could
#   never register, proven live), the polkit authority running
#   beside it, and gnome-keyring D-Bus activated (no unit:
#   `--components=secrets` on the first call) with `secret-tool`
#   on PATH; the greetd PAM pair (an `auth` rule caching the login
#   password beside the `login` substack, a `session` rule with
#   `auto_start`, each ten past it -- checked against nixpkgs' own
#   modules in a real NixOS evaluation, which also proves the
#   `login` service keeps no keyring rule and no pair lands without
#   greetd); a null tool and an unknown daemon each fail eval;
#   the power policy (`desktop-power` child) is opt-in (never with
#   the profile): PPD as the system service plus the keymap's
#   `Super+p` switch (power-saver, balanced, performance, through
#   `scoot-power-profile` or `powerprofilesctl`, with opt-in
#   auto-switch on AC transitions), the lid and power-key actions on
#   the canonical logind path (docked locks, never suspends;
#   logout never kills user processes), low-battery suspend through
#   UPower (Suspend at 2%, not the HybridSleep default that fails
#   without persistent swap), and the desk-aware charge-limit service
#   (80% default, full-once, trip; inert without the sysfs node); a
#   null daemon, a cap outside 1..100, a blank battery name and a
#   low-battery percent above UPower's critical each fail eval;
#   the audio slot (`desktop-audio-osd` child) runs with the
#   profile -- PipeWire with WirePlumber running for the keymap's
#   volume binds, the volume, brightness and mic-mute binds routed
#   through scripts that also poke the OSD (wob on the `overlay`
#   layer, above fullscreen, themed by the look unless
#   `theme.targets.osd.enable` opts out), and a sink helper
#   (`list`, `set`, `cycle`) the Bluetooth picker calls; a null OSD
#   or dump tool, a negative hide timeout and an unknown `daemon`
#   each fail eval;
#   the terminal, the file manager, the pickers and the automounter
#   (`desktop-apps` child) run with the profile -- foot installed
#   (keeping the compositor's built-in `Super+Return` bind true) with
#   `TERMINAL` set beside it, the WiFi picker (`Super+w`,
#   `scoot-network-pick` through `nmcli`: saved connections first,
#   then the cached scan, the psk from the keyring's `scoot-wifi`
#   entries) and the Bluetooth picker (`Super+b`,
#   `scoot-bluetooth-pick` through `bluetoothctl`: paired devices,
#   power, an audio-sink row through the audio slot's helper) through
#   the launcher's dmenu contract and themed by the look unless
#   `theme.targets.network/bluetooth.enable` opts out, `xdg-open`
#   answering directories through the file manager while it is on
#   (pcmanfm, explicitly optional -- off with the profile -- with
#   `xdg-open` failing loud without it) and `xdg.userDirs` keeping
#   Downloads, Pictures and the rest present, and trayless `udiskie`
#   (`-a -n -T`) automounting over the udisks2 daemon with
#   `udiskie-umount` for safe removal; each null tool and an empty
#   directory entry each fail eval; neither picker touches its
#   service (no NetworkManager takeover, no Bluetooth hardware
#   switch -- pinned off);
#   the theme child runs with the profile --
#   the theme files on disk (both `Mocu` and `Mocu-Black` carry every
#   canonical and legacy cursor name, each file loading through
#   libXcursor), GTK settings, the qt6ct config plus
#   `QT_QPA_PLATFORMTHEME`, the fontconfig default (UI face for
#   sans-serif, terminal face for monospace), and the look's own app
#   files from the flake (foot, starship, Helix config beside its
#   theme, btop config beside its theme where the example ships them --
#   `afterglow` ships no shell, editor or monitor files, so those
#   targets are inert for it); the compositor cursor keys and the
#   dark-mode signal left this module for `scoot look sync` (the theme
#   target still installs the cursor package and names it for GTK/X11);
#   each per-target opt-out drops just its piece, an upstream
#   home-manager module owning the same path wins, and each null
#   tool fails eval; the greeter wears the look too (backdrop
#   pairing, dark setting, the look's CSS and font); the
#   login screen follows `greeter.look` (null follows `look`, an
#   explicit null themes nothing, an unknown name fails eval), a custom
#   look themes from its manifest with the CSS walking the `extends`
#   chain, and a live swap never reaches it (pinned by equality, file
#   for file, with the session-default evaluation);
#   no daemon runs for any of it (files, packages and session
#   variables only);
#   every profile unit (the idle pair, the notification daemon, both
#   clipboard watchers, the night light, the OSD, the automounter,
#   the input-method engine, and the profile-managed bar -- never the
#   standalone bar) starts in
#   `scoot-session.target`, never the shared
#   `graphical-session.target`, so no other desktop starts them; the
#   home-manager side installs that target itself (present exactly
#   while a unit can want it), which is what carries a launcher-less
#   setup too;
#   the input method (`desktop-input-method` child) is opt-in (never
#   with the profile): fcitx5 as the user unit above, the toolkit
#   variables only where a toolkit still needs them (XMODIFIERS and
#   the Qt pair set, GTK_IM_MODULE unset), the candidate window
#   themed by the look unless `theme.targets.inputMethod.enable`
#   opts out, CJK engines beside the core through `addons`;
#   every remaining future slot
#   defaults off and inert; `enable` without scoot, a look without the
#   profile, and an unknown look each fail eval;
#   `desktop.greeter` is the greeter (the session entry forced on beside
#   it); and `bar.enable = false` leaves the bar entirely alone. The
#   profile and the policy are Linux-only: off Linux each tool defaults
#   to null, `lock.command` to its bare form, and the policy's own
#   assertions refuse loudly -- pinned, not skipped.
# - TTY autologin without lingering (gh-462): `desktop.enable` beside
#   `services.getty.autologinUser` warns exactly once, naming the
#   autologin user and the one-line `users.users.<name>.linger = true`
#   fix (a `user-light` login never starts `user@UID.service`, so the
#   launcher would fall back to a bare `scoot --tty`); an autologin
#   user the config never declares warns too, while lingering, no
#   autologin, and a display-manager autologin (class `user`, whose
#   manager starts) stay quiet -- the warning itself also pinned
#   against a real NixOS evaluation.
# - the documented install configs (site/src/content/docs/start/install.mdx,
#   the NixOS and "Other Linux with Nix" tabs, and the top of
#   desktop/index.md): the minimal NixOS desktop,
#   the GPU-package plus opt-in-greeter variant, and standalone
#   home-manager evaluate through the flake wrappers with the profile on
#   and the linen look rendered into the config file -- so the page's
#   snippets cannot rot (nix flake check runs this; keep the page in step).
{
  lib,
  pkgs,
  runCommand,
  python3,
  # The flake's own outputs (`overlays`, `packages`, `homeModule`,
  # `nixosModule`) and aarch64-darwin's package set, from `flake.nix`'s
  # `checks`. Null when this file is evaluated on its own: the checks that
  # need them are then skipped.
  flake ? null,
  darwinPkgs ? null,
}:

let
  tomlFormat = pkgs.formats.toml { };

  # `lib.evalModules` enforces `config.assertions` itself, but the
  # option declaration lives in the NixOS/home-manager cores, so a
  # standalone evaluation must declare it (same shape as
  # `nixos/modules/misc/assertions.nix`).
  baseStubs = {
    options.assertions = lib.mkOption {
      type = lib.types.listOf (
        lib.types.submodule {
          options = {
            assertion = lib.mkOption { type = lib.types.bool; };
            message = lib.mkOption { type = lib.types.str; };
          };
        }
      );
      default = [ ];
    };
    options.warnings = lib.mkOption {
      type = lib.types.listOf lib.types.str;
      default = [ ];
    };
    # `config.lib` is an option in both real module systems. Declared so
    # the Stylix detection (`config.lib ? stylix`, as in
    # `nix/lib/scootbar-stylix-layer.nix`) has something to ask: without Stylix
    # it is empty and the synthesis stays off. It also carries
    # home-manager's out-of-store symlink helper, as `modules/files.nix`
    # defines it (a derivation symlinking out of the store): the leaf
    # modules link the live look fragments this way, and the stub
    # provides the same mechanism so those evaluations mean it.
    options.lib = lib.mkOption {
      type = lib.types.attrsOf lib.types.raw;
      default = {
        file.mkOutOfStoreSymlink =
          path:
          let
            pathStr = toString path;
          in
          pkgs.runCommandLocal "out-of-store-${baseNameOf pathStr}" { }
            "ln -s ${lib.escapeShellArg pathStr} $out";
      };
    };
  };

  # Stand-ins for the options the real module systems own. Kept minimal
  # on purpose: they assert OUR modules' wiring, not home-manager's or
  # NixOS's (whose real definitions must agree -- if they ever reject
  # what we set, that surfaces the moment a user evaluates for real).
  homeStubs = {
    options.home.packages = lib.mkOption {
      type = lib.types.listOf lib.types.package;
      default = [ ];
    };
    # What home-manager's own fontconfig module declares (which the
    # theme's `fonts.fontconfig.enable` default sets): the pure-module
    # evaluations below do not import home-manager, so the leaf is
    # stubbed here the way the other home-manager-owned options are.
    options.fonts.fontconfig.enable = lib.mkOption {
      type = lib.types.bool;
      default = false;
    };
    # The user's home, as home-manager computes it from the username:
    # the leaf modules link the live look fragments at absolute paths
    # under it. A stable fake, so link-target pins read clean.
    options.home.homeDirectory = lib.mkOption {
      type = lib.types.str;
      default = "/home/testuser";
    };
    # Activation scripts, as home-manager orders them: plain data the
    # pins read for presence. Activation itself never runs in an eval.
    options.xdg.configFile = lib.mkOption {
      type = lib.types.attrsOf (
        lib.types.submodule {
          options = {
            source = lib.mkOption {
              type = lib.types.nullOr lib.types.path;
              default = null;
            };
            text = lib.mkOption {
              type = lib.types.nullOr lib.types.lines;
              default = null;
            };
            executable = lib.mkOption {
              type = lib.types.nullOr lib.types.bool;
              default = null;
            };
          };
        }
      );
      default = { };
    };
    # The input-method slot's look theme (`fcitx5/themes/...` under
    # XDG_DATA_HOME): the same shape as `configFile` (home-manager's
    # real `xdg.dataFile` carries `source`/`text` the same way).
    options.xdg.dataFile = lib.mkOption {
      type = lib.types.attrsOf (
        lib.types.submodule {
          options = {
            source = lib.mkOption {
              type = lib.types.nullOr lib.types.path;
              default = null;
            };
            text = lib.mkOption {
              type = lib.types.nullOr lib.types.lines;
              default = null;
            };
          };
        }
      );
      default = { };
    };
    # The desktop profile's bar half (`programs.scootbar` from
    # `nix/modules/scootbar-home.nix`) runs as a user service: only the
    # combined desktop evaluations below import that module, and this is
    # what its unit is pinned against. The profile's own session scope
    # (`scoot-session.target`, which the home-manager side installs
    # itself) rides alongside: this is what the target's presence and
    # every unit's binding are pinned against.
    options.systemd.user.services = lib.mkOption {
      type = lib.types.attrsOf lib.types.raw;
      default = { };
    };
    options.systemd.user.targets = lib.mkOption {
      type = lib.types.attrsOf lib.types.raw;
      default = { };
    };
    # The theme's session variables (`systemd.user.sessionVariables`
    # from `nix/modules/theme-home.nix`): plain values the pins read,
    # like the units above. The real home-manager option merges
    # repeated keys the same way.
    options.systemd.user.sessionVariables = lib.mkOption {
      type = lib.types.attrsOf lib.types.str;
      default = { };
    };
    # The theme's dark-mode signal (`dconf.settings`, same module): the
    # color-scheme libadwaita follows. Plain data the pins read; the
    # real home-manager option writes the database at activation. Two
    # levels like the real option (`attrsOf (attrsOf gvariant)`), so
    # disjoint leaves from two modules merge and only the same leaf
    # twice collides -- the shape the upstream-ownership pins prove.
    options.dconf.settings = lib.mkOption {
      type = lib.types.attrsOf (lib.types.attrsOf lib.types.raw);
      default = { };
    };
    # The user's own shell-level variables plus the path-like search
    # lists home-manager prepends at login (`home.sessionSearchVariables`
    # in `modules/home-environment.nix`, via `prependToVar` in
    # `modules/lib/shell.nix`). Plain data the QT_PLUGIN_PATH pins read.
    options.home.sessionVariables = lib.mkOption {
      type = lib.types.attrsOf lib.types.str;
      default = { };
    };
    options.home.sessionSearchVariables = lib.mkOption {
      type = lib.types.attrsOf (lib.types.listOf lib.types.str);
      default = { };
    };
    # The activation scripts (`home.activation` in
    # `modules/home-environment.nix`): one `{ data, before, after }`
    # entry per script, the shape `lib.hm.dag.entryAfter` builds (seen
    # at nix-community/home-manager efa3ccb4, the rev
    # `scripts/scootbar-stylix-test.sh` pins). Plain data the sync-step
    # pins read; the real home-manager orders and runs them.
    options.home.activation = lib.mkOption {
      type = lib.types.attrsOf (
        lib.types.submodule {
          options = {
            data = lib.mkOption {
              type = lib.types.lines;
              default = "";
            };
            before = lib.mkOption {
              type = lib.types.listOf lib.types.str;
              default = [ ];
            };
            after = lib.mkOption {
              type = lib.types.listOf lib.types.str;
              default = [ ];
            };
          };
        }
      );
      default = { };
    };
    # The apps slot's user dirs and file associations
    # (`xdg.userDirs`/`xdg.mimeApps` from `nix/modules/apps-home.nix`):
    # plain data the pins read; the real home-manager options create
    # the directories and write `mimeapps.list` at activation.
    options.xdg.userDirs = lib.mkOption {
      type = lib.types.submodule {
        options = {
          enable = lib.mkOption {
            type = lib.types.bool;
            default = false;
          };
          createDirectories = lib.mkOption {
            type = lib.types.bool;
            default = false;
          };
        };
      };
      default = { };
    };
    options.xdg.mimeApps = lib.mkOption {
      type = lib.types.submodule {
        options = {
          enable = lib.mkOption {
            type = lib.types.bool;
            default = false;
          };
          # home-manager's own type (`strListOrSingleton` in
          # `modules/misc/xdg/mime-apps.nix`, checked at
          # nix-community/home-manager fae6e9e): a string coerces to a
          # one-entry list, and two definitions at one priority
          # concatenate -- so a profile value left at plain priority
          # would sit beside a user's, not under it.
          defaultApplications = lib.mkOption {
            type = lib.types.attrsOf (
              lib.types.coercedTo (lib.types.either (lib.types.listOf lib.types.str) lib.types.str) lib.toList (
                lib.types.listOf lib.types.str
              )
            );
            default = { };
          };
        };
      };
      default = { };
    };
  };

  nixosStubs = {
    options.environment.systemPackages = lib.mkOption {
      type = lib.types.listOf lib.types.package;
      default = [ ];
    };
    # The system-wide environment variables (nixpkgs' own
    # `environment.variables`: string values, empty here like its
    # default). The apps slot sets `EDITOR`/`VISUAL` through it.
    options.environment.variables = lib.mkOption {
      type = lib.types.attrsOf lib.types.str;
      default = { };
    };
    # nixpkgs' own `nixos/modules/programs/environment.nix` default
    # (`EDITOR="nano"` at `mkDefault`): the stub baseline carries it so
    # the editor pins prove the slot beats it at `mkOverride 900`
    # instead of conflicting with it at `mkDefault`.
    config.environment.variables.EDITOR = lib.mkDefault "nano";
    # nixpkgs' own `environment.sessionVariables` (what
    # `programs.neovim.defaultEditor` sets at `mkOverride 900`): empty
    # here like its default, so the neovim-together pin evaluates
    # against the real shape.
    options.environment.sessionVariables = lib.mkOption {
      type = lib.types.attrsOf lib.types.str;
      default = { };
    };
    # The system environment's link list
    # (`/run/current-system/sw`): the look catalog adds `share/scoot`
    # beside nixpkgs' own subpaths (a plain string list, empty here
    # like the real `system-path.nix` default).
    options.environment.pathsToLink = lib.mkOption {
      type = lib.types.listOf lib.types.str;
      default = [ ];
    };
    options.services.displayManager.sessionPackages = lib.mkOption {
      type = lib.types.listOf lib.types.package;
      default = [ ];
    };
    # Present so the test can prove the module leaves it alone: the
    # never-strand pin is "additive session entry", i.e. this stays null.
    options.services.displayManager.defaultSession = lib.mkOption {
      type = lib.types.nullOr lib.types.str;
      default = null;
    };
    # The login screens the greeter option is checked against: GDM and
    # SDDM must be off for greetd/ReGreet (refused at eval). Plain bools
    # defaulting to off, like the real modules.
    options.services.displayManager.gdm.enable = lib.mkOption {
      type = lib.types.bool;
      default = false;
    };
    options.services.displayManager.sddm.enable = lib.mkOption {
      type = lib.types.bool;
      default = false;
    };
    # The console autologin the desktop profile's linger warning reads
    # (`services.getty.autologinUser`, null by default like the real
    # getty module), plus the display-manager autologin it must NOT
    # fire for (a login-screen autologin is class `user`, whose manager
    # starts -- pinned by osDeskDmAutologin below).
    options.services.getty.autologinUser = lib.mkOption {
      type = lib.types.nullOr lib.types.str;
      default = null;
    };
    options.services.displayManager.autoLogin.enable = lib.mkOption {
      type = lib.types.bool;
      default = false;
    };
    options.services.displayManager.autoLogin.user = lib.mkOption {
      type = lib.types.nullOr lib.types.str;
      default = null;
    };
    # The launcher's user units (`scoot.service`, `scoot-shutdown.target`).
    # An attrs-of-lineshape, like the real `systemd.user.units`: the pins
    # below read `.text` out of each.
    options.systemd.user.units = lib.mkOption {
      type = lib.types.attrsOf (
        lib.types.submodule {
          options = {
            text = lib.mkOption {
              type = lib.types.nullOr lib.types.lines;
              default = null;
            };
          };
        }
      );
      default = { };
    };
    # The bar's user service (`scootbar.service` from
    # `nix/modules/scootbar-nixos.nix`): only the combined desktop
    # evaluations below import that module.
    options.systemd.user.services = lib.mkOption {
      type = lib.types.attrsOf lib.types.raw;
      default = { };
    };
    # The idle policy's docked-lid rule (the canonical
    # `settings.Login.HandleLidSwitchDocked` path, as far as the stub
    # goes: the real option is a freeform submodule, this proves the
    # value lands, and the real-NixOS pin below checks it against
    # nixpkgs' own module). Unset here, as there (logind's own
    # default, "ignore", then applies). Strings, bools and string
    # lists: nixpkgs declares `KillUserProcesses` a bool (defaulting
    # to false, which the power policy leaves alone -- the real-NixOS
    # pin below checks that inherited default), and the greeter sets
    # `KillOnlyUsers = [ "greeter" ]` through the freeform leaves.
    options.services.logind.settings.Login = lib.mkOption {
      type = lib.types.attrsOf (
        lib.types.either lib.types.str (lib.types.either lib.types.bool (lib.types.listOf lib.types.str))
      );
      default = { };
    };
    # The locker's PAM service (any key goes: the real option is an
    # attrs-of-submodule, this proves presence, not its schema).
    options.security.pam.services = lib.mkOption {
      type = lib.types.attrsOf lib.types.raw;
      default = { };
    };
    # The capture slot's portal service and PipeWire: the real options
    # are nixpkgs' own (`services/xdg/portal.nix` for `xdg.portal`,
    # `services/desktops/pipewire` for `services.pipewire`); these
    # prove the values land, not their schemas.
    options.xdg.portal.enable = lib.mkOption {
      type = lib.types.bool;
      default = false;
    };
    options.xdg.portal.extraPortals = lib.mkOption {
      type = lib.types.listOf lib.types.package;
      default = [ ];
    };
    options.xdg.portal.config = lib.mkOption {
      type = lib.types.attrsOf lib.types.raw;
      default = { };
    };
    options.services.pipewire.enable = lib.mkOption {
      type = lib.types.bool;
      default = false;
    };
    # The power policy's system services (PPD, UPower, udev rules,
    # system units, tmpfiles): plain values the pins read, like the
    # logind and PAM stubs above. The real options merge repeated
    # `extraRules` the same way (nixpkgs' `lines` type concatenates).
    options.services.power-profiles-daemon = lib.mkOption {
      type = lib.types.attrsOf lib.types.raw;
      default = { };
    };
    options.services.upower = lib.mkOption {
      type = lib.types.attrsOf lib.types.raw;
      default = { };
    };
    options.services.udev.extraRules = lib.mkOption {
      type = lib.types.lines;
      default = "";
    };
    options.systemd.services = lib.mkOption {
      type = lib.types.attrsOf lib.types.raw;
      default = { };
    };
    options.systemd.timers = lib.mkOption {
      type = lib.types.attrsOf lib.types.raw;
      default = { };
    };
    options.systemd.tmpfiles.rules = lib.mkOption {
      type = lib.types.listOf lib.types.str;
      default = [ ];
    };
    # The privilege prompt's authority (polkitd) and the keyring's
    # D-Bus activation files, wrapper and greetd login path: plain
    # values the pins read, like the logind and PAM stubs above. The
    # greetd switch is nixpkgs' own option on real NixOS (its greetd
    # module); here it only gates the PAM pair, which the real-NixOS
    # pins below check against the real modules.
    options.security.polkit.enable = lib.mkOption {
      type = lib.types.bool;
      default = false;
    };
    options.services.dbus.packages = lib.mkOption {
      type = lib.types.listOf lib.types.package;
      default = [ ];
    };
    options.security.wrappers = lib.mkOption {
      type = lib.types.attrsOf lib.types.raw;
      default = { };
    };
    # The system dconf switch the profile turns on (nixpkgs'
    # `programs/dconf.nix` on real NixOS, a plain bool defaulting to
    # off there too): the real-NixOS pins below check it against that
    # module.
    options.programs.dconf.enable = lib.mkOption {
      type = lib.types.bool;
      default = false;
    };
    # The greetd login switch is nixpkgs' own option on real NixOS
    # (its greetd module); in the stub evaluations below it comes
    # from `regreetStubs`, which rides along in every NixOS
    # evaluation -- it only gates the PAM pair, which the real-NixOS
    # pins check against the real modules.
    # The automounter's daemon (udisks2, which the trayless udiskie
    # mounts through) and the services the pickers must never take
    # over (NetworkManager, Bluetooth hardware): plain bools the pins
    # read, proving the module leaves the latter two alone. The real
    # options enable the daemons; here only the values land.
    options.services.udisks2.enable = lib.mkOption {
      type = lib.types.bool;
      default = false;
    };
    options.networking.networkmanager.enable = lib.mkOption {
      type = lib.types.bool;
      default = false;
    };
    options.hardware.bluetooth.enable = lib.mkOption {
      type = lib.types.bool;
      default = false;
    };
  };

  # Stand-ins for what nixpkgs' own regreet module
  # (`services/display-managers/regreet.nix` at the pinned rev, imported
  # by `nix/modules/nixos.nix` itself) sets and reads. These ride along
  # in every NixOS evaluation through `evalNixosWith`, greeter or not.
  # The pins below read `enable` and `settings.background.path` out of
  # the real module -- so the wiring is checked against nixpkgs' option,
  # not a copy of it (which is also what catches a future rename like
  # the `programs.regreet` one this rev already carries as an alias) --
  # and the module's own assertion (the login user exists) must
  # evaluate, which is what the `user` default is for (matching nixpkgs
  # greetd's own `mkDefault "greeter"`). Nothing here is built:
  # evaluation only.
  regreetStubs = {
    options.services.greetd.enable = lib.mkOption {
      type = lib.types.bool;
      default = false;
    };
    options.services.greetd.settings = lib.mkOption {
      type = lib.types.submodule {
        options.default_session = lib.mkOption {
          type = lib.types.submodule {
            options.command = lib.mkOption {
              type = lib.types.nullOr lib.types.str;
              default = null;
            };
            options.user = lib.mkOption {
              type = lib.types.str;
              default = "greeter";
            };
          };
          default = { };
        };
      };
      default = { };
    };
    options.services.accounts-daemon.enable = lib.mkOption {
      type = lib.types.bool;
      default = false;
    };
    options.environment.etc = lib.mkOption {
      type = lib.types.attrsOf (
        lib.types.submodule {
          options.source = lib.mkOption {
            type = lib.types.nullOr lib.types.path;
            default = null;
          };
          options.text = lib.mkOption {
            type = lib.types.nullOr lib.types.lines;
            default = null;
          };
        }
      );
      default = { };
    };
    options.systemd.tmpfiles.settings = lib.mkOption {
      type = lib.types.attrsOf lib.types.raw;
      default = { };
    };
    options.fonts.packages = lib.mkOption {
      type = lib.types.listOf lib.types.package;
      default = [ ];
    };
    options.users.users = lib.mkOption {
      type = lib.types.attrsOf lib.types.raw;
      default = { };
    };
    # What scootgreet's `screenReader.enable` turns on: nixpkgs'
    # `services/desktops/gnome/at-spi2-core.nix` and
    # `services/accessibility/speechd.nix` at the pinned rev (orca.nix
    # sets the same two). A definition needs its option even under a
    # false `mkIf`; the real-NixOS checks in nix/scootgreet-tests.nix
    # read them against the real modules.
    options.services.gnome.at-spi2-core.enable = lib.mkOption {
      type = lib.types.bool;
      default = false;
    };
    options.services.speechd.enable = lib.mkOption {
      type = lib.types.bool;
      default = false;
    };
  };

  # The one Stylix leaf the greeter's `background` assertion reads
  # (image set, regreet target on). Only the conflict-case evaluation
  # declares it; every other greeter evaluation runs with no Stylix at
  # all, which is what proves the `config.stylix or {}` fallback.
  stylixRegreetStub = {
    options.stylix.image = lib.mkOption {
      type = lib.types.nullOr lib.types.raw;
      default = null;
    };
    options.stylix.targets.regreet.enable = lib.mkOption {
      type = lib.types.bool;
      default = false;
    };
  };
  # The package set the pure-module evaluations below resolve against:
  # the pinned nixpkgs carries neither scootlaunch nor scootnotify (the
  # flake's own builds reach users through the overlay or the flake
  # wrappers), so the launcher and notification defaults' packages --
  # and every menu default following the launcher daemon -- would
  # resolve to null and refuse loudly there. The test
  # set layers the same stand-ins the scootlaunch and scootnotify
  # evaluations already use, so the pure modules resolve the defaults
  # the way a nixpkgs shipping both would. Two paths stay pinned
  # against other sets: the no-overlay refusals (null, failing loudly)
  # against raw `pkgs` once below, and the flake's real builds through
  # `overlaid` and the flake wrappers.
  testPkgs = pkgs.appendOverlays [
    (final: prev: {
      scootlaunch = fakeLaunchScoot;
      scootnotify = fakeNotifyScoot;
      scootlock = fakeLockScoot;
    })
  ];
  evalHomeModules =
    extra: cfg:
    lib.evalModules {
      modules = [
        ./modules/home.nix
        baseStubs
        homeStubs
        ({ config, ... }: {
          # The catalog's render binary in every evaluation (a fake: the
          # renders are derivations as values here, never built). An eval
          # that sets `lookPackage` itself still wins (`//` keeps the
          # right side), so the null-catalog path stays testable.
          programs.scoot = {
            lookPackage = lib.mkDefault fakeLook;
          }
          // cfg;
        })
      ]
      ++ extra;
      specialArgs = {
        pkgs = testPkgs;
      };
    };
  evalHome = evalHomeModules [ ];

  # The things the scoot module reads of Stylix, as Stylix defines them
  # (checked by hand against nix-community/stylix at fb28acd, the rev
  # `nix/scootbar-tests.nix` names: `stylix/palette.nix` for `polarity`,
  # `image` and `imageScalingMode`, `stylix/cursor.nix` for `cursor`,
  # `stylix/fonts.nix` for the faces and the four sizes,
  # `stylix/opacity.nix` for the two opacities, `stylix/target.nix` for
  # `enable`, the palette module for `lib.stylix.colors`). A rename
  # there would pass this file and miss on a real Stylix; the reads
  # below are the sites to look at. `image` is a store path, as
  # Stylix's `pathInStore` coercion makes it. Every slot has its own
  # value, so a swapped slot fails the synthesis pins below.
  #
  # Plus what the scootbar module's bar-only path reads of it (the same
  # rev, the same files): only the combined desktop-plus-bar
  # evaluations below touch those, through the same stub.
  styImage = builtins.toFile "stylix-wallpaper.png" "fake wallpaper";
  fakeCursorPkg = pkgs.runCommand "fake-cursor-theme" { } ''
    mkdir -p $out/share/icons/Vanilla-DMZ/cursors
    : > $out/share/icons/Vanilla-DMZ/cursors/left_ptr
  '';
  # The stub palette, shared with the synthesis pins below: one value
  # per slot, so a swapped slot fails.
  stylixPaletteFull = {
    base00 = "#101010";
    base01 = "#1c1c1c";
    base02 = "#2a2a2a";
    base03 = "#303030";
    base04 = "#4a4a4a";
    base05 = "#e0e0e0";
    base06 = "#ececec";
    base07 = "#f5f5f5";
    base08 = "#ff0000";
    base09 = "#ff8800";
    base0A = "#ffee00";
    base0B = "#00dd00";
    base0C = "#00dddd";
    base0D = "#0000ff";
    base0E = "#cc00cc";
    base0F = "#885522";
  };
  # The eleven Stylix targets that can own a path scoot also themes
  # (D14): the `look-stylix-targets` file lists the enabled ones.
  stylixTargetNames = [
    "gtk"
    "qt"
    "foot"
    "mako"
    "fuzzel"
    "swaylock"
    "wob"
    "fcitx5"
    "starship"
    "helix"
    "btop"
  ];
  stylixStub =
    {
      enable ? true,
      polarity ? "either",
      cursor ? {
        name = "Vanilla-DMZ";
        package = fakeCursorPkg;
        size = 24;
      },
      image ? styImage,
      mode ? "fill",
      targets ? { },
      sansName ? "DejaVu Sans",
      monoName ? "DejaVu Sans Mono",
    }:
    {
      options.stylix.enable = lib.mkOption {
        type = lib.types.bool;
        default = false;
      };
      options.stylix.polarity = lib.mkOption {
        type = lib.types.enum [
          "either"
          "light"
          "dark"
        ];
        default = "either";
      };
      options.stylix.cursor = lib.mkOption {
        type = lib.types.nullOr lib.types.raw;
        default = null;
      };
      options.stylix.image = lib.mkOption {
        type = lib.types.nullOr lib.types.path;
        default = null;
      };
      options.stylix.imageScalingMode = lib.mkOption {
        type = lib.types.str;
        default = "fill";
      };
      options.stylix.fonts.sansSerif = lib.mkOption {
        type = lib.types.nullOr lib.types.raw;
        default = null;
      };
      options.stylix.fonts.monospace = lib.mkOption {
        type = lib.types.nullOr lib.types.raw;
        default = null;
      };
      options.stylix.fonts.sizes.desktop = lib.mkOption {
        type = lib.types.int;
        default = 10;
      };
      options.stylix.fonts.sizes.applications = lib.mkOption {
        type = lib.types.int;
        default = 12;
      };
      options.stylix.fonts.sizes.terminal = lib.mkOption {
        type = lib.types.int;
        default = 12;
      };
      options.stylix.fonts.sizes.popups = lib.mkOption {
        type = lib.types.int;
        default = 10;
      };
      options.stylix.opacity.popups = lib.mkOption {
        type = lib.types.float;
        default = 1.0;
      };
      options.stylix.opacity.terminal = lib.mkOption {
        type = lib.types.float;
        default = 1.0;
      };
      options.stylix.targets = lib.listToAttrs (
        map (name: {
          inherit name;
          value = {
            enable = lib.mkOption {
              type = lib.types.bool;
              default = false;
            };
          };
        }) stylixTargetNames
      );
      config = {
        stylix.enable = enable;
        stylix.polarity = polarity;
        stylix.cursor = cursor;
        stylix.image = image;
        stylix.imageScalingMode = mode;
        stylix.fonts.sansSerif = {
          name = sansName;
          package = pkgs.dejavu_fonts.minimal;
        };
        stylix.fonts.monospace = {
          name = monoName;
          package = pkgs.dejavu_fonts.minimal;
        };
        stylix.fonts.sizes.desktop = 10;
        stylix.fonts.sizes.applications = 12;
        stylix.fonts.sizes.terminal = 11;
        stylix.fonts.sizes.popups = 9;
        stylix.opacity.popups = 0.8;
        stylix.opacity.terminal = 0.9;
        stylix.targets = targets;
        lib.stylix.colors.withHashtag = stylixPaletteFull;
      };
    };
  # The pure synthesis, called directly: the full input (every read
  # the stub declares) and the base variant (no image, no cursor, an
  # explicit light resolution over the afterglow shipped look),
  # plus the two refusals.
  # Whether a NixOS eval's greeter backdrop is `look`'s wallpaper as a
  # PNG ReGreet decodes: the build-time conversion of that look's WebP
  # (named after the look's directory), never the WebP itself. The bytes
  # are checked at build time below (24c).
  greeterBackdropOf =
    look: eval:
    lib.hasSuffix "-scoot-greeter-${look}.png" (toString eval.config.programs.scoot.greeter.background);
  stylixSynthLib = import ./lib/look-from-stylix.nix { inherit lib; };
  defaultShippedLook = (import ./lib/look-shipped.nix { inherit lib; }).looks."afterglow";
  # The looks built on agent-generated wallpapers, deleted from the
  # catalog and retired to afterglow.
  retiredGenerated = [
    "frostline"
    "graphite"
    "hearth"
    "matte-ink"
    "nocturne"
    "sumi"
  ];
  stylixSynthFull = stylixSynthLib.synthesize {
    colors = stylixPaletteFull;
    fontsSans = {
      name = "DejaVu Sans";
      package = "/store/sans";
    };
    fontsMono = {
      name = "DejaVu Sans Mono";
      package = "/store/mono";
    };
    sizes = {
      desktop = 10;
      popups = 9;
      applications = 12;
      terminal = 11;
    };
    opacity = {
      popups = 0.8;
      terminal = 0.9;
    };
    cursor = {
      name = "Vanilla-DMZ";
      size = 24;
    };
    image = styImage;
    imageMode = "tile";
    isDark = true;
    baseLook = null;
  };
  stylixSynthBase = stylixSynthLib.synthesize {
    colors = stylixPaletteFull;
    fontsSans = {
      name = "DejaVu Sans";
      package = "/store/sans";
    };
    fontsMono = {
      name = "DejaVu Sans Mono";
      package = "/store/mono";
    };
    sizes = {
      desktop = 10;
      popups = 9;
      applications = 12;
      terminal = 11;
    };
    opacity = {
      popups = 0.8;
      terminal = 0.9;
    };
    cursor = null;
    image = null;
    isDark = false;
    baseLook = defaultShippedLook;
  };
  stylixSynthMissingSlot = stylixSynthLib.synthesize {
    colors = builtins.removeAttrs stylixPaletteFull [ "base05" ];
    isDark = true;
  };
  stylixSynthBadImage = stylixSynthLib.synthesize {
    colors = stylixPaletteFull;
    isDark = true;
    image = builtins.toFile "w.svg" "not an image scootbg decodes";
    imageMode = "fill";
  };
  # Out-of-range numbers clamp into the look grammar's ranges instead
  # of refusing (Stylix's own types admit them): sizes into 4..192
  # points, opacity into 0..1, cursor size into 4..256.
  stylixSynthClamped = stylixSynthLib.synthesize {
    colors = stylixPaletteFull;
    isDark = true;
    sizes = {
      desktop = 200;
      popups = 0;
      applications = 12;
      terminal = 11;
    };
    opacity = {
      popups = 1.5;
      terminal = 0.9;
    };
    cursor = {
      name = "Vanilla-DMZ";
      size = 300;
    };
  };
  # Non-grammar companion names (a non-Latin face, an injection-shaped
  # cursor name) drop out with a warning instead of refusing: the
  # faces fall back, the cursor keeps its size without the name.
  stylixSynthNonLatin = stylixSynthLib.synthesize {
    colors = stylixPaletteFull;
    fontsSans = {
      name = "文泉驿微米黑";
      package = "/store/sans";
    };
    fontsMono = {
      name = "DejaVu Sans Mono";
      package = "/store/mono";
    };
    isDark = true;
    cursor = {
      name = "Evil\"; rm -rf ~; echo \"";
      size = 24;
    };
  };
  # M1: a literal `stylix` in `looks` with synthesis off refuses
  # loudly instead of vanishing (`tryEval` catches the throw;
  # forcing `.names` forces the entries).
  stylixLiteralOff = builtins.tryEval (
    (
      (import ./look-catalog.nix {
        inherit lib pkgs;
        scootLook = fakeLook;
        fallbackUiPackage = null;
        fallbackFont = null;
      }).mkCatalog
        {
          looks = [
            "afterglow"
            "stylix"
          ];
          stylix = null;
        }
    ).names
  );

  # Look packs (`lookPacks.<name>` flake outputs): a directory of
  # looks given in `programs.scoot.looks`. `packNames` is the entry
  # names `mkEntries` expands a list to; `packRefused` is whether
  # forcing them throws (`tryEval` cannot carry the message; the
  # texts are pinned in the docs from a `nix eval`).
  packLib = import ./look-catalog.nix {
    inherit lib pkgs;
    scootLook = null;
    fallbackUiPackage = null;
    fallbackFont = null;
  };
  packNames = looks: map (e: e.name) (packLib.mkEntries looks);
  # A store path as a string carrying context (a flake input's shape).
  ctxPack = "${./test-looks}";
  ctxPackEmpty = "${./test-look-packs/empty}";
  packRefused = looks: !(builtins.tryEval (builtins.deepSeq (packNames looks) true)).success;

  evalHomeStylix =
    stub: cfg:
    lib.evalModules {
      modules = [
        ./modules/home.nix
        baseStubs
        homeStubs
        (stylixStub stub)
        ({ config, ... }: {
          programs.scoot = {
            lookPackage = lib.mkDefault fakeLook;
          }
          // cfg;
        })
      ];
      specialArgs = {
        pkgs = testPkgs;
      };
    };

  # The pure NixOS module with `pkgs` as given. Every configuration
  # below that is not about scootbg gets a stand-in `wallpaper.package`
  # (`evalNixos`), so that `wallpaper.enable` (on by default) cannot make
  # an unrelated pin's assertions fail -- or, worse, make a pin that
  # expects a failure pass for the wrong reason.
  # Like `evalNixosWith` below without the catalog fake: for evaluations
  # through the flake wrapper or overlay, whose own `lookPackage`
  # default (the real build) must stand, unshadowed by the fake.
  evalNixosWithRealLook =
    modules: pkgs': cfg:
    lib.evalModules {
      modules = modules ++ [
        baseStubs
        nixosStubs
        regreetStubs
        ({ config, ... }: { programs.scoot = cfg; })
      ];
      specialArgs = {
        pkgs = pkgs';
        modulesPath = "${pkgs'.path}/nixos/modules";
      };
    };
  evalNixosWith =
    modules: pkgs': cfg:
    lib.evalModules {
      modules = modules ++ [
        baseStubs
        nixosStubs
        # Beside our own module, which imports nixpkgs' regreet module
        # (see `imports` in `nix/modules/nixos.nix`): its surroundings
        # ride along in every NixOS evaluation, greeter or not, the
        # same way `nixosStubs` rides along for NixOS-owned options.
        regreetStubs
        ({ config, ... }: {
          # As in `evalHomeModules` above: the catalog's render binary
          # in every evaluation, still overridable per eval.
          programs.scoot = {
            lookPackage = lib.mkDefault fakeLook;
          }
          // cfg;
        })
      ];
      specialArgs = {
        pkgs = pkgs';
        modulesPath = "${pkgs'.path}/nixos/modules";
      };
    };
  evalNixosBare = evalNixosWith [ ./modules/nixos.nix ] testPkgs;
  evalNixos = evalNixosWith [
    ./modules/nixos.nix
    { programs.scoot.wallpaper.package = lib.mkDefault fakeBg; }
  ] testPkgs;

  # Like `evalHomeStylix` for the NixOS side: the full Stylix stub
  # beside the NixOS module (the greeter's regreet surroundings ride
  # along, as in every NixOS evaluation).
  evalNixosStylix =
    stub: cfg:
    lib.evalModules {
      modules = [
        ./modules/nixos.nix
        baseStubs
        nixosStubs
        regreetStubs
        (stylixStub stub)
        { programs.scoot.wallpaper.package = lib.mkDefault fakeBg; }
        ({ config, ... }: {
          programs.scoot = {
            lookPackage = lib.mkDefault fakeLook;
          }
          // cfg;
        })
      ];
      specialArgs = {
        pkgs = testPkgs;
        modulesPath = "${testPkgs.path}/nixos/modules";
      };
    };

  fakePkg = pkgs.runCommand "fake-scoot" { } ''
    mkdir -p $out/bin
    echo '#!/bin/sh' > $out/bin/scoot
    chmod +x $out/bin/scoot
  '';
  # A stand-in `scoot-look` binary for the catalog renders: the renders
  # are derivations as values in these evaluations, never built, so the
  # binary never runs here — the real build-time rendering is proven by
  # the render derivation shape below and live on the dev VM.
  fakeLook = pkgs.runCommand "fake-scoot-look" { } ''
    mkdir -p $out/bin
    echo '#!/bin/sh' > $out/bin/scoot-look
    chmod +x $out/bin/scoot-look
  '';
  fakeBg = pkgs.runCommand "fake-scootbg" { } ''
    mkdir -p $out/bin
    echo '#!/bin/sh' > $out/bin/scootbg
    chmod +x $out/bin/scootbg
  '';
  # The capture scripts' toast/skip behavior, with tools that can be made
  # to fail or cancel from the environment: `SLURP_CANCEL`/`SLURP_OUT`
  # and `GRIM_FAIL` for the cancelled-picker and failed-grim cases, and a
  # `scoot` that records the toast it was asked for.
  toastStub = name: body: pkgs.writeShellScriptBin name body;
  toastScootStub = toastStub "scoot" ''
    echo "$*" >> "$SCOOT_TOAST_LOG"
  '';
  toastSlurpStub = toastStub "slurp" ''
    if [ "''${SLURP_CANCEL:-0}" = 1 ]; then exit 1; fi
    if [ "''${SLURP_OUT+x}" = x ]; then echo "$SLURP_OUT"; else echo "0,0 10x10"; fi
  '';
  toastGrimStub = toastStub "grim" ''
    if [ "''${GRIM_FAIL:-0}" = 1 ]; then exit 1; fi
    printf png
  '';
  toastCopyStub = toastStub "wl-copy" "cat >/dev/null";
  # A stand-in `scootlaunch` for the opt-in evaluations: named like the
  # real package, so `lib.getExe` resolves the binary the scripts name.
  fakeLaunchScoot =
    (pkgs.runCommand "scootlaunch" { } ''
      mkdir -p $out/bin
      echo '#!/bin/sh' > $out/bin/scootlaunch
      chmod +x $out/bin/scootlaunch
    '').overrideAttrs
      (old: {
        pname = "scootlaunch";
        __intentionallyOverridingVersion = true;
        meta = (old.meta or { }) // {
          mainProgram = "scootlaunch";
        };
      });
  # A stand-in `scootnotify` for the opt-in evaluations: named like the
  # real package, so `lib.getExe` resolves the binary the scripts and
  # the bar click name.
  # The flake's scootlock stand-in, `mainProgram` set as the real one's.
  fakeLockScoot =
    (pkgs.runCommand "scootlock" { } ''
      mkdir -p $out/bin
      echo '#!/bin/sh' > $out/bin/scootlock
      chmod +x $out/bin/scootlock
    '').overrideAttrs
      (old: {
        meta = (old.meta or { }) // {
          mainProgram = "scootlock";
        };
      });
  fakeNotifyScoot =
    (pkgs.runCommand "scootnotify" { } ''
      mkdir -p $out/bin
      echo '#!/bin/sh' > $out/bin/scootnotify
      chmod +x $out/bin/scootnotify
    '').overrideAttrs
      (old: {
        meta = (old.meta or { }) // {
          mainProgram = "scootnotify";
        };
      });
  # A stand-in fcitx5 addon (a CJK engine beside the core): a tiny
  # derivation, so the input-method `addons` pins stay hermetic (no
  # real engine in the check closure) on every platform.
  fakeImAddon = pkgs.runCommand "fake-fcitx5-addon" { } ''
    mkdir -p $out/lib/fcitx5
    : > $out/lib/fcitx5/libfakeaddon.so
  '';

  drvs = map (p: p.drvPath);
  system = pkgs.stdenv.hostPlatform.system;
  isLinux = pkgs.stdenv.hostPlatform.isLinux;
  failing = cfg: map (a: a.message) (lib.filter (a: !a.assertion) cfg.assertions);

  # The notification daemon's package as the modules default it: the
  # lean mako (no GTK stack -- `nix/modules/notifications-mako.nix`).
  # The same expression the two `package` defaults import, so the pins
  # below test what ships. Null off Linux, where `pkgs.mako` refuses
  # evaluation when forced.
  leanMako = if isLinux then import ./modules/notifications-mako.nix { inherit pkgs; } else null;
  # The lean daemon's runtime closure, as store paths (for the
  # no-GTK-stack content check). Building it needs no network; off
  # Linux it is never referenced.
  leanMakoClosure = if isLinux then pkgs.closureInfo { rootPaths = [ leanMako ]; } else null;
  # The clipboard manager's package as the modules default it: the lean
  # cliphist (no contrib pickers -- `nix/modules/clipboard-cliphist.nix`).
  # The same expression the two `managerPackage` defaults import, so the
  # pins below test what ships. Null off Linux, where `pkgs.cliphist`
  # refuses evaluation when forced.
  leanClip = if isLinux then import ./modules/clipboard-cliphist.nix { inherit pkgs; } else null;
  # The lean manager's runtime closure, as store paths (for the
  # no-picker-fat content check). Building it needs no network; off
  # Linux it is never referenced.
  leanClipClosure = if isLinux then pkgs.closureInfo { rootPaths = [ leanClip ]; } else null;
  # The desktop profile's default cursor theme as the modules default
  # it: Mocu white on `out` (plus Mocu-Black on `black`), built from
  # the vendored SVGs scoot also draws as its built-in cursors. The
  # same expression both `cursor.package` defaults import, so the pins
  # below test what ships. Null off Linux, where the profile's tools
  # default to null instead.
  mocuTheme = if isLinux then import ./mocu-cursor-theme.nix { inherit pkgs; } else null;

  # --- scootbg ([wallpaper]) evaluations under test ---
  # NixOS: on by default with `enable`, installing the package.
  osWallOn = evalNixos {
    enable = true;
    package = fakePkg;
  };
  # NixOS: opted out.
  osWallOff = evalNixos {
    enable = true;
    package = fakePkg;
    wallpaper.enable = false;
  };
  # NixOS: scootbg alone, for another compositor.
  osWallOnly = evalNixos { wallpaper.enable = true; };
  # NixOS, direct module, no overlay, no package: off by default, so an
  # upgrade breaks nobody's evaluation...
  osWallNoPkg = evalNixosBare {
    enable = true;
    package = fakePkg;
  };
  # ...while asking for it explicitly with no package is loud.
  osWallNoPkgExplicit = evalNixosBare {
    enable = true;
    package = fakePkg;
    wallpaper.enable = true;
  };
  # Home-manager: a `[wallpaper]` table installs scootbg and gets its path.
  hmWall = evalHome {
    enable = true;
    package = fakePkg;
    wallpaper.package = fakeBg;
    settings.wallpaper = {
      image = "~/Pictures/hills.jpg";
      output."DP-2".color = "#101014";
    };
  };
  # ...a `command` the user set wins.
  hmWallOwnCommand = evalHome {
    enable = true;
    wallpaper.package = fakeBg;
    settings.wallpaper = {
      color = "#1e1e2e";
      command = "/opt/scootbg/bin/scootbg";
    };
  };
  # ...no table: nothing installed, nothing added.
  hmNoWall = evalHome {
    enable = true;
    wallpaper.package = fakeBg;
    settings.layout.gap = 4;
  };
  # ...opted out: the table renders as written, nothing installed.
  hmWallOff = evalHome {
    enable = true;
    wallpaper.enable = false;
    wallpaper.package = fakeBg;
    settings.wallpaper.color = "#1e1e2e";
  };
  # ...a `wallpaper` that is not a table renders as written (scoot refuses
  # it by name at startup) rather than failing evaluation.
  hmWallNotTable = evalHome {
    enable = true;
    wallpaper.package = fakeBg;
    settings.wallpaper = "blue";
  };
  # ...a `{ url, hash }` image: fetched once at build time (a `file://`
  # fixture, so the check needs no network: fixed-output fetching runs
  # anywhere), the settings and the rendered TOML naming the fetched file.
  urlWallpaperFile = builtins.toFile "url-wallpaper.png" "fake downloaded wallpaper";
  urlWallpaperHash = builtins.hashFile "sha256" urlWallpaperFile;
  hmWallUrl = evalHome {
    enable = true;
    package = fakePkg;
    wallpaper.package = fakeBg;
    settings.wallpaper = {
      image = {
        url = "file://${urlWallpaperFile}";
        hash = urlWallpaperHash;
      };
      mode = "fill";
    };
  };
  # ...a set without string `url` and `hash` fails loudly at eval (an
  # assertion, checked below with `allAssertionsHold`).
  hmWallUrlBad = evalHome {
    enable = true;
    settings.wallpaper.image = {
      url = "file://${urlWallpaperFile}";
    };
  };
  # ...and a per-output `{ url, hash }` image resolves the same way: the
  # top-level string renders as written beside the fetched per-output file.
  hmWallPerOutputUrl = evalHome {
    enable = true;
    package = fakePkg;
    wallpaper.package = fakeBg;
    settings.wallpaper = {
      image = "~/Pictures/hills.jpg";
      output."DP-2".image = {
        url = "file://${urlWallpaperFile}";
        hash = urlWallpaperHash;
      };
    };
  };

  # --- Stylix evaluations under test ---
  # Themed: the synthesis is on (the `stylix` look, the declared
  # default). `package` set so the install pins below mean something.
  hmStylix = evalHomeStylix { } {
    enable = true;
    package = fakePkg;
  };
  # An explicit light polarity resolves light even for a dark palette.
  hmStylixLight = evalHomeStylix { polarity = "light"; } {
    enable = true;
  };
  # A non-default scaling mode passes into the synthesis verbatim.
  hmStylixTile = evalHomeStylix { mode = "tile"; } {
    enable = true;
  };
  # Stylix's own switch off: as if Stylix were absent.
  hmStylixDisabled = evalHomeStylix { enable = false; } {
    enable = true;
  };
  # The module's own switch off: as if Stylix were absent.
  hmStylixOptOut = evalHomeStylix { } {
    enable = true;
    stylix.enable = false;
  };
  # No cursor set (Stylix without one): the synthesis stays, without
  # the cursor half.
  hmStylixNoCursor = evalHomeStylix { cursor = null; } {
    enable = true;
  };
  # No image set: the synthesis stays, without the image half (so no
  # wallpaper from Stylix).
  hmStylixNoImage = evalHomeStylix { image = null; } {
    enable = true;
  };
  # The wallpaper half off (`stylix.wallpaper.enable = false`): the
  # image stays out even with one set, while the rest stays Stylix's.
  hmStylixWallpaperOff = evalHomeStylix { } {
    enable = true;
    stylix.wallpaper.enable = false;
  };
  # The trap resolved: a user color with Stylix's image set, wallpaper
  # half off -- just the color, no image beside it.
  hmStylixColor = evalHomeStylix { } {
    enable = true;
    wallpaper.package = fakeBg;
    stylix.wallpaper.enable = false;
    settings.wallpaper.color = "#101014";
  };
  # Stylix targets owning paths scoot themes (D14): the file lists
  # them, one app per line.
  hmStylixTargets =
    evalHomeStylix
      {
        targets = {
          gtk.enable = true;
          foot.enable = true;
        };
      }
      {
        enable = true;
      };
  # A non-Latin Stylix face: left out with a warning, the synthesis
  # stays (the face falls back below).
  hmStylixNonLatin = evalHomeStylix { sansName = "文泉驿微米黑"; } {
    enable = true;
    package = fakePkg;
  };

  # --- the flake's wrappers, overlay and Darwin (only from flake.nix) ---
  withFlake = flake != null;
  built = flake.packages.${system} or { };
  evalHomeWith =
    module: pkgs': cfg:
    lib.evalModules {
      modules = [
        module
        baseStubs
        homeStubs
        ({ config, ... }: { programs.scoot = cfg; })
      ];
      specialArgs = {
        pkgs = pkgs';
      };
    };
  # A flake consumer: `enable` and a `[wallpaper]` table, nothing else.
  osFlake = evalNixosWithRealLook [ flake.nixosModule ] pkgs { enable = true; };
  # The flake's NixOS module inside a real NixOS evaluation (nixpkgs' own
  # `eval-config.nix`: the full module list, `pkgs` from `_module.args`
  # as every NixOS system gets it). The stub evaluations above hand
  # `pkgs` in through `specialArgs`, which hides a module reading `pkgs`
  # where `_module.args` is not yet available -- `imports` above all,
  # where it is infinite recursion on every real system (the regression
  # #416 shipped: importing the module failed, greeter or not). Only
  # options are read, so nothing is built and no root file system is
  # needed.
  # `extra`: more NixOS modules beside it (the user's own settings
  # outside `programs.scoot`).
  evalRealNixosWith =
    extra: cfg:
    import "${pkgs.path}/nixos/lib/eval-config.nix" {
      system = null;
      modules = [
        flake.nixosModule
        {
          nixpkgs.hostPlatform = system;
          programs.scoot = cfg;
        }
      ]
      ++ extra;
    };
  evalRealNixos = evalRealNixosWith [ ];
  osRealImported = evalRealNixos { };
  osRealGreeter = evalRealNixos {
    enable = true;
    greeter.enable = true;
  };
  # The desktop profile in a real NixOS evaluation: the idle policy's
  # system half against nixpkgs' own logind and PAM modules (not the
  # stubs above) -- in particular the canonical `settings.Login`
  # path, not the renamed alias.
  osRealIdle = evalRealNixos {
    enable = true;
    desktop.enable = true;
  };
  # The linger warning against real nixpkgs modules (gh-462): a getty
  # autologin user with no `linger` warns, proving the stub
  # evaluations above agree with the real option shapes.
  osRealAutologin =
    evalRealNixosWith
      [
        {
          services.getty.autologinUser = "alice";
          users.users.alice.isNormalUser = true;
        }
      ]
      {
        enable = true;
        desktop.enable = true;
      };
  # The power policy in a real NixOS evaluation: the daemon, UPower,
  # logind and the charge units against nixpkgs' own modules (not the
  # stubs) -- in particular PPD's real service, UPower's real
  # percentage options, and the udev rule merge.
  osRealPower = evalRealNixos {
    enable = true;
    desktop.enable = true;
    desktop.power.enable = true;
  };
  # The greeter beside the power policy in a real NixOS evaluation:
  # both halves' logind keys present together and rendered (N3 -- the
  # two switches compose, they do not shadow each other).
  osRealGreeterPower = evalRealNixos {
    enable = true;
    desktop.enable = true;
    desktop.power.enable = true;
    greeter.enable = true;
  };
  # The auth/secrets pair in a real NixOS evaluation: the polkit
  # authority, the keyring's D-Bus files and wrapper, and the greetd
  # PAM pair against nixpkgs' own modules (not the stubs) -- in
  # particular the merged rule order beside greetd's own `login`
  # substack. Needs the greeter: without a greetd login there is no
  # stack to extend.
  osRealAuth = evalRealNixos {
    enable = true;
    desktop.enable = true;
    greeter.enable = true;
  };
  # System dconf for the look's dark-mode signal against nixpkgs' own
  # `programs/dconf.nix`: on with the profile and a look, a user's
  # plain `false` still winning, and off with scoot on but no profile.
  osRealDconf = evalRealNixos {
    enable = true;
    desktop.enable = true;
    look = "linen";
  };
  osRealDconfOff = evalRealNixosWith [ { programs.dconf.enable = false; } ] {
    enable = true;
    desktop.enable = true;
    look = "linen";
  };
  osRealNoProfile = evalRealNixos { enable = true; };
  # The system look catalog derivation from that same real evaluation
  # (found by name, like `withoutCatalog` below): the shell check
  # builds it and asserts the sources and renders land under
  # `share/scoot/`, which `pathsToLink` (pinned at eval above) links
  # into `/run/current-system/sw`.
  osRealLookCatalog =
    lib.findFirst (p: (p.name or "") == "scoot-looks-catalog")
      (throw "no scoot-looks-catalog in the real NixOS system packages")
      osRealDconf.config.environment.systemPackages;
  hmFlake = evalHomeWith flake.homeModule pkgs {
    enable = true;
    settings.wallpaper.color = "#1e1e2e";
  };
  # The same home configuration on a Mac: evaluates, installs the
  # client-only scoot, renders the table as written for the Linux box it
  # deploys to.
  hmDarwin = evalHomeWith flake.homeModule darwinPkgs {
    enable = true;
    settings.wallpaper.image = "~/Pictures/hills.jpg";
  };
  # --- the documented install configs (site/src/content/docs/start/install.mdx
  # and the top of desktop/index.md — keep in step with those pages). The minimal NixOS desktop, exactly the page's snippet, through
  # the flake wrapper a consumer imports.
  osDocsDesktop = evalNixosWithRealLook [ flake.nixosModule ] pkgs {
    enable = true;
    desktop.enable = true;
    look = "linen";
  };
  # ...plus the page's commented greeter option switched on: the opt-in
  # greeter (with the login user a real configuration provides, like the
  # sibling greeter pins). No XWayland package choice anymore: the single
  # `scoot` carries XWayland compiled in with the binary on `PATH`.
  osDocsDesktopFull = evalNixosWithRealLook [ flake.nixosModule greeterUser ] pkgs {
    enable = true;
    desktop.enable = true;
    look = "linen";
    package = built.scoot;
    greeter.enable = true;
  };
  # Standalone home-manager desktop: the page's home.nix snippet, through
  # the flake wrapper a consumer imports (`homeModules.scoot` — the only
  # spelling; the old `homeManagerModules` output is gone, pinned absent
  # below). (As a NixOS module it is the same module under
  # `home-manager.users.<name>` — see the page — so this evaluation
  # covers both forms.)
  hmDocsDesktop = evalHomeWith flake.homeModules.scoot pkgs {
    enable = true;
    desktop.enable = true;
    look = "linen";
  };
  # The same documented options through the pure module (stub packages,
  # like the sibling look pins): what the rendered-file check below reads.
  # The flake wrapper above only injects package defaults, pinned by
  # `hmFlake`; the options and the look render identically here.
  hmDocsDesktopPure = evalHome {
    enable = true;
    package = fakePkg;
    wallpaper.package = fakeBg;
    desktop.enable = true;
    look = "linen";
  };
  # The overlay, and the pure module defaulting to what it provides.
  overlaid = pkgs.appendOverlays [ flake.overlays.default ];
  # The add-on looks (nix/look-addon.nix): unfree, so `pkgs` (nixpkgs'
  # default config, `allowUnfree = false`) refuses them and a package set
  # that allows unfree builds them.
  unfreeOverlaid =
    (import pkgs.path {
      localSystem = pkgs.stdenv.hostPlatform.system;
      config.allowUnfree = true;
    }).appendOverlays
      [ flake.overlays.default ];
  hmAddon = evalHomeWith ./modules/home.nix unfreeOverlaid {
    enable = true;
    package = fakePkg;
    wallpaper.package = fakeBg;
    lookPackage = fakeLook;
    desktop.enable = true;
    looks = [
      "afterglow"
      unfreeOverlaid.scoot-look-evergreen
    ];
    look = "evergreen";
  };
  isUnfree = drv: lib.any (l: !(l.free or true)) (lib.toList (drv.meta.license or [ ]));
  # The docs site's licences and the one unfree licence the flake allows
  # for it (nix/lib/allow-unsplash-only.nix).
  unsplashLicense = import ./lib/look-addon-licenses.nix { inherit lib; } "Unsplash";
  allowUnsplashOnly = import ./lib/allow-unsplash-only.nix { inherit lib; };
  withLicense = license: {
    pname = "x";
    meta.license = license;
  };
  lookItem = (import ./lib/look-shipped.nix { inherit lib; }).lookItem;
  osOverlaid = evalNixosWithRealLook [ ./modules/nixos.nix ] overlaid { enable = true; };
  # The opt-in through the overlay: the daemon switch with the flake's
  # own scootlaunch as the default package (nothing explicit), on both
  # sides.
  hmOverlaidScoot = evalHomeWith ./modules/home.nix overlaid {
    enable = true;
    desktop.enable = true;
    look = null;
    desktop.launcher.daemon = "scootlaunch";
  };
  osOverlaidScoot = evalNixosWithRealLook [ ./modules/nixos.nix ] overlaid {
    enable = true;
    desktop.enable = true;
    look = null;
    desktop.launcher.daemon = "scootlaunch";
  };
  # The notify default through the overlay: nothing explicit, the
  # flake's own scootnotify as the default package on both sides (the
  # daemon spelled out here all the same, the way the launcher's
  # `overlaid` pair spells its own out).
  hmOverlaidNotify = evalHomeWith ./modules/home.nix overlaid {
    enable = true;
    desktop.enable = true;
    look = null;
    desktop.notifications.daemon = "scootnotify";
  };
  osOverlaidNotify = evalNixosWithRealLook [ ./modules/nixos.nix ] overlaid {
    enable = true;
    desktop.enable = true;
    look = null;
    desktop.notifications.daemon = "scootnotify";
  };
  # scootlock as the locker through the flake wrappers: the flake's own
  # build as the default package on both sides.
  hmFlakeScootlock = evalHomeWith flake.homeModule pkgs {
    enable = true;
    desktop.enable = true;
    look = null;
    desktop.idle.lock.daemon = "scootlock";
  };
  osFlakeScootlock = evalNixosWithRealLook [ flake.nixosModule ] pkgs {
    enable = true;
    desktop.enable = true;
    look = null;
    desktop.idle.lock.daemon = "scootlock";
  };
  # ...and swaylock-effects chosen by hand: no flake definition lands,
  # nixpkgs' own package stands.
  hmFlakeSwaylock = evalHomeWith flake.homeModule pkgs {
    enable = true;
    desktop.enable = true;
    look = null;
    desktop.idle.lock.daemon = "swaylock-effects";
  };
  darwinOverlaid = darwinPkgs.appendOverlays [ flake.overlays.default ];
  # `lib.hasInfix` over strings that name store paths: the check is of
  # text, so their context (the derivations they refer to) is dropped, which
  # the regex builtin under `hasInfix` otherwise refuses.
  contains =
    needle: haystack:
    lib.hasInfix (builtins.unsafeDiscardStringContext needle) (
      builtins.unsafeDiscardStringContext haystack
    );
  # scootbar's Cargo features through `.override` (nix/scootbar.nix).
  scootbarNoModules = built.scootbar.override { buildNoDefaultFeatures = true; };
  scootbarClockOnly = built.scootbar.override {
    buildNoDefaultFeatures = true;
    buildFeatures = [ "clock" ];
  };
  sorted = packages: lib.sort lib.lessThan (drvs packages);
  # The system look catalog beside the pinned tools: profile-on NixOS
  # evaluations carry the anonymous `scoot-looks-catalog` derivation
  # (the same entries as lists, pinned by name in `_lookCatalogPins`),
  # found here by name so the exact-list pins stay exact about
  # everything else.
  withoutCatalog = packages: lib.filter (p: (p.name or "") != "scoot-looks-catalog") packages;
  # A keymap slot script's `bin/` path, found in an evaluation's
  # installed packages by derivation name (the store hash is not
  # knowable in the pin, the name is).
  slotScriptBin =
    eval: name:
    let
      found = lib.findFirst (
        p: (p.name or "") == name
      ) (throw "no ${name} in home.packages") eval.config.home.packages;
    in
    "${found}/bin/${name}";
  # The script derivation itself, for package-list pins (the picker is
  # installed beside the binds, so every profile-packages list with
  # the slot on names it).
  slotScriptDrv =
    eval: name:
    lib.findFirst (
      p: (p.name or "") == name
    ) (throw "no ${name} in home.packages") eval.config.home.packages;

  # --- home-manager evaluations under test ---
  hmEmpty = evalHome { enable = true; };
  hmFull = evalHome {
    enable = true;
    package = fakePkg;
    settings = {
      layout.gap = 8;
      output.scale = 1.0;
      autostart.commands = [ "spawn waybar" ];
      # Odd keys: `/` forces TOML quoting of the key, and it is NOT a
      # valid keysym (the name is `slash`) -- deliberately so. The
      # round-trip check below proves the quoting is faithful (the key
      # arrives intact), and the live loader proof boots this exact
      # shape through the real compositor, where that one bind is
      # refused per-bind with a warning while the session starts and
      # the other binds load -- the fail-open rule, exercised live.
      binds = {
        "super+t" = "spawn foot";
        "ctrl+alt+space" = "spawn wofi --show drun";
        "super+shift+/" = "close";
      };
    };
    sessionScript = "waybar &\nexec foot\n";
  };
  hmOff = evalHome { enable = false; };
  hmNoPortals = evalHome {
    enable = true;
    portals.enable = false;
  };
  hmRelocated = evalHome {
    enable = true;
    # A different directory than the default `scoot/`, so the script
    # pairing below proves the script follows the config rather than
    # staying at the default path.
    configFile = "myscoot/custom.toml";
    settings.layout.gap = 4;
    sessionScript = "waybar &\nexec foot\n";
  };

  # --- NixOS evaluations under test ---
  osBin = evalNixos {
    enable = true;
    package = fakePkg;
  };
  osSession = evalNixos {
    enable = true;
    package = fakePkg;
    session.enable = true;
  };
  # `session.command` as the common `-- COMMAND` append (e.g. the
  # home-manager module's `sessionScript` output).
  osSessionCmd = evalNixos {
    enable = true;
    package = fakePkg;
    session.enable = true;
    session.command = "${fakePkg}/bin/scoot --tty -- ${fakePkg}/bin/my-shell";
  };
  # `session.command` as the gh-#171 acceptance shape: a wrapper script
  # path replacing the whole Exec line (it launches scoot itself, plus
  # stderr to a log) -- what a plain `--` append cannot express.
  sessionWrapper = pkgs.writeShellScriptBin "scoot-session" ''
    exec ${fakePkg}/bin/scoot --tty -- noctalia-shell 2>/tmp/scoot-session.log
  '';
  osSessionWrapper = evalNixos {
    enable = true;
    package = fakePkg;
    session.enable = true;
    session.command = "${sessionWrapper}/bin/scoot-session";
  };
  # Quoting through the desktop file: the command is rendered verbatim
  # (spaces, quotes, pipes and redirection intact), so what the user
  # wrote is what the greeter launches.
  trickyCmd = "${fakePkg}/bin/scoot --tty -- sh -c 'exec foot 2>/tmp/scoot.log | cat'";
  osSessionQuoting = evalNixos {
    enable = true;
    package = fakePkg;
    session.enable = true;
    session.command = trickyCmd;
  };
  # A command with the entry off installs no entry (the option is inert
  # without `session.enable`).
  osCmdNoSession = evalNixos {
    enable = true;
    package = fakePkg;
    session.command = "${fakePkg}/bin/scoot --tty -- ${fakePkg}/bin/my-shell";
  };
  osOff = evalNixos { enable = false; };

  # --- greeter evaluations under test (Linux only: a system-level
  # display-manager wiring with no meaning on Darwin) ---
  #
  # No explicit regreet import here: `nix/modules/nixos.nix` imports
  # nixpkgs' own `services/display-managers/regreet.nix` itself (see its
  # `imports`), so the pins below check agreement with nixpkgs' real
  # option -- not a copy of it, which is also what catches a future
  # rename the way this rev's `programs.regreet` alias would need.
  evalNixosRegreet =
    cfg: extra:
    lib.evalModules {
      modules = [
        ./modules/nixos.nix
        baseStubs
        nixosStubs
        regreetStubs
        { programs.scoot.wallpaper.package = lib.mkDefault fakeBg; }
        ({ config, ... }: { programs.scoot = cfg; } // extra)
      ];
      specialArgs = {
        pkgs = testPkgs;
        modulesPath = "${testPkgs.path}/nixos/modules";
      };
    };
  # What a real configuration provides too: nixpkgs' regreet module
  # refuses a missing login user at eval, so the test user exists.
  greeterUser = {
    users.users.greeter = {
      isNormalUser = true;
    };
  };
  # The greeter on: ReGreet enabled, the session entry forced on, the
  # launcher's units beside it, no backdrop.
  osGreeter = evalNixosRegreet {
    enable = true;
    package = fakePkg;
    greeter.enable = true;
  } greeterUser;
  # ...with a backdrop: ReGreet's `background.path` is the image.
  wallpaperImage = builtins.toFile "greeter-bg.png" "fake background";
  osGreeterBg = evalNixosRegreet {
    enable = true;
    package = fakePkg;
    greeter.enable = true;
    greeter.background = wallpaperImage;
  } greeterUser;
  # ...off: no ReGreet, and (no session entry either) nothing installed.
  osGreeterOff = evalNixosRegreet {
    enable = true;
    package = fakePkg;
  } greeterUser;
  # ...against GDM: refused, naming the conflict.
  osGreeterGdm = evalNixosRegreet {
    enable = true;
    package = fakePkg;
    greeter.enable = true;
  } (greeterUser // { services.displayManager.gdm.enable = true; });
  # ...against SDDM: refused the same way.
  osGreeterSddm = evalNixosRegreet {
    enable = true;
    package = fakePkg;
    greeter.enable = true;
  } (greeterUser // { services.displayManager.sddm.enable = true; });
  # ...with the session entry explicitly off: refused (a greeter with no
  # scoot to offer).
  osGreeterNoSession = evalNixosRegreet {
    enable = true;
    package = fakePkg;
    greeter.enable = true;
    session.enable = false;
  } greeterUser;
  # ...without scoot itself: refused.
  osGreeterNoEnable = evalNixosRegreet {
    package = fakePkg;
    greeter.enable = true;
  } greeterUser;
  # ...with a backdrop beside Stylix's regreet image theming: refused
  # (two owners for one backdrop). The stub declares only the one Stylix
  # leaf the assertion reads; its absence everywhere else is the
  # no-Stylix case the other evaluations prove.
  osGreeterStylix = lib.evalModules {
    modules = [
      ./modules/nixos.nix
      baseStubs
      nixosStubs
      regreetStubs
      stylixRegreetStub
      { programs.scoot.wallpaper.package = lib.mkDefault fakeBg; }
      (
        { config, ... }:
        {
          programs.scoot = {
            enable = true;
            package = fakePkg;
            greeter.enable = true;
            greeter.background = wallpaperImage;
          };
          stylix.image = styImage;
          stylix.targets.regreet.enable = true;
        }
        // greeterUser
      )
    ];
    specialArgs = {
      pkgs = pkgs;
      modulesPath = "${pkgs.path}/nixos/modules";
    };
  };
  # The ReGreet launcher (`greeter.softwareRendering`, ticket
  # `regreet-gdk-disable`). A stub `regreet` that prints what it got, so
  # the launcher is cheap to build and its runs below show the
  # environment ReGreet itself would see. `version` because nixpkgs'
  # regreet module reads the package's version.
  stubRegreet =
    pkgs.writeShellScriptBin "regreet" ''
      echo "GDK_DISABLE=''${GDK_DISABLE-<unset>} args=$*"
    ''
    // {
      version = "0.5.0";
    };
  launcherOf =
    args:
    testPkgs.callPackage ./regreet-launcher.nix (
      {
        regreet = stubRegreet;
      }
      // args
    );
  # The greeter command's last word: what cage execs.
  greeterExecOf =
    eval:
    lib.last (
      lib.splitString " " (
        builtins.unsafeDiscardStringContext eval.config.services.greetd.settings.default_session.command
      )
    );
  # ...and everything before it.
  greeterPrefixOf =
    eval:
    lib.init (
      lib.splitString " " (
        builtins.unsafeDiscardStringContext eval.config.services.greetd.settings.default_session.command
      )
    );
  greeterStub = greeterUser // {
    services.displayManager.regreet.package = stubRegreet;
  };
  osGreeterSwAuto = evalNixosRegreet {
    enable = true;
    package = fakePkg;
    greeter.enable = true;
  } greeterStub;
  osGreeterSwOn = evalNixosRegreet {
    enable = true;
    package = fakePkg;
    greeter.enable = true;
    greeter.softwareRendering = "on";
  } greeterStub;
  osGreeterSwOff = evalNixosRegreet {
    enable = true;
    package = fakePkg;
    greeter.enable = true;
    greeter.softwareRendering = "off";
  } greeterStub;
  # ...the user's own greetd command wins over the launcher's.
  osGreeterSwCommand = evalNixosRegreet {
    enable = true;
    package = fakePkg;
    greeter.enable = true;
  } (greeterStub // { services.greetd.settings.default_session.command = "my-greeter"; });
  # ...with the user's own `cageArgs`: kept verbatim (a plain assignment
  # beats the one-screen `mkDefault` below, which in turn beats nixpkgs'
  # option default).
  osGreeterCageOverride = evalNixosRegreet {
    enable = true;
    package = fakePkg;
    greeter.enable = true;
  } (greeterUser // { services.displayManager.regreet.cageArgs = [ "-s" ]; });
  # ...with the user's own `KillUserProcesses`: kept verbatim (a plain
  # assignment beats the greeter's `mkDefault`, so a user who manages
  # logind themselves still evaluates with their value standing).
  osGreeterLogindOverride = evalNixosRegreet {
    enable = true;
    package = fakePkg;
    greeter.enable = true;
  } (greeterUser // { services.logind.settings.Login.KillUserProcesses = false; });
  # ...with the user's own `KillOnlyUsers`: it replaces the greeter's
  # list, it does not merge with it (plain beats `mkDefault` before any
  # concatenation runs), so a list without `"greeter"` opts the greeter
  # back out of the cleanup.
  osGreeterKillOnlyUsersOverride = evalNixosRegreet {
    enable = true;
    package = fakePkg;
    greeter.enable = true;
  } (greeterUser // { services.logind.settings.Login.KillOnlyUsers = [ "alice" ]; });

  # --- desktop profile (`programs.scoot.desktop`) evaluations under test ---
  #
  # The profile on its own (no scootbar module imported): the bar halves
  # stay empty (the profile never sets across the module boundary --
  # `home.nix` leaves `programs.scootbar` alone and `scootbar.nix` reads
  # the profile through `or {}`, defaulting absent), which is also
  # what proves the profile never requires the bar module.
  hmDesk = evalHome {
    enable = true;
    package = fakePkg;
    wallpaper.package = fakeBg;
    desktop.enable = true;
  };
  # One per look: the example palette as `[appearance]` plus, where the
  # look ships an in-repo wallpaper, its image and mode (which is what
  # installs scootbg for it); all five looks ship one now.
  hmDeskLookMusic = evalHome {
    enable = true;
    package = fakePkg;
    wallpaper.package = fakeBg;
    desktop.enable = true;
    look = "linen";
  };
  hmDeskLookBurst = evalHome {
    enable = true;
    package = fakePkg;
    wallpaper.package = fakeBg;
    desktop.enable = true;
    look = "afterglow";
  };
  # --- the look catalog (`programs.scoot.looks`, `programs.scoot.look`) ---
  #
  # A custom look beside shipped ones: the manifest name (not the store
  # basename) is the catalog name, and first wins — so a path entry for
  # linen beside the shipped `"linen"` keeps the shipped one.
  hmLookCustom = evalHome {
    enable = true;
    package = fakePkg;
    wallpaper.package = fakeBg;
    desktop.enable = true;
    looks = [
      "afterglow"
      ./test-looks/my-green
      ../looks/linen
      "linen"
    ];
    look = "my-green";
  };
  # ...an explicit look beats the profile default (priority 100 over
  # the profile's 1200)...
  hmLookExplicit = evalHome {
    enable = true;
    package = fakePkg;
    wallpaper.package = fakeBg;
    desktop.enable = true;
    look = "linen";
  };
  # ...and the profile alone resolves to afterglow (1200 over the
  # option's own null at 1500).
  hmLookDefault = evalHome {
    enable = true;
    package = fakePkg;
    wallpaper.package = fakeBg;
    desktop.enable = true;
  };
  # ...while no render binary means no catalog at all (files-only
  # setups manage no looks): no sources, no renders, no declared
  # default, no activation step.
  hmLookNoPackage = evalHome {
    enable = true;
    package = fakePkg;
    wallpaper.package = fakeBg;
    desktop.enable = true;
    lookPackage = null;
    look = "linen";
  };
  # ...and no scoot binary means the activation degrades to a PATH
  # lookup (a files-only setup whose `scoot` comes from elsewhere):
  # the catalog still installs, and the switch never fails over a
  # binary home-manager does not manage.
  hmLookFilesOnly = evalHome {
    enable = true;
    package = null;
    wallpaper.package = fakeBg;
    desktop.enable = true;
    look = "linen";
  };
  # ...an unknown declared default fails, naming the catalog...
  hmLookUnknown = evalHome {
    enable = true;
    package = fakePkg;
    wallpaper.package = fakeBg;
    desktop.enable = true;
    look = "nosuchlook";
  };
  # ...and a look without the profile is refused.
  hmLookNoEnable = evalHome {
    enable = true;
    package = fakePkg;
    wallpaper.package = fakeBg;
    look = "linen";
  };
  # ...with both runtime-relevant theme targets off: the opt-outs are
  # recorded for the managed sync beside the declared default (in
  # list order, one name per line).
  hmLookTargetsOff = evalHome {
    enable = true;
    package = fakePkg;
    wallpaper.package = fakeBg;
    desktop.enable = true;
    look = "linen";
    desktop.theme.targets.cursor.enable = false;
    desktop.theme.targets.fonts.enable = false;
  };
  # ...with Nix-declared user targets: one from a template file, one
  # from inline text with a reload (an argv carrying a space and a
  # quote, proving the TOML encoding, not a shell, carries it). Needs
  # no catalog and no profile: targets work with `enable` alone.
  hmUserTargets = evalHome {
    enable = true;
    package = fakePkg;
    lookTargets = {
      kitty-colors = {
        template = ../docs/examples/look-targets/kitty-colors/colors.tmpl;
        output = "kitty/colors.conf";
        reload.argv = [
          "kitty"
          "@"
          "set-colors"
          "--all"
        ];
        reload.timeout_secs = 10;
      };
      ghostty-theme = {
        template = "background {{ palette.background }}\nforeground {{ palette.foreground }}\n";
        output = "ghostty/theme";
      };
      quoting = {
        template = "x {{ palette.background }}\n";
        output = "quoting/out.conf";
        reload.argv = [
          "my reload"
          "--name=\"quoted\""
        ];
      };
      # A store path as a string (not a path value) reads back as its
      # content, so it behaves like the file it names.
      tofile-theme = {
        template = builtins.toFile "colors.tmpl" "background {{ palette.background }}\n";
        output = "tofile/colors.conf";
      };
    };
  };
  # ...with a target writing outside the grammar: the evaluation fails
  # naming the entry (an absolute path here; `..`, hidden segments,
  # backslashes, non-ASCII and control characters fail the same way).
  hmUserTargetsBadOutput = evalHome {
    enable = true;
    package = fakePkg;
    lookTargets.bad = {
      template = "x\n";
      output = "/etc/kitty/colors.conf";
    };
  };
  hmUserTargetsBadOutputRefused = builtins.tryEval (
    hmUserTargetsBadOutput.config.xdg.configFile."scoot/look-targets/bad".source
  );
  # ...with a non-ASCII output: the evaluation fails naming the entry.
  hmUserTargetsBadUnicode = evalHome {
    enable = true;
    package = fakePkg;
    lookTargets.bad = {
      template = "x\n";
      output = "café/colors.conf";
    };
  };
  hmUserTargetsBadUnicodeRefused = builtins.tryEval (
    hmUserTargetsBadUnicode.config.xdg.configFile."scoot/look-targets/bad".source
  );
  # ...with a target name outside the grammar: the evaluation fails
  # naming it.
  hmUserTargetsBadName = evalHome {
    enable = true;
    package = fakePkg;
    lookTargets."Bad_Name" = {
      template = "x\n";
      output = "bad/out.conf";
    };
  };
  hmUserTargetsBadNameRefused = builtins.tryEval (
    hmUserTargetsBadName.config.xdg.configFile."scoot/look-targets/Bad_Name".source
  );
  # The NixOS-module-only catalog: the same entries as a system
  # package, the declared default in `/etc/scoot/look-default`.
  osLookCatalog = evalNixos {
    enable = true;
    package = fakePkg;
    desktop.enable = true;
    look = "linen";
  };
  # ...with both runtime-relevant theme targets off: the opt-outs are
  # recorded for the login-time sync beside the declared default.
  osLookTargetsOff = evalNixos {
    enable = true;
    package = fakePkg;
    desktop.enable = true;
    look = "linen";
    desktop.theme.targets.cursor.enable = false;
    desktop.theme.targets.fonts.enable = false;
  };
  # ...and with the metric-compatible families cleared: the look's own
  # faces stay, the two extra packages go.
  osLookNoCompat = evalNixos {
    enable = true;
    package = fakePkg;
    desktop.enable = true;
    look = "linen";
    desktop.theme.fonts.compatPackages = [ ];
  };
  # Explicitly unthemed: `look = null` opts out of the default look
  # (no appearance, no wallpaper, every themed slot inert).
  hmDeskLookNull = evalHome {
    enable = true;
    package = fakePkg;
    wallpaper.package = fakeBg;
    desktop.enable = true;
    look = null;
  };
  # A user value beside a look wins per key; the rest stays the look's.
  hmDeskUserWins = evalHome {
    enable = true;
    package = fakePkg;
    wallpaper.package = fakeBg;
    desktop.enable = true;
    look = "linen";
    settings.appearance.background_color = "#123456";
    settings.wallpaper.image = "/user/wall.png";
    settings.wallpaper.mode = "center";
  };
  # Stylix beside the profile, no explicit look: the synthesized
  # `stylix` default (one rung above the profile) wins, with no
  # priority clash.
  hmDeskStylix = evalHomeStylix { } {
    enable = true;
    package = fakePkg;
    wallpaper.package = fakeBg;
    desktop.enable = true;
  };
  # Stylix with an explicit look: the user's look wins over the
  # synthesized default (the profile's own default loses the same
  # way).
  hmDeskStylixExplicit = evalHomeStylix { } {
    enable = true;
    package = fakePkg;
    wallpaper.package = fakeBg;
    desktop.enable = true;
    look = "linen";
  };
  # The `[xwayland]` knob: on means on, off means absent.
  hmDeskXwayland = evalHome {
    enable = true;
    desktop.enable = true;
    desktop.xwayland.enable = true;
  };
  # A future slot enabled today: accepted and inert (assertions hold,
  # nothing installed beyond the profile's own -- auth, whose child
  # wires nothing yet).
  hmDeskSlotOn = evalHome {
    enable = true;
    package = fakePkg;
    wallpaper.package = fakeBg;
    desktop.enable = true;
    desktop.auth.enable = true;
  };

  # --- shared keymap (`programs.scoot.desktop.keys`) evaluations ---
  #
  # The profile alone: the keymap on -- the twelve keymap-owned
  # binds (brightness, volume, mute, media, lock) render, and every
  # slot-gated bind but the power policy's (the policy is opt-in, so
  # its switch stays unbound).
  hmKeys = evalHome {
    enable = true;
    package = fakePkg;
    wallpaper.package = fakeBg;
    desktop.enable = true;
    look = null;
  };
  # ...on the mako escape hatch: the profile with the previous daemon,
  # whose three notification binds run `makoctl` by absolute path (the
  # content pins below read from here).
  hmKeysMako = evalHome {
    enable = true;
    package = fakePkg;
    wallpaper.package = fakeBg;
    desktop.enable = true;
    look = null;
    desktop.notifications.daemon = "mako";
  };
  # ...every future slot on: all twenty-three binds render, the slot
  # scripts beside them.
  hmKeysSlots = evalHome {
    enable = true;
    package = fakePkg;
    wallpaper.package = fakeBg;
    desktop.enable = true;
    desktop.launcher.enable = true;
    desktop.clipboard.enable = true;
    desktop.notifications.enable = true;
    desktop.capture.enable = true;
  };
  # ...one bind removed: its combo stays unbound, the rest render.
  hmKeysOmit = evalHome {
    enable = true;
    package = fakePkg;
    wallpaper.package = fakeBg;
    desktop.enable = true;
    desktop.keys.binds.volumeUp.enable = false;
    desktop.keys.binds.lock.enable = false;
  };
  # ...one bind overridden: the user's own `[binds]` entry wins.
  hmKeysOverride = evalHome {
    enable = true;
    package = fakePkg;
    wallpaper.package = fakeBg;
    desktop.enable = true;
    settings.binds."XF86AudioRaiseVolume" = "spawn sh -c true";
  };
  # ...a slot bind overridden: the user's entry beats the slot's.
  hmKeysSlotOverride = evalHome {
    enable = true;
    package = fakePkg;
    wallpaper.package = fakeBg;
    desktop.enable = true;
    desktop.launcher.enable = true;
    settings.binds."super+d" = "spawn foot";
  };
  # ...the whole keymap off: no binds, no tools beyond the profile's
  # own (the idle policy's five and the notification daemon stay --
  # those are the other children).
  hmKeysOff = evalHome {
    enable = true;
    package = fakePkg;
    wallpaper.package = fakeBg;
    desktop.enable = true;
    look = null;
    desktop.keys.enable = false;
  };
  # ...keys only (policy and locker off): an empty lock action still
  # fails -- the keymap's `super+escape` bind runs it.
  hmKeysLockCmdEmpty = evalHome {
    enable = true;
    package = fakePkg;
    wallpaper.package = fakeBg;
    desktop.enable = true;
    desktop.idle.enable = false;
    desktop.idle.lock.command = "";
  };

  # --- idle policy (`programs.scoot.desktop.idle`) evaluations ---
  #
  # The profile with a look: the whole policy on (swayidle unit, audio
  # inhibitor, the default locker: scootlock).
  hmIdle = evalHome {
    enable = true;
    desktop.enable = true;
    look = "linen";
  };
  # ...with swaylock-effects chosen by hand (the escape hatch): the
  # swaylock config, themed by the look, and the swaylock locker script.
  # Every swaylock pin below reads this one or one like it.
  hmIdleSwaylock = evalHome {
    enable = true;
    desktop.enable = true;
    look = "linen";
    desktop.idle.lock.daemon = "swaylock-effects";
  };
  # ...without a look: the policy runs on the fallback leaves (navy
  # screen, white ring and text, blur and message still on -- pinned
  # by content below).
  hmIdleNoLook = evalHome {
    enable = true;
    desktop.enable = true;
    look = null;
    desktop.idle.lock.daemon = "swaylock-effects";
  };
  # ...the policy off, by its one switch: the lock and the inhibitor
  # follow it.
  hmIdleOff = evalHome {
    enable = true;
    desktop.enable = true;
    desktop.idle.enable = false;
  };
  # ...every way to set the three switches beside the profile, on both
  # sides (`null` leaves one unset), for `_idleSwitchPins`.
  idleSwitchCases = lib.cartesianProduct {
    idle = [
      null
      true
      false
    ];
    lock = [
      null
      true
      false
    ];
    inhibit = [
      null
      true
      false
    ];
  };
  idleSwitches =
    case:
    lib.optionalAttrs (case.idle != null) { enable = case.idle; }
    // lib.optionalAttrs (case.lock != null) { lock.enable = case.lock; }
    // lib.optionalAttrs (case.inhibit != null) { mediaInhibit.enable = case.inhibit; };
  # ...and every way to set what the lock key and the bar's Lock row run:
  # the policy, the lock, and the command left alone, set to something
  # else, or set by hand to the very text of the default (someone with a
  # logind listener of their own), for `_lockKeyPins`.
  lockKeyCases = lib.cartesianProduct {
    idle = [
      null
      true
      false
    ];
    lock = [
      null
      true
      false
    ];
    command = [
      null
      "my-locker --now"
      "loginctl lock-session"
      defaultLockCommand
    ];
    # Set with `mkDefault`, as another module would: it counts as set.
    weak = [
      false
      true
    ];
  };
  defaultLockCommand = "${lib.getExe' pkgs.systemd "loginctl"} lock-session";
  # ...the docs' way to keep the key locking with the policy off: scoot's
  # own `lock` runs the locker `lock.daemon` names, whichever it is.
  hmLockOffLocker =
    daemon:
    evalHomeModules
      [
        ({ config, ... }: {
          programs.scoot.settings.lock.command = lib.getExe config.programs.scoot.desktop.idle.lock.package;
        })
      ]
      {
        enable = true;
        desktop.enable = true;
        desktop.idle.enable = false;
        desktop.idle.lock.daemon = daemon;
      };
  # ...the option's own example, copied into the default setup.
  lockExample = hmIdle.options.programs.scoot.desktop.idle.lock.command.example;
  hmLockExample =
    evalHomeDesktop
      {
        enable = true;
        package = fakePkg;
        desktop.enable = true;
        desktop.idle.lock.command = lockExample;
      }
      {
        package = fakeBar;
      };
  # ...a hand-set `loginctl lock-session` with the policy off.
  hmLockOffLoginctl = evalHome {
    enable = true;
    desktop.enable = true;
    desktop.idle.enable = false;
    desktop.idle.lock.command = "loginctl lock-session";
  };
  # ...the lock off, with the key removed, and with the user's own bind.
  hmLockOffNoBind = evalHome {
    enable = true;
    desktop.enable = true;
    desktop.idle.enable = false;
    desktop.keys.binds.lock.enable = false;
  };
  hmLockOffOwnBind = evalHome {
    enable = true;
    desktop.enable = true;
    desktop.idle.enable = false;
    settings.binds."super+escape" = "spawn my-locker";
  };
  # ...scootlock named by hand (the default, spelled out): its package
  # by default (the overlay's, a stand-in here), no swaylock config, a
  # locker script that backgrounds it and waits on its ready pipe.
  hmIdleScootlock = evalHome {
    enable = true;
    package = fakePkg;
    desktop.enable = true;
    look = "linen";
    desktop.idle.lock.daemon = "scootlock";
  };
  # ...with swaylock settings left behind: a warning, not a silent drop.
  hmIdleScootlockSettings = evalHome {
    enable = true;
    package = fakePkg;
    desktop.enable = true;
    look = "linen";
    desktop.idle.lock.daemon = "scootlock";
    desktop.idle.lock.settings.color = "000000";
  };
  # ...a swaylock package set by hand with the daemon left at its
  # default (the right pairing before scootlock became the default):
  # refused at eval, since the locker script would hand it scootlock's
  # `--ready-fd` and nothing would ever lock. Naming the daemon beside
  # it evaluates.
  hmLockPkgOnly = evalHome {
    enable = true;
    package = fakePkg;
    desktop.enable = true;
    look = "linen";
    desktop.idle.lock.package = pkgs.swaylock-effects;
  };
  hmLockPkgWithDaemon = evalHome {
    enable = true;
    package = fakePkg;
    desktop.enable = true;
    look = "linen";
    desktop.idle.lock.daemon = "swaylock-effects";
    desktop.idle.lock.package = pkgs.swaylock-effects;
  };
  # ...the lock off: dim and screens-off stay, nothing locks.
  hmLockOff = evalHome {
    enable = true;
    desktop.enable = true;
    desktop.idle.lock.enable = false;
  };
  # ...the inhibitor off: the policy without audio hold.
  hmInhibitOff = evalHome {
    enable = true;
    desktop.enable = true;
    desktop.idle.mediaInhibit.enable = false;
  };
  # ...retimed (each timeout and the dim level overridable, per the M2
  # reference they default from).
  hmIdleTimeouts = evalHome {
    enable = true;
    desktop.enable = true;
    desktop.idle.dimTimeout = 60;
    desktop.idle.dimLevel = 20;
    desktop.idle.lockTimeout = 90;
    desktop.idle.offTimeout = 120;
  };
  # ...with steps disabled (0 omits that timeout's line).
  hmIdleZero = evalHome {
    enable = true;
    desktop.enable = true;
    desktop.idle.dimTimeout = 0;
    desktop.idle.offTimeout = 0;
  };
  # ...with the lock action overridden (what a future `desktop-keys`
  # bind runs).
  hmLockCmd = evalHome {
    enable = true;
    desktop.enable = true;
    desktop.idle.lock.command = "loginctl lock-session";
  };
  # ...with a lock action only a shell runs as written: quoted spaces,
  # an escaped quote and `&&`. A stand-in that writes what it got to a
  # file; the build below runs it from each of the three places. With the
  # newline a Nix ``''`` string ends in, which must not reach them.
  lockShellCommand = ''printf "<%s>" "two  spaces" "a \"b\"" > "$LOCK_OUT" && printf done >> "$LOCK_OUT"'';
  hmLockCmdShell =
    evalHomeDesktop
      {
        enable = true;
        package = fakePkg;
        desktop.enable = true;
        desktop.idle.lock.command = lockShellCommand + "\n";
      }
      {
        package = fakeBar;
      };
  lockShellPaths = pkgs.writeText "lock-paths.json" (
    builtins.toJSON {
      key = hmLockCmdShell.config.programs.scoot.settings.binds."super+escape";
      menu = hmLockCmdShell.config.programs.scootbar.settings.power.lock-command;
      swayidle = hmLockCmdShell.config.xdg.configFile."swayidle/config".source;
    }
  );
  # The script the `super+escape` bind runs for `command`.
  lockBind =
    command:
    "spawn ${pkgs.writeShellScriptBin "scoot-lock" ''
      exec ${pkgs.runtimeShell} -c ${lib.escapeShellArg command}
    ''}/bin/scoot-lock";
  # ...and where nothing of the profile's answers it: one line first, which
  # scoot logs.
  unansweredLine = "scoot-lock: nothing in the desktop profile answers \"loginctl lock-session\" while its locker is off, so this locks only if a listener of your own does. To use scoot's own lock, remove programs.scoot.desktop.idle.lock.command; to use the profile's locker, turn idle.enable and idle.lock.enable on.";
  lockBindUnanswered =
    command:
    "spawn ${pkgs.writeShellScriptBin "scoot-lock" ''
      echo ${lib.escapeShellArg unansweredLine} >&2
      exec ${pkgs.runtimeShell} -c ${lib.escapeShellArg command}
    ''}/bin/scoot-lock";
  lockLoginctlPaths = pkgs.writeText "lock-loginctl-paths.json" (
    builtins.toJSON {
      off = hmLockOffLoginctl.config.programs.scoot.settings.binds."super+escape";
      on = hmLockCmd.config.programs.scoot.settings.binds."super+escape";
      line = unansweredLine;
    }
  );
  # ...with an empty lock action, and a quote-carrying one (each
  # refused at eval: the action renders inside single quotes on the
  # swayidle timeout line).
  hmLockCmdEmpty = evalHome {
    enable = true;
    desktop.enable = true;
    desktop.idle.lock.command = "";
  };
  hmLockCmdQuote = evalHome {
    enable = true;
    desktop.enable = true;
    desktop.idle.lock.command = "loginctl lock-session'; reboot";
  };
  # ...with newlines: the one a Nix ``''`` string ends in is dropped, any
  # other is refused (swayidle reads its config by line, and exits on the
  # quote left open).
  hmLockCmdTrailing = evalHome {
    enable = true;
    desktop.enable = true;
    desktop.idle.lock.command = ''
      loginctl lock-session
    '';
  };
  hmLockCmdNewlines = map (
    command:
    evalHome {
      enable = true;
      desktop.enable = true;
      desktop.idle.lock.command = command;
    }
  ) lockNewlineCommands;
  lockNewlineCommands = [
    "one\ntwo"
    "\none"
    "one\n\n"
    "one\ntwo\n"
  ];
  # ...with the dim step off and an out-of-range level (unread, so no
  # refusal: the range applies only while the step is on).
  hmIdleZeroBadLevel = evalHome {
    enable = true;
    desktop.enable = true;
    desktop.idle.dimTimeout = 0;
    desktop.idle.dimLevel = 0;
  };
  # ...with locker settings (a color winning per key, plus a bare
  # flag).
  hmLockSettings = evalHome {
    enable = true;
    desktop.enable = true;
    look = "linen";
    desktop.idle.lock.daemon = "swaylock-effects";
    desktop.idle.lock.settings = {
      ring-color = "#123456";
      show-failed-attempts = "";
    };
  };
  # ...pointing the locker at an image of its own (the live pictures
  # stand down: a hand-pointed image wins).
  hmLockOwnImage = evalHome {
    enable = true;
    desktop.enable = true;
    look = "linen";
    desktop.idle.lock.daemon = "swaylock-effects";
    desktop.idle.lock.settings.image = "/home/me/lock.png";
  };
  # ...opted out of locker theming (the look leaves the locker alone,
  # the settings still apply).
  hmThemeTargetOff = evalHome {
    enable = true;
    desktop.enable = true;
    look = "linen";
    desktop.idle.lock.daemon = "swaylock-effects";
    desktop.theme.targets.lock.enable = false;
    desktop.idle.lock.settings = {
      ring-color = "#123456";
    };
  };
  # ...standalone (no profile): the policy runs, unthemed.
  hmIdleStandalone = evalHome {
    enable = true;
    desktop.idle.enable = true;
  };
  # Refusals: the lock without the policy, and the inhibitor without it
  # (each pinned by message in `_idlePins`).
  hmLockNoIdle = evalHome {
    enable = true;
    desktop.idle.lock.enable = true;
  };
  hmInhibitNoIdle = evalHome {
    enable = true;
    desktop.idle.mediaInhibit.enable = true;
  };
  # ...the policy with no swayidle to run it.
  hmIdleNoPkg = evalHome {
    enable = true;
    desktop.idle.enable = true;
    desktop.idle.package = null;
  };
  # ...a dim level outside 1..100, and a negative timeout.
  hmIdleBadLevel = evalHome {
    enable = true;
    desktop.idle.enable = true;
    desktop.idle.dimLevel = 0;
  };
  hmIdleNeg = evalHome {
    enable = true;
    desktop.idle.enable = true;
    desktop.idle.lockTimeout = -1;
  };

  # --- notification daemon (`programs.scoot.desktop.notifications`) evaluations ---
  #
  # The profile with a look: the slot on under the default daemon
  # (scootnotify: no mako unit, no feed script, no mako config -- the
  # daemon's own unit comes from `programs.scootnotify` beside this --
  # with the binds and the bar click on `scootnotify msg`).
  hmNotif = evalHome {
    enable = true;
    desktop.enable = true;
    look = "linen";
  };
  # ...spelled out (`desktop.notifications.daemon = "scootnotify"`,
  # linen, like `hmNotif`): the default renders byte-identical to
  # the explicit switch -- the equality pins below read from here.
  hmNotifScoot = evalHome {
    enable = true;
    desktop.enable = true;
    look = "linen";
    desktop.notifications.daemon = "scootnotify";
  };
  # ...on the mako escape hatch (linen, like `hmNotif`): the
  # mako unit, feed unit and config the content checks read,
  # byte-identical to the pre-flip default.
  hmNotifMako = evalHome {
    enable = true;
    desktop.enable = true;
    look = "linen";
    desktop.notifications.daemon = "mako";
  };
  # ...without a look, on the mako escape hatch: the daemon runs
  # unthemed (mako's own colors, the DND behavior still on -- pinned
  # by content below).
  hmNotifNoLook = evalHome {
    enable = true;
    desktop.enable = true;
    look = null;
    desktop.notifications.daemon = "mako";
  };
  # ...the daemon off (the profile turns it on, like the idle policy;
  # each switch back off disables just its half).
  hmNotifOff = evalHome {
    enable = true;
    desktop.enable = true;
    desktop.notifications.enable = false;
  };
  # ...standalone (no profile): the slot on under the default daemon
  # (no units from this file alone: the daemon's own unit comes from
  # `programs.scootnotify` beside this).
  hmNotifStandalone = evalHome {
    enable = true;
    desktop.notifications.enable = true;
  };
  # ...with settings (a global winning per key -- including the layer
  # default -- plus a new key, verbatim).
  hmNotifSettings = evalHome {
    enable = true;
    desktop.enable = true;
    look = "linen";
    desktop.notifications.daemon = "mako";
    desktop.notifications.settings = {
      anchor = "bottom-right";
      layer = "top";
      background-color = "#123456";
    };
  };
  # ...opted out of daemon theming (the look leaves mako alone, the
  # settings still apply).
  hmNotifTargetOff = evalHome {
    enable = true;
    desktop.enable = true;
    look = "linen";
    desktop.notifications.daemon = "mako";
    desktop.theme.targets.notifications.enable = false;
    desktop.notifications.settings = {
      border-color = "#123456";
    };
  };
  # Refusals: the daemon with no scootnotify to run it (pinned by message in
  # `_notifPins`)...
  hmNotifNoPkg = evalHome {
    enable = true;
    desktop.notifications.enable = true;
    desktop.notifications.package = null;
  };
  # ...and an unknown daemon, which is an option type error (the
  # `enum`'s own message names the valid value), caught here by
  # `tryEval`.
  hmNotifDaemonBogus =
    builtins.tryEval
      (evalHome {
        enable = true;
        desktop.notifications.enable = true;
        desktop.notifications.daemon = "bogus-daemon";
      }).config.programs.scoot.desktop.notifications.daemon;

  # ...against raw nixpkgs (no scootnotify stand-in, no overlay, no
  # wrapper): the default daemon's package is null, and the slot
  # refuses loudly instead of installing nothing silently.
  hmNotifNoOverlay = evalHomeWith ./modules/home.nix pkgs {
    enable = true;
    desktop.enable = true;
    look = null;
  };
  hmNotifScootPkg = evalHome {
    enable = true;
    desktop.enable = true;
    look = "linen";
    desktop.notifications.daemon = "scootnotify";
    desktop.notifications.package = fakeNotifyScoot;
  };
  # ...with the scootnotify module beside it (nothing explicit but the
  # package): the profile default enables the daemon at `mkDefault`,
  # the binds name it by absolute path, and its unit runs while mako's
  # half stays down. The profile already imports that module, so this
  # is a duplicate import (same file): it merges harmlessly, proving
  # users with the old explicit import keep working.
  hmNotifScootFull =
    evalHomeModules
      [
        ./modules/scootnotify-home.nix
        { programs.scootnotify.package = fakeNotifyScoot; }
      ]
      {
        enable = true;
        desktop.enable = true;
        look = "linen";
        desktop.notifications.daemon = "scootnotify";
        desktop.notifications.package = fakeNotifyScoot;
      };
  # ...the look target off (`theme.targets.notifications.enable`) with
  # the real option tree: the daemon's file gains `look = false`, where
  # the default (`hmNotifScootFull`) leaves the file empty.
  hmNotifScootLookOff =
    evalHomeModules
      [
        ./modules/scootnotify-home.nix
        { programs.scootnotify.package = fakeNotifyScoot; }
      ]
      {
        enable = true;
        desktop.enable = true;
        look = "linen";
        desktop.notifications.daemon = "scootnotify";
        desktop.notifications.package = fakeNotifyScoot;
        desktop.theme.targets.notifications.enable = false;
      };
  # ...`desktop.theme.overrides` with the real option tree: the effect
  # tokens land in the daemon's own `[effects]`, `[card]` and `[title]`
  # tables (and `[effects]` alone in the launcher's file), whatever look
  # is active; unset, the default profile's files stay empty
  # (`hmNotifScootFull` above).
  hmNotifScootOverrides =
    evalHomeModules
      [
        ./modules/scootnotify-home.nix
        ./modules/scootlaunch-home.nix
        {
          programs.scootnotify.package = fakeNotifyScoot;
          programs.scootlaunch.package = fakeLaunchScoot;
        }
      ]
      {
        enable = true;
        desktop.enable = true;
        look = "linen";
        desktop.notifications.daemon = "scootnotify";
        desktop.notifications.package = fakeNotifyScoot;
        desktop.theme.overrides = {
          effects = {
            shadow = "soft";
            motion = "spring";
          };
          card.mark = "stripe";
        };
      };
  # ...the target off without any look declared: the switch alone
  # decides (a look applied at runtime still has a layer to turn off).
  hmNotifScootLookOffNoLook =
    evalHomeModules
      [
        ./modules/scootnotify-home.nix
        { programs.scootnotify.package = fakeNotifyScoot; }
      ]
      {
        enable = true;
        desktop.enable = true;
        desktop.notifications.daemon = "scootnotify";
        desktop.notifications.package = fakeNotifyScoot;
        desktop.theme.targets.notifications.enable = false;
      };
  # ...explicitly enabling scootnotify beside the mako escape hatch:
  # refused (both daemons would fight for the bus name).
  hmNotifBoth =
    evalHomeModules
      [
        { programs.scootnotify.enable = true; }
      ]
      {
        enable = true;
        desktop.enable = true;
        look = "linen";
        desktop.notifications.daemon = "mako";
      };

  # A fake notification toolchain for the feed's behavior tests: stub
  # `makoctl`, `busctl` and `scootbar`, scripted at RUN time through
  # files under `$SCOOT_FEED_TEST_DIR`, so one HM evaluation covers
  # every scenario. `makoctl mode` prints `mode` (exit `mode-code`),
  # `makoctl list` prints `list` (exit `list-code`); `busctl` prints
  # `bus` and exits 0 (the monitor ending); `scootbar` appends its
  # argv to `calls`, prints `bar-err` to stderr and exits `bar-code`.
  # The bridge under test resolves all three by bare name through its
  # wrapper PATH, where this package's `bin` sorts first (no bar
  # module is imported beside it, so `scootbar` stays a bare name
  # too); `jq` stays the real one from the bridge's own inputs.
  feedStubs = pkgs.runCommand "feed-stubs" { } ''
    mkdir -p $out/bin
    cat > $out/bin/makoctl <<'EOF'
    #!${pkgs.runtimeShell}
    case "$1" in
      mode) cat "$SCOOT_FEED_TEST_DIR/mode"; exit "$(cat "$SCOOT_FEED_TEST_DIR/mode-code")" ;;
      list) cat "$SCOOT_FEED_TEST_DIR/list"; exit "$(cat "$SCOOT_FEED_TEST_DIR/list-code")" ;;
      *) echo "unexpected makoctl args: $*" >&2; exit 99 ;;
    esac
    EOF
    cat > $out/bin/busctl <<'EOF'
    #!${pkgs.runtimeShell}
    cat "$SCOOT_FEED_TEST_DIR/bus"
    exit 0
    EOF
    cat > $out/bin/scootbar <<'EOF'
    #!${pkgs.runtimeShell}
    printf '%s\n' "$*" >> "$SCOOT_FEED_TEST_DIR/calls"
    cat "$SCOOT_FEED_TEST_DIR/bar-err" >&2
    exit "$(cat "$SCOOT_FEED_TEST_DIR/bar-code")"
    EOF
    chmod +x $out/bin/makoctl $out/bin/busctl $out/bin/scootbar
  '';
  # The daemon on, running the stubs: the bridge below is the real
  # `scoot-notify-sync` from the module, with its wrapper PATH aimed
  # at the stubs.
  hmNotifFeedTest = evalHome {
    enable = true;
    desktop.notifications.enable = true;
    desktop.notifications.daemon = "mako";
    desktop.notifications.package = feedStubs;
  };
  # The real bridge script under test (the feed unit runs it with
  # `--watch`; the behavior tests run it bare for one sync).
  feedBridge = lib.removeSuffix " --watch" hmNotifFeedTest.config.systemd.user.services.scoot-notify-sync.Service.ExecStart;

  # ...with overridden state icons (all three custom, DND empty): the
  # icon behavior tests run this bridge beside the default one.
  hmNotifFeedIconsTest = evalHome {
    enable = true;
    desktop.notifications.enable = true;
    desktop.notifications.daemon = "mako";
    desktop.notifications.package = feedStubs;
    desktop.notifications.bar.icons = {
      idle = "✉";
      unread = "!";
      dnd = "";
    };
  };
  feedIconsBridge = lib.removeSuffix " --watch" hmNotifFeedIconsTest.config.systemd.user.services.scoot-notify-sync.Service.ExecStart;
  # The check derivation's interpreter: python3 plus fonttools (the
  # state-icon coverage check reads the font's cmap).
  checkPython = python3.withPackages (ps: [ ps.fonttools ]);

  # --- clipboard (`programs.scoot.desktop.clipboard`) evaluations ---
  #
  # The profile with a look: the whole slot on (two watcher units, the
  # tools on PATH), the picker themed by the look.
  hmClip = evalHome {
    enable = true;
    desktop.enable = true;
    look = "linen";
  };
  # ...on the fuzzel escape hatch (linen, like `hmClip`): the
  # fuzzel-shape picker the content checks read.
  hmClipFuzzel = evalHome {
    enable = true;
    desktop.enable = true;
    look = "linen";
    desktop.launcher.daemon = "fuzzel";
  };
  # ...without a look: the slot runs unthemed (the menu's own style --
  # pinned by content below).
  hmClipNoLook = evalHome {
    enable = true;
    desktop.enable = true;
    look = null;
  };
  # ...the slot off (the profile turns it on, like the idle policy;
  # each switch back off disables just its half).
  hmClipOff = evalHome {
    enable = true;
    desktop.enable = true;
    desktop.clipboard.enable = false;
  };
  # ...both the clipboard and the capture slots off: `wl-clipboard`
  # leaves entirely (each slot installs the same derivation, so one
  # slot alone keeps it).
  hmClipCaptureOff = evalHome {
    enable = true;
    desktop.enable = true;
    desktop.clipboard.enable = false;
    desktop.capture.enable = false;
  };
  # ...standalone (no profile): the slot runs, unthemed.
  hmClipStandalone = evalHome {
    enable = true;
    desktop.clipboard.enable = true;
  };
  # ...with history bounds (a longer tail in a moved db -- an
  # absolute path without shell specials, the only shape that passes
  # eval: the store, the picker and the lock wipe must all name the
  # same file).
  hmClipBounds = evalHome {
    enable = true;
    desktop.enable = true;
    look = "linen";
    desktop.clipboard.maxItems = 250;
    desktop.clipboard.dbPath = "/home/scoot-test/.cache/cliphist-test/db";
  };
  # ...opted out of picker theming (the look leaves the menu alone).
  hmClipTargetOff = evalHome {
    enable = true;
    desktop.enable = true;
    look = "linen";
    desktop.theme.targets.clipboard.enable = false;
  };
  # ...in afterglow (whose bar palette has no `hover`: the match
  # highlight falls back to the accent -- pinned by content below).
  hmClipLookBurst = evalHome {
    enable = true;
    desktop.enable = true;
    look = "afterglow";
    desktop.launcher.daemon = "fuzzel";
  };
  # Refusals: the slot with each tool missing (pinned by message in
  # `_clipPins`)...
  hmClipNoManager = evalHome {
    enable = true;
    desktop.clipboard.enable = true;
    desktop.clipboard.managerPackage = null;
  };
  hmClipNoTools = evalHome {
    enable = true;
    desktop.clipboard.enable = true;
    desktop.clipboard.wlClipboardPackage = null;
  };
  hmClipNoMenu = evalHome {
    enable = true;
    desktop.clipboard.enable = true;
    desktop.clipboard.menuPackage = null;
  };
  # ...a history of nothing, and a db path in each refused shape (a
  # `~` path would expand on the lock line but stay literal in the
  # scripts, a relative path resolves against three different CWDs, and
  # a space, quote, `$`, backtick or `;` splits or breaks out of the
  # lock line's quoting -- each pinned by message in `_clipPins`).
  hmClipBadMax = evalHome {
    enable = true;
    desktop.clipboard.enable = true;
    desktop.clipboard.maxItems = 0;
  };
  hmClipBadDbTilde = evalHome {
    enable = true;
    desktop.clipboard.enable = true;
    desktop.clipboard.dbPath = "~/.cache/cliphist/db";
  };
  hmClipBadDbRelative = evalHome {
    enable = true;
    desktop.clipboard.enable = true;
    desktop.clipboard.dbPath = ".cache/cliphist/db";
  };
  hmClipBadDbSpace = evalHome {
    enable = true;
    desktop.clipboard.enable = true;
    desktop.clipboard.dbPath = "/home/scoot-test/my clips/db";
  };
  hmClipBadDbQuote = evalHome {
    enable = true;
    desktop.clipboard.enable = true;
    desktop.clipboard.dbPath = "/home/scoot-test/cliphist'; reboot #";
  };
  hmClipBadDbNewline = evalHome {
    enable = true;
    desktop.clipboard.enable = true;
    desktop.clipboard.dbPath = "/home/scoot-test/cliphist/db\n";
  };
  hmClipBadDbDollar = evalHome {
    enable = true;
    desktop.clipboard.enable = true;
    desktop.clipboard.dbPath = "/home/scoot-test/$USER/db";
  };
  hmClipBadDbBacktick = evalHome {
    enable = true;
    desktop.clipboard.enable = true;
    desktop.clipboard.dbPath = "/home/scoot-test/`id`/db";
  };
  hmClipBadDbSemi = evalHome {
    enable = true;
    desktop.clipboard.enable = true;
    desktop.clipboard.dbPath = "/home/scoot-test/cliphist;wipe/db";
  };
  hmClipBadDbGlob = evalHome {
    enable = true;
    desktop.clipboard.enable = true;
    desktop.clipboard.dbPath = "/home/scoot-test/*/db";
  };
  hmClipBadDbPipe = evalHome {
    enable = true;
    desktop.clipboard.enable = true;
    desktop.clipboard.dbPath = "/home/scoot-test/a|b/db";
  };
  hmClipBadDbEmpty = evalHome {
    enable = true;
    desktop.clipboard.enable = true;
    desktop.clipboard.dbPath = "";
  };

  # --- desktop apps (`programs.scoot.desktop.apps`, `.automount`) evaluations ---
  #
  # The profile with a look: the terminal, both pickers and the
  # automounter on (packages on PATH, `TERMINAL`/`BROWSER` set, the
  # user dirs created, the picker scripts beside the keymap's binds,
  # the trayless unit wanted by the session scope), the file manager
  # off (optional: nothing references one), the pickers themed by
  # the look.
  hmApps = evalHome {
    enable = true;
    desktop.enable = true;
    look = "linen";
  };
  # ...on the fuzzel escape hatch (linen, like `hmApps`): the
  # fuzzel-shape pickers the content checks read.
  hmAppsFuzzel = evalHome {
    enable = true;
    desktop.enable = true;
    look = "linen";
    desktop.launcher.daemon = "fuzzel";
  };
  # ...without a look: the slots run unthemed (the menus' own style --
  # pinned by content below).
  hmAppsNoLook = evalHome {
    enable = true;
    desktop.enable = true;
    look = null;
  };
  # ...the file manager on: its package on PATH and the directory
  # association answering through it.
  hmAppsFiles = evalHome {
    enable = true;
    desktop.enable = true;
    desktop.apps.fileManager.enable = true;
  };
  # ...the default editor on (Neovim: installed, `EDITOR`/`VISUAL` set,
  # plain text answering through the terminal entry)...
  hmAppsEditorNvim = evalHome {
    enable = true;
    desktop.enable = true;
    look = "linen";
    desktop.apps.editor.default = "nvim";
  };
  # ...the default editor as Helix (`hx` on `EDITOR`, the helix package
  # installed)...
  hmAppsEditorHelix = evalHome {
    enable = true;
    desktop.enable = true;
    desktop.apps.editor.default = "helix";
  };
  # ...a user's own `EDITOR`/`VISUAL` and text association beside the
  # profile's default: each wins outright (plain priority beats the
  # profile's `mkDefault`, never a conflict or a merged list).
  hmAppsEditorUser =
    evalHomeModules
      [
        {
          home.sessionVariables.EDITOR = "user-ed";
          home.sessionVariables.VISUAL = "user-vis";
          xdg.mimeApps.enable = true;
          xdg.mimeApps.defaultApplications."text/plain" = "user-ed.desktop";
        }
      ]
      {
        enable = true;
        desktop.enable = true;
        desktop.apps.editor.default = "nvim";
      };
  # ...the terminal off: no foot, no `TERMINAL`, no user dirs (the
  # file manager stays off too, so nothing opens files).
  hmAppsTermOff = evalHome {
    enable = true;
    desktop.enable = true;
    desktop.apps.terminal.enable = false;
  };
  # ...the pickers off: no tools, no scripts, their binds unbound
  # (the keymap's own exact match in `_keysPins` pins the on shape).
  hmAppsPickersOff = evalHome {
    enable = true;
    desktop.enable = true;
    desktop.apps.network.enable = false;
    desktop.apps.bluetooth.enable = false;
  };
  # ...the automounter off: no daemon, no unit (the profile's other
  # packages only).
  hmAppsAutomountOff = evalHome {
    enable = true;
    desktop.enable = true;
    desktop.automount.enable = false;
  };
  # ...a user-set automounter package: it wins outright over the shared
  # default (vanilla udiskie here, with its keyring tests on).
  hmAppsUdiskieCustom = evalHome {
    enable = true;
    desktop.enable = true;
    desktop.automount.package = pkgs.udiskie;
  };
  # ...standalone (no profile): the terminal runs (foot on PATH,
  # `TERMINAL` set, dirs created), the pickers run unthemed, the
  # automounter runs (its unit scoped to the session target).
  hmAppsStandalone = evalHome {
    enable = true;
    desktop.apps.terminal.enable = true;
    desktop.apps.network.enable = true;
    desktop.apps.bluetooth.enable = true;
    desktop.automount.enable = true;
  };
  # ...opted out of picker theming (the look leaves the menu alone).
  hmAppsTargetOff = evalHome {
    enable = true;
    desktop.enable = true;
    look = "linen";
    desktop.theme.targets.network.enable = false;
    desktop.theme.targets.bluetooth.enable = false;
  };
  # Refusals: each tool missing (pinned by message in `_appsPins`)...
  hmAppsNoTerm = evalHome {
    enable = true;
    desktop.apps.terminal.enable = true;
    desktop.apps.terminal.package = null;
  };
  hmAppsEditorNoPkg = evalHome {
    enable = true;
    desktop.apps.editor.default = "nvim";
    desktop.apps.editor.package = null;
  };
  hmAppsNoFiles = evalHome {
    enable = true;
    desktop.apps.fileManager.enable = true;
    desktop.apps.fileManager.package = null;
  };
  hmAppsNoFilesEntry = evalHome {
    enable = true;
    desktop.apps.fileManager.enable = true;
    desktop.apps.fileManager.desktopEntry = "";
  };
  hmAppsNoNetCli = evalHome {
    enable = true;
    desktop.apps.network.enable = true;
    desktop.apps.network.cliPackage = null;
  };
  hmAppsNoNetMenu = evalHome {
    enable = true;
    desktop.apps.network.enable = true;
    desktop.apps.network.menuPackage = null;
  };
  hmAppsNoBlueCli = evalHome {
    enable = true;
    desktop.apps.bluetooth.enable = true;
    desktop.apps.bluetooth.cliPackage = null;
  };
  hmAppsNoBlueMenu = evalHome {
    enable = true;
    desktop.apps.bluetooth.enable = true;
    desktop.apps.bluetooth.menuPackage = null;
  };
  hmAppsNoAutomountPkg = evalHome {
    enable = true;
    desktop.automount.enable = true;
    desktop.automount.package = null;
  };
  # A user's own `xdg.*` values beside the profile with the file
  # manager on: each wins outright (no conflict, no merged list).
  hmAppsUserXdg =
    evalHomeModules
      [
        {
          xdg.userDirs.enable = false;
          xdg.userDirs.createDirectories = false;
          xdg.mimeApps.enable = false;
          xdg.mimeApps.defaultApplications."inode/directory" = "thunar.desktop";
          xdg.mimeApps.defaultApplications."inode/mount-point" = [
            "thunar.desktop"
            "pcmanfm.desktop"
          ];
        }
      ]
      {
        enable = true;
        desktop.enable = true;
        desktop.apps.fileManager.enable = true;
      };
  # home-manager's own `services.udiskie` on beside the profile (a stub:
  # only `enable` is read): its automounter runs, ours stays out.
  hmAppsUdiskieOwned =
    evalHomeModules
      [
        {
          options.services.udiskie.enable = lib.mkOption {
            type = lib.types.bool;
            default = false;
          };
          config.services.udiskie.enable = true;
        }
      ]
      {
        enable = true;
        desktop.enable = true;
      };

  # Fake picker toolchains for the picker behavior tests: stub
  # `nmcli`, `bluetoothctl`, `fuzzel` and `secret-tool`, scripted at
  # RUN time through files under `$SCOOT_APPS_TEST_DIR`, so one HM
  # evaluation per script covers every scenario. Every call lands in
  # `calls` as its whole argv (so a test can prove what never reached
  # an argument -- the WiFi key), and every stdin a call consumed in
  # `stdin`.
  #
  # `nmcli`: `device` from `dev` (exit `dev-code`); saved connections
  # from `connections` (`UUID:TYPE` lines) with their SSIDs from
  # `ssids` (`UUID<TAB>escaped SSID`); the cached scan from `scan`
  # (`SSID:SECURITY`, escaped); `connection up`, `connection delete`
  # and `device wifi connect` logged, the last exiting the next line
  # of `connect-codes` while it has one (one per join, for a flow
  # through two), else `connect-code`, with `connect-msg` as its
  # failure -- and on a failed `--ask` join leaving a stale saved
  # profile behind (`stale-uuid`), the way NetworkManager keeps the
  # profile a failed first join created (`connection delete` removes
  # it again). Every join records its session id in `join-sids`, and
  # one waits while `hold` exists (`joining` says it started), so a
  # test can signal the caller mid-join.
  # `bluetoothctl`, modelled on bluez 5.87 rather than on what the
  # script hopes: with `--timeout` a finished command never quits, so
  # such a call exits 0 whatever happened (`TIMED` in `misuse`), and
  # `--agent` registers nothing for a one-shot command (`AGENT` in
  # `misuse`); a `scan on` without `--timeout` would never end
  # (`UNBOUNDED` in `misuse`); no scenario resets `misuse`. stdin's
  # target lands in `stdins`. `show` from `show` (exit `show-code`),
  # hanging while `hang-show` exists; `devices [Filter]` from
  # `devices-all`/`devices-Paired`/`devices-Connected`, verbatim (a
  # scenario writes a non-discoverable device's row in bluez's bold
  # gray, `ESC[1;30mDevice MAC alias ESC[0m`, the bytes
  # `print_device` prints even into a pipe); `info MAC` from
  # `info-MAC`, else a card naming it as `devices-all` does (colors
  # dropped), else "not available" (exit 1), hanging while `hang-info`
  # exists; `scan on` printing
  # `scan-out` and appending `found` to `devices-all`; actions logged,
  # hanging while `hang-ACTION` exists, exiting `call-code` (a failure
  # printing its reason, then a colored `[CHG]` event line, as a live
  # session interleaves them).
  # `fuzzel`: a `--password` prompt prints `psk` (exit `psk-code`),
  # its prompt in `prompts` and its session id in `prompt-sids`,
  # holding open while `hold-prompt` exists (its pid in `prompt-pid`,
  # so a test can see a kill close it); a menu records stdin in
  # `menu-input` and prints the next line of `picks` while it has one
  # (one per menu, for a flow through two), else `pick` (exit
  # `pick-code`).
  # `secret-tool lookup` prints `secret` (exit `secret-code`).
  # The scripts under test resolve every tool by absolute path into
  # this package (the evaluations below point each package option at
  # the stubs).
  appsStubs = pkgs.runCommand "apps-stubs" { } ''
    mkdir -p $out/bin
    cat > $out/bin/nmcli <<'EOF'
    #!${pkgs.runtimeShell}
    d="$SCOOT_APPS_TEST_DIR"
    printf 'nmcli %s\n' "$*" >> "$d/calls"
    sid() { s=$(cat /proc/$$/stat); s=''${s##*) }; set -- $s; printf '%s\n' "$4"; }
    ask=0
    if [ "$1" = "--ask" ]; then ask=1; shift; fi
    case "$*" in
      "-t -f DEVICE,TYPE,STATE device")
        cat "$d/dev"; exit "$(cat "$d/dev-code")" ;;
      "-t -f UUID,TYPE connection show")
        cat "$d/connections"; exit 0 ;;
      "-t -f UUID connection show")
        cut -d: -f1 "$d/connections"; exit 0 ;;
      "-t -f connection.uuid,802-11-wireless.ssid connection show "*)
        shift 5
        while [ "$#" -ge 2 ]; do
          ssid=$(awk -F'\t' -v u="$2" '$1 == u { print substr($0, index($0, "\t") + 1) }' "$d/ssids")
          printf 'connection.uuid:%s\n802-11-wireless.ssid:%s\n\n' "$2" "$ssid"
          shift 2
        done
        exit 0 ;;
      "-t -f SSID,SECURITY device wifi list --rescan no")
        cat "$d/scan"; exit 0 ;;
      "connection up uuid "*)
        sid >> "$d/join-sids"
        exit 0 ;;
      "connection delete uuid "*)
        grep -v "^$4:" "$d/connections" > "$d/connections.new" || true
        mv "$d/connections.new" "$d/connections"
        exit 0 ;;
      "device wifi connect "*)
        sid >> "$d/join-sids"
        if [ "$ask" = 1 ]; then cat >> "$d/stdin"; fi
        if [ -e "$d/hold" ]; then
          : > "$d/joining"
          n=0
          while [ -e "$d/hold" ] && [ "$n" -lt 400 ]; do sleep 0.05; n=$((n + 1)); done
        fi
        if [ -s "$d/connect-codes" ]; then
          code=$(head -n 1 "$d/connect-codes"); sed -i 1d "$d/connect-codes"
        else
          code=$(cat "$d/connect-code")
        fi
        if [ "$code" != 0 ]; then
          if [ "$ask" = 1 ] && [ -s "$d/reuse-uuid" ]; then
            printf '%s\t%s\n' "$(cat "$d/reuse-uuid")" "$4" >> "$d/ssids"
          elif [ "$ask" = 1 ]; then
            printf 'stale-uuid:802-11-wireless\n' >> "$d/connections"
            printf 'stale-uuid\t%s\n' "$4" >> "$d/ssids"
          fi
          cat "$d/connect-msg"
        fi
        exit "$code" ;;
      *) echo "unexpected nmcli args: $*" >&2; exit 99 ;;
    esac
    EOF
    cat > $out/bin/bluetoothctl <<'EOF'
    #!${pkgs.runtimeShell}
    d="$SCOOT_APPS_TEST_DIR"
    timed=""; agent=""
    while :; do
      case "$1" in
        --timeout) timed=$2; shift 2 ;;
        --agent) agent=$2; shift 2 ;;
        *) break ;;
      esac
    done
    printf '%s %s\n' "$1" "$(readlink /proc/$$/fd/0)" >> "$d/stdins"
    [ -z "$agent" ] || printf 'AGENT %s %s\n' "$agent" "$*" >> "$d/misuse"
    if [ "$1" = scan ]; then
      printf 'bluetoothctl scan %s timeout=%s\n' "$2" "''${timed:-none}" >> "$d/calls"
      [ -n "$timed" ] || printf 'UNBOUNDED %s\n' "$*" >> "$d/misuse"
      cat "$d/scan-out"
      cat "$d/found" >> "$d/devices-all"
      exit 0
    fi
    [ -z "$timed" ] || printf 'TIMED %s\n' "$*" >> "$d/misuse"
    status() { if [ -n "$timed" ]; then exit 0; else exit "$1"; fi; }
    case "$1" in
      show)
        [ ! -e "$d/hang-show" ] || exec sleep 30
        cat "$d/show"; status "$(cat "$d/show-code")" ;;
      devices) cat "$d/devices-''${2:-all}"; status 0 ;;
      info)
        [ ! -e "$d/hang-info" ] || exec sleep 30
        if [ -e "$d/info-$2" ]; then cat "$d/info-$2"; status 0; fi
        name=$(awk -v m="$2" '{ gsub(/\033\[[0-9;]*m/, "") } $2 == m { sub(/^Device [^ ]+ ?/, ""); print; exit }' "$d/devices-all")
        if [ -n "$name" ]; then printf 'Device %s\n\tName: %s\n\tAlias: %s\n' "$2" "$name" "$name"; status 0; fi
        echo "Device $2 not available"; status 1 ;;
      connect|disconnect|power|pair|trust)
        printf 'bluetoothctl %s\n' "$*" >> "$d/calls"
        [ ! -e "$d/hang-$1" ] || exec sleep 30
        code=$(cat "$d/call-code")
        if [ "$code" != 0 ]; then
          echo "Failed to $1: org.bluez.Error.AuthenticationFailed"
          printf '\033[0;93m[CHG]\033[0m Controller AA:BB:CC:DD:EE:FF UUIDs: 0000110e\n'
        fi
        status "$code" ;;
      *) echo "unexpected bluetoothctl args: $*" >&2; exit 99 ;;
    esac
    EOF
    cat > $out/bin/fuzzel <<'EOF'
    #!${pkgs.runtimeShell}
    d="$SCOOT_APPS_TEST_DIR"
    case "$*" in
      *--password*)
        for a in "$@"; do case "$a" in --prompt-only=*) printf '%s\n' "''${a#--prompt-only=}" >> "$d/prompts" ;; esac; done
        s=$(cat /proc/$$/stat); s=''${s##*) }; set -- $s; printf '%s\n' "$4" >> "$d/prompt-sids"
        if [ -e "$d/hold-prompt" ]; then
          printf '%s\n' "$$" > "$d/prompt-pid"
          n=0
          while [ -e "$d/hold-prompt" ] && [ "$n" -lt 400 ]; do sleep 0.05; n=$((n + 1)); done
        fi
        cat "$d/psk"; exit "$(cat "$d/psk-code")" ;;
    esac
    cat > "$d/menu-input"
    printf '%s\n' "$*" >> "$d/menu-argv"
    if [ -s "$d/picks" ]; then
      head -n 1 "$d/picks"; sed -i 1d "$d/picks"; exit 0
    fi
    cat "$d/pick"; exit "$(cat "$d/pick-code")"
    EOF
    cat > $out/bin/secret-tool <<'EOF'
    #!${pkgs.runtimeShell}
    case "$1" in
      lookup) cat "$SCOOT_APPS_TEST_DIR/secret"; exit "$(cat "$SCOOT_APPS_TEST_DIR/secret-code")" ;;
      *) echo "unexpected secret-tool args: $*" >&2; exit 99 ;;
    esac
    EOF
    chmod +x $out/bin/nmcli $out/bin/bluetoothctl $out/bin/fuzzel $out/bin/secret-tool
  '';
  # The slots on, running the stubs: every package option points at
  # them, so the pickers under test resolve all their tools by
  # absolute path into this package (no look: unthemed, for exact
  # matching below; no audio slot, so no audio row).
  hmAppsNetTest = evalHome {
    enable = true;
    desktop.apps.network.enable = true;
    desktop.apps.network.cliPackage = appsStubs;
    desktop.apps.network.menuPackage = appsStubs;
    desktop.secrets.clientPackage = appsStubs;
  };
  hmAppsBlueTest = evalHome {
    enable = true;
    desktop.apps.bluetooth.enable = true;
    desktop.apps.bluetooth.cliPackage = appsStubs;
    desktop.apps.bluetooth.menuPackage = appsStubs;
  };
  # ...the network slot on, running the stubs, themed by the look: the
  # eval-time flags land beside the stub tools, so a live look proves
  # its own precedence over them at launch.
  hmAppsNetStubThemed = evalHome {
    enable = true;
    look = "linen";
    desktop.launcher.daemon = "fuzzel";
    desktop.apps.network.enable = true;
    desktop.apps.network.cliPackage = appsStubs;
    desktop.apps.network.menuPackage = appsStubs;
    desktop.secrets.clientPackage = appsStubs;
  };
  appsNetPick = slotScriptBin hmAppsNetTest "scoot-network-pick";
  appsBluePick = slotScriptBin hmAppsBlueTest "scoot-bluetooth-pick";
  appsNetPickStubThemed = slotScriptBin hmAppsNetStubThemed "scoot-network-pick";
  # The automounter's command line, for udiskie's own device matcher in
  # the content checks below (`nix/apps-udiskie-rules.py`).
  appsUdiskieExec = hmApps.config.systemd.user.services.scoot-automount.Service.ExecStart;
  # The desktop profile's udiskie default, shared with both modules
  # (`nix/lib/udiskie-default.nix`): udiskie with its
  # kernel-keyring tests off (`test_keyutils`, `test_cache` need a
  # working keyring and fail without one: Docker's default seccomp
  # refuses `keyctl(2)` with EPERM). The module pins below
  # compare against this, not vanilla `pkgs.udiskie`.
  defaultUdiskie = import ./lib/udiskie-default.nix { pkgs = testPkgs; };
  # udiskie's modules for the matcher run, built without its own test
  # phase: the shared default above still runs the rest of the suite,
  # which the matcher run does not need (this repo only reads the
  # modules).
  appsUdiskieModules = defaultUdiskie.overridePythonAttrs (_: {
    doCheck = false;
  });
  # The interpreter udiskie runs on, with what its matcher imports
  # (PyGObject for `udiskie.async_`, PyYAML for its config reader), and
  # udiskie's own modules on the path.
  appsUdiskiePython = python3.withPackages (ps: [
    ps.pygobject3
    ps.pyyaml
  ]);
  # The themed pickers (linen roles as fuzzel CLI colors, opaque
  # -- pinned by content below, from the escape-hatch evaluation).
  appsNetPickThemed = slotScriptBin hmAppsFuzzel "scoot-network-pick";
  appsBluePickThemed = slotScriptBin hmAppsFuzzel "scoot-bluetooth-pick";
  appsNetPickNoLook = slotScriptBin hmAppsNoLook "scoot-network-pick";
  appsBluePickTargetOff = slotScriptBin hmAppsTargetOff "scoot-bluetooth-pick";

  # A fake clipboard toolchain for the store-entry and picker behavior
  # tests: stub `cliphist`, `wl-copy`, `fuzzel` and `scoot`, scripted at
  # RUN time through files under `$SCOOT_CLIP_TEST_DIR`, so one HM
  # evaluation per script covers every scenario. `cliphist` appends its
  # argv plus stdin plus `CLIPBOARD_STATE` to `calls`; `list` prints
  # `list`, `decode` prints `decode-bytes` (exit `decode-code`);
  # `fuzzel` prints `pick` (exit `pick-code`); `wl-copy` copies stdin to
  # `pasted`; `scoot msg locked` prints `{"type":"locked",...}` (exit
  # `locked-code`, flag `locked-value`). The scripts under test resolve
  # every tool by absolute path into this package (the evaluations
  # below point each package option at the stubs, and the lock probe at
  # the stub `scoot` through `package`).
  clipStubs = pkgs.runCommand "clip-stubs" { } ''
    mkdir -p $out/bin
    cat > $out/bin/cliphist <<'EOF'
    #!${pkgs.runtimeShell}
    while :; do case "$1" in -db-path|-max-items) shift 2 ;; *) break ;; esac; done
    case "$1" in
      list) cat "$SCOOT_CLIP_TEST_DIR/list"; exit 0 ;;
      decode)
        printf 'decode-argv:%s\n' "$*" >> "$SCOOT_CLIP_TEST_DIR/calls"
        cat "$SCOOT_CLIP_TEST_DIR/decode-bytes"; exit "$(cat "$SCOOT_CLIP_TEST_DIR/decode-code")" ;;
      store)
        printf 'store-argv:%s state:%s\n' "$*" "$CLIPBOARD_STATE" >> "$SCOOT_CLIP_TEST_DIR/calls"
        cat >> "$SCOOT_CLIP_TEST_DIR/calls"; exit 0 ;;
      wipe) printf 'wipe\n' >> "$SCOOT_CLIP_TEST_DIR/calls"; exit 0 ;;
      *) echo "unexpected cliphist args: $*" >&2; exit 99 ;;
    esac
    EOF
    cat > $out/bin/fuzzel <<'EOF'
    #!${pkgs.runtimeShell}
    cat > "$SCOOT_CLIP_TEST_DIR/menu-input"
    cat "$SCOOT_CLIP_TEST_DIR/pick"; exit "$(cat "$SCOOT_CLIP_TEST_DIR/pick-code")"
    EOF
    cat > $out/bin/wl-copy <<'EOF'
    #!${pkgs.runtimeShell}
    cat > "$SCOOT_CLIP_TEST_DIR/pasted"
    exit 0
    EOF
    cat > $out/bin/wl-paste <<'EOF'
    #!${pkgs.runtimeShell}
    echo "unexpected wl-paste call: $*" >&2; exit 99
    EOF
    cat > $out/bin/scoot <<'EOF'
    #!${pkgs.runtimeShell}
    case "$*" in
      "msg locked") printf '{"type":"locked","locked":%s}\n' "$(cat "$SCOOT_CLIP_TEST_DIR/locked-value")"; exit "$(cat "$SCOOT_CLIP_TEST_DIR/locked-code")" ;;
      *) echo "unexpected scoot args: $*" >&2; exit 99 ;;
    esac
    EOF
    chmod +x $out/bin/cliphist $out/bin/fuzzel $out/bin/wl-copy $out/bin/wl-paste $out/bin/scoot
  '';
  # The slot on, running the stubs: the store entry below is the real
  # `scoot-clipboard-store-entry` from the module (extracted from the
  # watcher unit's `ExecStart`, whose last word is the script), and the
  # picker below is the real `scoot-clipboard-pick` from the keymap
  # (installed beside the binds, found by derivation name like the
  # capture scripts).
  hmClipStoreTest = evalHome {
    enable = true;
    package = clipStubs;
    desktop.clipboard.enable = true;
    desktop.clipboard.managerPackage = clipStubs;
    desktop.clipboard.wlClipboardPackage = clipStubs;
    desktop.clipboard.menuPackage = clipStubs;
  };
  hmClipPickTest = evalHome {
    enable = true;
    package = clipStubs;
    desktop.enable = true;
    look = "linen";
    desktop.clipboard.enable = true;
    desktop.clipboard.managerPackage = clipStubs;
    desktop.clipboard.wlClipboardPackage = clipStubs;
    desktop.clipboard.menuPackage = clipStubs;
    desktop.launcher.enable = true;
    desktop.notifications.enable = true;
    desktop.capture.enable = true;
  };
  clipEntryOf =
    eval: service:
    lib.last (lib.splitString " " eval.config.systemd.user.services.${service}.Service.ExecStart);
  clipStoreEntry = clipEntryOf hmClipStoreTest "scoot-clipboard-store";
  clipPrimaryEntry = clipEntryOf hmClipStoreTest "scoot-clipboard-primary-store";
  clipPicker = slotScriptBin hmClipPickTest "scoot-clipboard-pick";

  # --- clipboard system evaluations ---
  osClip = evalNixos {
    enable = true;
    package = fakePkg;
    desktop.enable = true;
    look = null;
  };
  osClipOff = evalNixos {
    enable = true;
    package = fakePkg;
    desktop.enable = true;
    desktop.clipboard.enable = false;
  };
  osClipNoManager = evalNixos {
    enable = true;
    package = fakePkg;
    desktop.enable = true;
    desktop.clipboard.managerPackage = null;
  };
  osClipNoTools = evalNixos {
    enable = true;
    package = fakePkg;
    desktop.enable = true;
    desktop.clipboard.wlClipboardPackage = null;
  };
  osClipNoMenu = evalNixos {
    enable = true;
    package = fakePkg;
    desktop.enable = true;
    desktop.clipboard.menuPackage = null;
  };

  # --- desktop apps system evaluations ---
  #
  # The profile: the terminal, the file manager (off -- optional),
  # both pickers' tools and the automounter installed, udisks2
  # running for the automounter, and neither NetworkManager nor the
  # Bluetooth hardware touched (no takeover: the CLIs only call).
  osApps = evalNixos {
    enable = true;
    package = fakePkg;
    desktop.enable = true;
    look = null;
  };
  osAppsFiles = evalNixos {
    enable = true;
    package = fakePkg;
    desktop.enable = true;
    desktop.apps.fileManager.enable = true;
  };
  # ...the default editor on (Neovim system-wide, `EDITOR`/`VISUAL` set).
  osAppsEditor = evalNixos {
    enable = true;
    package = fakePkg;
    desktop.enable = true;
    desktop.apps.editor.default = "nvim";
  };
  # ...a user's own `EDITOR`/`VISUAL` beside the profile's default:
  # plain priority beats the slot's `mkOverride 900`.
  osAppsEditorUser =
    evalNixosWith
      [
        ./modules/nixos.nix
        { programs.scoot.wallpaper.package = lib.mkDefault fakeBg; }
        {
          environment.variables.EDITOR = "user-ed";
          environment.variables.VISUAL = "user-vis";
        }
      ]
      testPkgs
      {
        enable = true;
        package = fakePkg;
        desktop.enable = true;
        desktop.apps.editor.default = "nvim";
      };
  # ...`programs.neovim.defaultEditor` together with the slot's default:
  # both name `nvim` at `mkOverride 900`, so the pair evaluates (the
  # stub sets what nixpkgs' own neovim module sets).
  osAppsEditorNeovim =
    evalNixosWith
      [
        ./modules/nixos.nix
        { programs.scoot.wallpaper.package = lib.mkDefault fakeBg; }
        {
          options.programs.neovim.enable = lib.mkOption {
            type = lib.types.bool;
            default = false;
          };
          options.programs.neovim.defaultEditor = lib.mkOption {
            type = lib.types.bool;
            default = false;
          };
          config.programs.neovim.enable = true;
          config.programs.neovim.defaultEditor = true;
          config.environment.sessionVariables.EDITOR = lib.mkOverride 900 "nvim";
        }
      ]
      testPkgs
      {
        enable = true;
        package = fakePkg;
        desktop.enable = true;
        desktop.apps.editor.default = "nvim";
      };
  # ...the terminal off: no foot system-wide.
  osAppsTermOff = evalNixos {
    enable = true;
    package = fakePkg;
    desktop.enable = true;
    desktop.apps.terminal.enable = false;
  };
  # ...the pickers off: no CLIs system-wide.
  osAppsPickersOff = evalNixos {
    enable = true;
    package = fakePkg;
    desktop.enable = true;
    desktop.apps.network.enable = false;
    desktop.apps.bluetooth.enable = false;
  };
  # ...the automounter off: no udisks2, no udiskie.
  osAppsAutomountOff = evalNixos {
    enable = true;
    package = fakePkg;
    desktop.enable = true;
    desktop.automount.enable = false;
  };
  # ...a user-set automounter package: it wins outright over the shared
  # default (vanilla udiskie here, with its keyring tests on).
  osAppsUdiskieCustom = evalNixos {
    enable = true;
    package = fakePkg;
    desktop.enable = true;
    desktop.automount.package = pkgs.udiskie;
  };
  # Refusals: each tool missing (pinned by message in `_appsPins`).
  osAppsNoTerm = evalNixos {
    enable = true;
    package = fakePkg;
    desktop.apps.terminal.enable = true;
    desktop.apps.terminal.package = null;
  };
  osAppsNoFiles = evalNixos {
    enable = true;
    package = fakePkg;
    desktop.apps.fileManager.enable = true;
    desktop.apps.fileManager.package = null;
  };
  osAppsNoNetCli = evalNixos {
    enable = true;
    package = fakePkg;
    desktop.apps.network.enable = true;
    desktop.apps.network.cliPackage = null;
  };
  osAppsNoNetMenu = evalNixos {
    enable = true;
    package = fakePkg;
    desktop.apps.network.enable = true;
    desktop.apps.network.menuPackage = null;
  };
  osAppsNoBlueCli = evalNixos {
    enable = true;
    package = fakePkg;
    desktop.apps.bluetooth.enable = true;
    desktop.apps.bluetooth.cliPackage = null;
  };
  osAppsNoBlueMenu = evalNixos {
    enable = true;
    package = fakePkg;
    desktop.apps.bluetooth.enable = true;
    desktop.apps.bluetooth.menuPackage = null;
  };
  osAppsNoAutomountPkg = evalNixos {
    enable = true;
    package = fakePkg;
    desktop.automount.enable = true;
    desktop.automount.package = null;
  };

  # --- launcher (`programs.scoot.desktop.launcher`) evaluations ---
  #
  # The profile with a look: the whole slot on (the package on PATH,
  # the wrapper script beside the keymap's binds), the launcher themed
  # by the look.
  hmLaunch = evalHome {
    enable = true;
    desktop.enable = true;
    look = "linen";
  };
  # ...without a look: the slot runs unthemed (fuzzel's own colors --
  # pinned by content below).
  hmLaunchNoLook = evalHome {
    enable = true;
    desktop.enable = true;
    look = null;
    desktop.launcher.daemon = "fuzzel";
  };
  # ...the slot off (the profile turns it on, like the idle policy;
  # the switch back off disables just its half).
  hmLaunchOff = evalHome {
    enable = true;
    desktop.enable = true;
    desktop.launcher.enable = false;
  };
  # ...standalone (no profile): the binary on PATH, unthemed, no binds
  # (those need the keymap, which the profile turns on).
  hmLaunchStandalone = evalHome {
    enable = true;
    desktop.launcher.enable = true;
  };
  # ...opted out of launcher theming (the look leaves fuzzel alone).
  hmLaunchTargetOff = evalHome {
    enable = true;
    desktop.enable = true;
    look = "linen";
    desktop.theme.targets.launcher.enable = false;
    desktop.launcher.daemon = "fuzzel";
  };
  # ...the other shipped look: the themed flags pinned by content
  # below (linen rides on `hmLaunchFuzzel`).
  hmLaunchLookBurst = evalHome {
    enable = true;
    desktop.enable = true;
    look = "afterglow";
    desktop.launcher.daemon = "fuzzel";
  };
  # Refusals: the slot with no launcher to run it (pinned by message
  # in `_launchPins`)...
  hmLaunchNoPkg = evalHome {
    enable = true;
    desktop.launcher.enable = true;
    desktop.launcher.package = null;
  };
  # ...and an unknown daemon, which is an option type error (the
  # `enum`'s own message names the valid value), caught here by
  # `tryEval`.
  hmLaunchDaemonBogus =
    builtins.tryEval
      (evalHome {
        enable = true;
        desktop.launcher.enable = true;
        desktop.launcher.daemon = "bogus-daemon";
      }).config.programs.scoot.desktop.launcher.daemon;

  # ...opted back into fuzzel: the one-line escape hatch (linen,
  # like `hmLaunch`, nothing explicit but the daemon). Stock nixpkgs
  # fuzzel behind the slot and every menu, byte-identical to the
  # pre-flip default -- the fuzzel content pins below read from here.
  hmLaunchFuzzel = evalHome {
    enable = true;
    desktop.enable = true;
    look = "linen";
    desktop.launcher.daemon = "fuzzel";
  };

  # ...opted into scootlaunch: the daemon switch with the look behind
  # it (linen, like `hmLaunch`). The launcher package is explicit
  # (the pinned nixpkgs has no scootlaunch of its own: the test set
  # layers the same stand-in, and the flake's own build is the default
  # with the overlay, pinned with `overlaid` below); every menu
  # default follows the daemon on its own, so the same explicit
  # derivation stands in for each here.
  hmLaunchScoot = evalHome {
    enable = true;
    desktop.enable = true;
    look = "linen";
    desktop.launcher.daemon = "scootlaunch";
    desktop.launcher.package = fakeLaunchScoot;
    desktop.clipboard.menuPackage = fakeLaunchScoot;
    desktop.apps.network.menuPackage = fakeLaunchScoot;
    desktop.apps.bluetooth.menuPackage = fakeLaunchScoot;
    desktop.capture.menuPackage = fakeLaunchScoot;
  };

  # ...the profile on against raw nixpkgs (no scootlaunch stand-in, no
  # overlay, no wrapper): the launcher default's package and every menu
  # following it are null, and the slots refuse loudly instead of
  # installing nothing silently.
  hmLaunchNoOverlay = evalHomeWith ./modules/home.nix pkgs {
    enable = true;
    desktop.enable = true;
    look = null;
  };

  # --- launcher system evaluations ---
  osLaunch = evalNixos {
    enable = true;
    package = fakePkg;
    desktop.enable = true;
    look = null;
  };
  osLaunchOff = evalNixos {
    enable = true;
    package = fakePkg;
    desktop.enable = true;
    desktop.launcher.enable = false;
  };
  osLaunchNoPkg = evalNixos {
    enable = true;
    package = fakePkg;
    desktop.enable = true;
    desktop.launcher.package = null;
  };

  # --- capture (`programs.scoot.desktop.capture`) evaluations ---
  #
  # The profile with a look: the whole slot on (the tools on PATH,
  # the per-desktop chooser file), the chooser themed by the look.
  hmCapture = evalHome {
    enable = true;
    desktop.enable = true;
    look = "linen";
  };
  # ...with tools that can cancel or fail, to pin the capture scripts'
  # confirmations (no toast after a cancelled picker or a failed grim).
  hmCaptureToast = evalHome {
    enable = true;
    desktop.enable = true;
    package = toastScootStub;
    desktop.capture.grimPackage = toastGrimStub;
    desktop.capture.slurpPackage = toastSlurpStub;
    desktop.capture.wlClipboardPackage = toastCopyStub;
  };
  # ...on the fuzzel escape hatch (linen, like `hmCapture`): the
  # fuzzel-shape chooser the content checks read.
  hmCaptureFuzzel = evalHome {
    enable = true;
    desktop.enable = true;
    look = "linen";
    desktop.launcher.daemon = "fuzzel";
  };
  # ...without a look: the slot runs unthemed (fuzzel's and slurp's
  # own colors -- pinned by content below).
  hmCaptureNoLook = evalHome {
    enable = true;
    desktop.enable = true;
    look = null;
    desktop.launcher.daemon = "fuzzel";
  };
  # ...the slot off (the profile turns it on; the switch back off
  # disables just its half: no tools, no chooser file, no binds).
  hmCaptureOff = evalHome {
    enable = true;
    desktop.enable = true;
    desktop.capture.enable = false;
  };
  # ...standalone (no profile): the tools on PATH and the chooser
  # file written, unthemed, no binds (those need the keymap, which
  # the profile turns on).
  hmCaptureStandalone = evalHome {
    enable = true;
    desktop.capture.enable = true;
  };
  # ...the slurp picker instead of the menu...
  hmCaptureSlurp = evalHome {
    enable = true;
    desktop.enable = true;
    look = "linen";
    desktop.capture.chooser = "slurp";
  };
  # ...no picker at all, on a named output...
  hmCaptureNoneNamed = evalHome {
    enable = true;
    desktop.enable = true;
    desktop.capture.chooser = "none";
    desktop.capture.outputName = "DP-1";
  };
  # ...no picker, any output...
  hmCaptureNoneAny = evalHome {
    enable = true;
    desktop.enable = true;
    desktop.capture.chooser = "none";
  };
  # ...opted out of chooser theming (the look leaves the menus
  # alone).
  hmCaptureTargetOff = evalHome {
    enable = true;
    desktop.enable = true;
    look = "linen";
    desktop.theme.targets.capture.enable = false;
  };
  # Refusals: a null beside `enable` (each pinned by message in
  # `_capturePins`)...
  hmCaptureNoGrim = evalHome {
    enable = true;
    desktop.capture.enable = true;
    desktop.capture.grimPackage = null;
  };
  hmCaptureNoSlurp = evalHome {
    enable = true;
    desktop.capture.enable = true;
    desktop.capture.slurpPackage = null;
  };
  hmCaptureNoMenu = evalHome {
    enable = true;
    desktop.capture.enable = true;
    desktop.capture.menuPackage = null;
  };
  hmCaptureNoCopy = evalHome {
    enable = true;
    desktop.capture.enable = true;
    desktop.capture.wlClipboardPackage = null;
  };
  # ...a too-old grim (1.4.0 speaks only the wlr screencopy protocol
  # scoot omits on purpose)...
  hmCaptureOldGrim = evalHome {
    enable = true;
    desktop.capture.enable = true;
    desktop.capture.grimPackage = pkgs.grim.overrideAttrs (old: {
      version = "1.4.0";
    });
  };
  # ...a negative frame cap, and an empty fixed output...
  hmCaptureNegFps = evalHome {
    enable = true;
    desktop.capture.enable = true;
    desktop.capture.maxFps = -1;
  };
  hmCaptureEmptyOutput = evalHome {
    enable = true;
    desktop.capture.enable = true;
    desktop.capture.chooser = "none";
    desktop.capture.outputName = "";
  };
  # ...and an unknown chooser, which is an option type error (the
  # `enum`'s own message names the valid values), caught here by
  # `tryEval`.
  hmCaptureChooserBogus =
    builtins.tryEval
      (evalHome {
        enable = true;
        desktop.capture.enable = true;
        desktop.capture.chooser = "bogus-chooser";
      }).config.programs.scoot.desktop.capture.chooser;

  # --- capture system evaluations ---
  osCapture = evalNixos {
    enable = true;
    package = fakePkg;
    desktop.enable = true;
    look = null;
  };
  osCaptureOff = evalNixos {
    enable = true;
    package = fakePkg;
    desktop.enable = true;
    desktop.capture.enable = false;
  };
  # ...both PipeWire users off: the service stops with them.
  osCaptureAudioOff = evalNixos {
    enable = true;
    package = fakePkg;
    desktop.enable = true;
    desktop.capture.enable = false;
    desktop.audio.enable = false;
  };
  osCaptureStandalone = evalNixos {
    enable = true;
    package = fakePkg;
    desktop.capture.enable = true;
  };
  osCaptureNoWlr = evalNixos {
    enable = true;
    package = fakePkg;
    desktop.enable = true;
    desktop.capture.portalWlrPackage = null;
  };
  osCaptureNoGtk = evalNixos {
    enable = true;
    package = fakePkg;
    desktop.enable = true;
    desktop.capture.portalGtkPackage = null;
  };
  osCaptureNoGrim = evalNixos {
    enable = true;
    package = fakePkg;
    desktop.enable = true;
    desktop.capture.grimPackage = null;
  };
  osCaptureNoSlurp = evalNixos {
    enable = true;
    package = fakePkg;
    desktop.enable = true;
    desktop.capture.slurpPackage = null;
  };
  osCaptureNoMenu = evalNixos {
    enable = true;
    package = fakePkg;
    desktop.enable = true;
    desktop.capture.menuPackage = null;
  };
  # ...a 0.8.3 backend (stalls recordings) and a too-old grim...
  osCaptureOldWlr = evalNixos {
    enable = true;
    package = fakePkg;
    desktop.enable = true;
    desktop.capture.portalWlrPackage = pkgs.xdg-desktop-portal-wlr.overrideAttrs (old: {
      version = "0.8.3";
    });
  };
  osCaptureOldGrim = evalNixos {
    enable = true;
    package = fakePkg;
    desktop.enable = true;
    desktop.capture.grimPackage = pkgs.grim.overrideAttrs (old: {
      version = "1.4.0";
    });
  };
  # --- night light (`programs.scoot.desktop.nightlight`) evaluations ---
  #
  # The profile with a look: the whole slot on (the tool on PATH, the
  # user unit), warming to the look's own night temperature.
  hmNight = evalHome {
    enable = true;
    desktop.enable = true;
    look = "linen";
  };
  # ...without a look: the slot runs on the plain default (3500 K).
  hmNightNoLook = evalHome {
    enable = true;
    desktop.enable = true;
    look = null;
  };
  # ...the slot off (the profile turns it on, like the idle policy;
  # the switch back off disables just its half: no tool, no unit).
  hmNightOff = evalHome {
    enable = true;
    desktop.enable = true;
    desktop.nightlight.enable = false;
  };
  # ...standalone (no profile): the tool and the unit, unthemed, with
  # the session scope installed for it.
  hmNightStandalone = evalHome {
    enable = true;
    desktop.nightlight.enable = true;
  };
  # ...opted out of look theming (the plain default stands while the
  # rest follows the look, a user value winning either way).
  hmNightTargetOff = evalHome {
    enable = true;
    desktop.enable = true;
    look = "linen";
    desktop.theme.targets.nightlight.enable = false;
  };
  # ...a user night temperature beside a look (winning per key over
  # the look's own).
  hmNightUserWins = evalHome {
    enable = true;
    desktop.enable = true;
    look = "linen";
    desktop.nightlight.nightTemp = 3000;
  };
  # ...location mode (the sun computes the boundaries: the manual pair
  # and the duration go unread)...
  hmNightLocated = evalHome {
    enable = true;
    desktop.enable = true;
    look = null;
    desktop.nightlight.latitude = 37.33;
    desktop.nightlight.longitude = -121.89;
  };
  # ...and the gammastep daemon (location-based: the only mode it has).
  hmNightGamma = evalHome {
    enable = true;
    desktop.enable = true;
    look = null;
    desktop.nightlight.daemon = "gammastep";
    desktop.nightlight.latitude = 37.33;
    desktop.nightlight.longitude = -121.89;
  };
  # Refusals: the slot with no tool to run it (pinned by message in
  # `_nightlightPins`)...
  hmNightNoPkg = evalHome {
    enable = true;
    desktop.nightlight.enable = true;
    desktop.nightlight.package = null;
  };
  # ...a day outside 1000..10000, a night outside it, and a night
  # bluer than the day...
  hmNightBadDay = evalHome {
    enable = true;
    desktop.nightlight.enable = true;
    desktop.nightlight.dayTemp = 20000;
  };
  hmNightBadNight = evalHome {
    enable = true;
    desktop.nightlight.enable = true;
    desktop.nightlight.nightTemp = 500;
  };
  hmNightNightAboveDay = evalHome {
    enable = true;
    desktop.nightlight.enable = true;
    desktop.nightlight.dayTemp = 4000;
    desktop.nightlight.nightTemp = 5000;
  };
  # ...equal temperatures (wlsunset refuses them and would restart-loop)...
  hmNightEqualTemps = evalHome {
    enable = true;
    desktop.nightlight.enable = true;
    desktop.nightlight.dayTemp = 5000;
    desktop.nightlight.nightTemp = 5000;
  };
  # ...a sunrise/sunset outside 24-hour `HH:MM`...
  hmNightBadRise = evalHome {
    enable = true;
    desktop.nightlight.enable = true;
    desktop.nightlight.sunrise = "7am";
  };
  hmNightBadSet = evalHome {
    enable = true;
    desktop.nightlight.enable = true;
    desktop.nightlight.sunset = "25:00";
  };
  # ...a transition outside 0..7200, and a multiplier outside
  # 0.1..10...
  hmNightBadDuration = evalHome {
    enable = true;
    desktop.nightlight.enable = true;
    desktop.nightlight.duration = 10800;
  };
  hmNightBadGamma = evalHome {
    enable = true;
    desktop.nightlight.enable = true;
    desktop.nightlight.gamma = 0.05;
  };
  # ...a latitude/longitude outside its degrees, and one coordinate
  # without the other...
  hmNightBadLat = evalHome {
    enable = true;
    desktop.nightlight.enable = true;
    desktop.nightlight.latitude = 95;
    desktop.nightlight.longitude = -121.89;
  };
  hmNightHalfLoc = evalHome {
    enable = true;
    desktop.nightlight.enable = true;
    desktop.nightlight.latitude = 37.33;
  };
  # ...gammastep with nowhere to stand (geoclue is not wired)...
  hmNightGammaNoLoc = evalHome {
    enable = true;
    desktop.nightlight.enable = true;
    desktop.nightlight.daemon = "gammastep";
  };
  # ...and an unknown daemon, which is an option type error (the
  # `enum`'s own message names the valid values), caught here by
  # `tryEval`.
  hmNightDaemonBogus =
    builtins.tryEval
      (evalHome {
        enable = true;
        desktop.nightlight.enable = true;
        desktop.nightlight.daemon = "bogus-daemon";
      }).config.programs.scoot.desktop.nightlight.daemon;

  # --- night light system evaluations ---
  osNight = evalNixos {
    enable = true;
    package = fakePkg;
    desktop.enable = true;
    look = null;
  };
  osNightOff = evalNixos {
    enable = true;
    package = fakePkg;
    desktop.enable = true;
    desktop.nightlight.enable = false;
  };
  osNightStandalone = evalNixos {
    enable = true;
    package = fakePkg;
    desktop.nightlight.enable = true;
  };
  osNightNoPkg = evalNixos {
    enable = true;
    package = fakePkg;
    desktop.enable = true;
    desktop.nightlight.package = null;
  };

  # --- input method (`programs.scoot.desktop.inputMethod`) evaluations ---
  #
  # Standalone (no profile): the engine on PATH, its unit in the
  # session scope (which the home-manager side installs for it),
  # the toolkit variables set where a toolkit still needs them, and
  # no theme files (no look to derive from). Opt-in beside the
  # profile too: the profile leaves it off (most sessions type no
  # CJK), so this is also the shape `desktop.enable` alone takes.
  hmInputMethod = evalHome {
    enable = true;
    desktop.inputMethod.enable = true;
  };
  # ...with the profile and a look: the same unit, the candidate
  # window themed by the look (still explicitly on beside the
  # profile -- the profile turns every other slot on, never this
  # one).
  hmInputMethodThemed = evalHome {
    enable = true;
    package = fakePkg;
    wallpaper.package = fakeBg;
    desktop.enable = true;
    look = "linen";
    desktop.inputMethod.enable = true;
  };
  # ...opted out of candidate theming (fcitx5's own theme stands
  # while the engine runs).
  hmInputMethodTargetOff = evalHome {
    enable = true;
    package = fakePkg;
    wallpaper.package = fakeBg;
    desktop.enable = true;
    look = "linen";
    desktop.inputMethod.enable = true;
    desktop.theme.targets.inputMethod.enable = false;
  };
  # ...with a CJK engine beside the core (on PATH beside it).
  hmInputMethodAddons = evalHome {
    enable = true;
    desktop.inputMethod.enable = true;
    desktop.inputMethod.addons = [ fakeImAddon ];
  };

  # --- look-link seed (`nix/modules/look-leaves-seed.nix`) evaluations ---
  #
  # With a declared look and a binary, activation seeds the live choice
  # once (the declared default, from the flake's own looks -- the
  # daemons' `include=`/`-c`/theme links dangle otherwise, and mako and
  # wob refuse to start). Without a look it seeds nothing.
  hmSeed = evalHome {
    enable = true;
    package = fakePkg;
    desktop.enable = true;
    look = "linen";
  };
  hmSeedNoLook = evalHome {
    enable = true;
    package = fakePkg;
    desktop.enable = true;
    look = null;
  };
  # Refusals: the slot with no engine to run (pinned by message in
  # `_inputMethodPins`)...
  hmInputMethodNoPkg = evalHome {
    enable = true;
    desktop.inputMethod.enable = true;
    desktop.inputMethod.package = null;
  };
  # ...and an unknown engine, which is an option type error (the
  # `enum`'s own message names the valid values), caught here by
  # `tryEval`.
  hmInputMethodDaemonBogus =
    builtins.tryEval
      (evalHome {
        enable = true;
        desktop.inputMethod.enable = true;
        desktop.inputMethod.daemon = "bogus-engine";
      }).config.programs.scoot.desktop.inputMethod.daemon;

  # --- input method system evaluations ---
  osInputMethod = evalNixos {
    enable = true;
    package = fakePkg;
    desktop.inputMethod.enable = true;
    desktop.inputMethod.addons = [ fakeImAddon ];
  };
  osInputMethodOff = evalNixos {
    enable = true;
    package = fakePkg;
    desktop.enable = true;
    look = null;
  };
  osInputMethodStandalone = evalNixos {
    enable = true;
    package = fakePkg;
    desktop.inputMethod.enable = true;
  };
  osInputMethodNoPkg = evalNixos {
    enable = true;
    package = fakePkg;
    desktop.enable = true;
    look = null;
    desktop.inputMethod.enable = true;
    desktop.inputMethod.package = null;
  };

  # --- privilege prompt + keyring (`programs.scoot.desktop.auth`,
  # `programs.scoot.desktop.secrets`) evaluations ---
  #
  # The profile: both slots on (the agent named in the entry, the
  # secrets client on PATH; the daemon is D-Bus activated from the
  # NixOS side, so no keyring unit here).
  hmAuth = evalHome {
    enable = true;
    desktop.enable = true;
    look = null;
  };
  # ...one per remaining agent (the default rides on `hmAuth`)...
  hmAuthLxqt = evalHome {
    enable = true;
    desktop.auth.enable = true;
    desktop.auth.daemon = "lxqt";
  };
  hmAuthHypr = evalHome {
    enable = true;
    desktop.auth.enable = true;
    desktop.auth.daemon = "hyprpolkit";
  };
  # ...the slots off (no agent package, no entry env, no client)...
  hmAuthOff = evalHome {
    enable = true;
    desktop.enable = true;
    desktop.auth.enable = false;
    desktop.secrets.enable = false;
  };
  # ...standalone (no profile): the agent named in the entry, the
  # client installs, no target file (no unit wants the scope)...
  hmAuthStandalone = evalHome {
    enable = true;
    desktop.auth.enable = true;
    desktop.secrets.enable = true;
  };
  # Refusals: a null beside `enable` (each pinned by message in
  # `_authPins`)...
  hmAuthNoPkg = evalHome {
    enable = true;
    desktop.auth.enable = true;
    desktop.auth.package = null;
  };
  hmSecretsNoPkg = evalHome {
    enable = true;
    desktop.secrets.enable = true;
    desktop.secrets.package = null;
  };
  hmSecretsNoClient = evalHome {
    enable = true;
    desktop.secrets.enable = true;
    desktop.secrets.clientPackage = null;
  };
  # ...and an unknown daemon, which is an option type error (the
  # `enum`'s own message names the valid values), caught here by
  # `tryEval`.
  hmAuthDaemonBogus =
    builtins.tryEval
      (evalHome {
        enable = true;
        desktop.auth.enable = true;
        desktop.auth.daemon = "bogus-daemon";
      }).config.programs.scoot.desktop.auth.daemon;

  # --- auth/secrets system evaluations ---
  osAuth = evalNixos {
    enable = true;
    package = fakePkg;
    desktop.enable = true;
    look = null;
  };
  osAuthOff = evalNixos {
    enable = true;
    package = fakePkg;
    desktop.enable = true;
    desktop.auth.enable = false;
    desktop.secrets.enable = false;
  };
  osAuthStandalone = evalNixos {
    enable = true;
    package = fakePkg;
    desktop.auth.enable = true;
    desktop.secrets.enable = true;
  };
  osAuthNoPkg = evalNixos {
    enable = true;
    package = fakePkg;
    desktop.enable = true;
    desktop.auth.package = null;
  };
  osSecretsNoPkg = evalNixos {
    enable = true;
    package = fakePkg;
    desktop.enable = true;
    desktop.secrets.package = null;
  };
  osSecretsNoClient = evalNixos {
    enable = true;
    package = fakePkg;
    desktop.enable = true;
    desktop.secrets.clientPackage = null;
  };
  # ...one per remaining agent (its command in the entry, pinned by
  # content below)...
  osAuthLxqt = evalNixos {
    enable = true;
    package = fakePkg;
    desktop.enable = true;
    desktop.auth.daemon = "lxqt";
  };
  osAuthHypr = evalNixos {
    enable = true;
    package = fakePkg;
    desktop.enable = true;
    desktop.auth.daemon = "hyprpolkit";
  };
  # --- power policy (`programs.scoot.desktop.power`) evaluations ---
  #
  # Opt-in (never with the profile): the daemon, the logind/UPower
  # policy and the charge service, plus the keymap's profile bind.
  hmPower = evalHome {
    enable = true;
    package = fakePkg;
    wallpaper.package = fakeBg;
    desktop.enable = true;
    look = null;
    desktop.power.enable = true;
  };
  # ...standalone (no profile): the switch and the CLI run unthemed.
  hmPowerStandalone = evalHome {
    enable = true;
    desktop.power.enable = true;
  };
  # ...the charge cap off: the daemon and the lid policy without it.
  hmPowerChargeOff = evalHome {
    enable = true;
    desktop.enable = true;
    desktop.power.enable = true;
    desktop.power.chargeLimit.enable = false;
  };
  # ...with charge bounds (a lower cap on a named battery, an hourly
  # trip, a half-day trip end).
  hmPowerChargeBounds = evalHome {
    enable = true;
    desktop.enable = true;
    desktop.power.enable = true;
    desktop.power.chargeLimit.limit = 70;
    desktop.power.chargeLimit.battery = "BAT0";
    desktop.power.chargeLimit.fullAfter = 3600;
    desktop.power.chargeLimit.tripEndsAfter = 43200;
  };
  # ...with auto-switch and lid overrides (values are plain: the udev
  # merge they render is pinned on the NixOS side below).
  hmPowerAuto = evalHome {
    enable = true;
    desktop.enable = true;
    desktop.power.enable = true;
    desktop.power.profileOnAC = "performance";
    desktop.power.profileOnBattery = "power-saver";
  };
  hmPowerLid = evalHome {
    enable = true;
    desktop.enable = true;
    desktop.power.enable = true;
    desktop.power.lidSwitch = "lock";
    desktop.power.powerKey = "ignore";
  };
  # ...with a PowerOff trip (no risky-action flag for it).
  hmPowerLowAction = evalHome {
    enable = true;
    desktop.enable = true;
    desktop.power.enable = true;
    desktop.power.lowBattery.action = "PowerOff";
  };
  # ...with the profiles daemon dropped (no PPD driver honors it):
  # no switch script, no daemon package, no bind -- while the lid,
  # low-battery and charge-limit policy still applies.
  hmPowerNoProfiles = evalHome {
    enable = true;
    desktop.enable = true;
    desktop.power.enable = true;
    desktop.power.profiles.enable = false;
  };
  # ...and a bad charge bound with the policy off: the refusal still
  # fires (the bounds sit outside `power.enable`, like the home-side
  # ones always did).
  hmChargeBadLimitNoPower = evalHome {
    enable = true;
    desktop.power.chargeLimit.enable = true;
    desktop.power.chargeLimit.limit = 101;
  };
  # Refusals: the policy with no daemon to run it (pinned by message
  # in `_powerPins`)...
  hmPowerNoPkg = evalHome {
    enable = true;
    desktop.power.enable = true;
    desktop.power.profiles.package = null;
  };
  # ...a cap outside 1..100, and a blank battery name (each pinned by
  # message in `_powerPins`)...
  hmPowerBadLimit = evalHome {
    enable = true;
    desktop.power.enable = true;
    desktop.power.chargeLimit.limit = 101;
  };
  hmPowerBadBattery = evalHome {
    enable = true;
    desktop.power.enable = true;
    desktop.power.chargeLimit.battery = "   ";
  };
  # ...and a low-battery percent above UPower's critical (pinned by
  # message in `_powerPins`).
  hmPowerBadLowPct = evalHome {
    enable = true;
    desktop.power.enable = true;
    desktop.power.lowBattery.percentage = 10;
  };

  # --- power policy system evaluations ---
  #
  # The profile with the policy: the daemon installed, the lid and
  # power-key actions on the canonical logind path, low-battery
  # suspend through UPower, the charge service, timer and udev rules
  # present, still additive (no default session).
  osPower = evalNixos {
    enable = true;
    package = fakePkg;
    desktop.enable = true;
    look = null;
    desktop.power.enable = true;
  };
  # ...standalone (no profile): the policy without the session entry.
  osPowerStandalone = evalNixos {
    enable = true;
    package = fakePkg;
    desktop.power.enable = true;
  };
  # ...the profile without the policy: no daemon, no UPower, logind
  # untouched, no charge units.
  osPowerOff = evalNixos {
    enable = true;
    package = fakePkg;
    desktop.enable = true;
  };
  # ...the charge cap off: the daemon and the lid policy without it.
  osPowerChargeOff = evalNixos {
    enable = true;
    package = fakePkg;
    desktop.enable = true;
    desktop.power.enable = true;
    desktop.power.chargeLimit.enable = false;
  };
  # ...with auto-switch set: the udev rules select profiles on AC
  # transitions.
  osPowerAuto = evalNixos {
    enable = true;
    package = fakePkg;
    desktop.enable = true;
    desktop.power.enable = true;
    desktop.power.profileOnAC = "performance";
    desktop.power.profileOnBattery = "power-saver";
  };
  # ...with an explicit lid action: the user's value wins over the
  # policy default (a separate module, the way the greeter's
  # overrides ride along -- the evaluation above can only set
  # `programs.scoot`).
  osPowerLidOverride =
    evalNixosWith
      [
        ./modules/nixos.nix
        { programs.scoot.wallpaper.package = lib.mkDefault fakeBg; }
        { services.logind.settings.Login.HandleLidSwitch = "ignore"; }
      ]
      testPkgs
      {
        enable = true;
        package = fakePkg;
        desktop.enable = true;
        desktop.power.enable = true;
      };
  # ...with a PowerOff trip: no risky-action flag beside it.
  osPowerLowAction = evalNixos {
    enable = true;
    package = fakePkg;
    desktop.enable = true;
    desktop.power.enable = true;
    desktop.power.lowBattery.action = "PowerOff";
  };
  # ...with the profiles daemon dropped (no PPD driver honors it):
  # the daemon stays out while the lid, low-battery and
  # charge-limit policy still applies.
  osPowerNoProfiles = evalNixos {
    enable = true;
    package = fakePkg;
    desktop.enable = true;
    desktop.power.enable = true;
    desktop.power.profiles.enable = false;
  };
  # ...with the user's own service values beside the policy: plain
  # assignments win over the policy's `mkDefault`s without an eval
  # error (a separate module, the way the greeter's overrides ride
  # along -- the evaluation above can only set `programs.scoot`).
  osPowerServiceOverride =
    evalNixosWith
      [
        ./modules/nixos.nix
        { programs.scoot.wallpaper.package = lib.mkDefault fakeBg; }
        { services.power-profiles-daemon.enable = false; }
        { services.upower.enable = false; }
      ]
      testPkgs
      {
        enable = true;
        package = fakePkg;
        desktop.enable = true;
        desktop.power.enable = true;
      };
  # ...with the docked-lid rule set to suspend: the user's value wins
  # (the idle child's twin defers while the policy runs) instead of
  # eval-conflicting with it.
  osPowerDockedSuspend = evalNixos {
    enable = true;
    package = fakePkg;
    desktop.enable = true;
    desktop.power.enable = true;
    desktop.power.lidSwitchDocked = "suspend";
  };
  # ...and a bad charge bound with the policy off: the refusal still
  # fires (the bounds sit outside `power.enable`).
  osChargeBadLimitNoPower = evalNixos {
    enable = true;
    package = fakePkg;
    desktop.power.chargeLimit.enable = true;
    desktop.power.chargeLimit.limit = 0;
  };
  # Refusals: the policy with no daemon, a cap outside 1..100, a
  # blank battery name, and a low-battery percent above UPower's
  # critical (each pinned by message in `_powerPins`).
  osPowerNoPkg = evalNixos {
    enable = true;
    package = fakePkg;
    desktop.enable = true;
    desktop.power.enable = true;
    desktop.power.profiles.package = null;
  };
  osPowerBadLimit = evalNixos {
    enable = true;
    package = fakePkg;
    desktop.enable = true;
    desktop.power.enable = true;
    desktop.power.chargeLimit.limit = 0;
  };
  osPowerBadBattery = evalNixos {
    enable = true;
    package = fakePkg;
    desktop.enable = true;
    desktop.power.enable = true;
    desktop.power.chargeLimit.battery = "";
  };
  osPowerBadLowPct = evalNixos {
    enable = true;
    package = fakePkg;
    desktop.enable = true;
    desktop.power.enable = true;
    desktop.power.lowBattery.percentage = 6;
  };

  # A fake PPD for the profile-switch behavior tests: stub
  # `powerprofilesctl`, scripted at RUN time through files under
  # `$SCOOT_POWER_TEST_DIR`, so one HM evaluation covers every
  # scenario. `get` prints the last `set` profile (`current` before
  # any set) and exits `get-code`; `set` appends its profile to
  # `sets` and exits `set-code`; `list` prints the `list` file (the
  # daemon's offered profiles in its own format, which `cycle`
  # skips against). Named `powerprofilesctl`, so the
  # switch script's `lib.getExe` resolves to this binary (the
  # evaluation below points `profiles.package` at the stubs).
  ppdStubs =
    (pkgs.runCommand "powerprofilesctl" { } ''
      mkdir -p $out/bin
      cat > $out/bin/powerprofilesctl <<'EOF'
      #!${pkgs.runtimeShell}
      case "$1" in
        get)
          if [ -s "$SCOOT_POWER_TEST_DIR/sets" ]; then tail -n 1 "$SCOOT_POWER_TEST_DIR/sets"; else cat "$SCOOT_POWER_TEST_DIR/current"; fi
          exit "$(cat "$SCOOT_POWER_TEST_DIR/get-code")" ;;
        set) printf '%s\n' "$2" >> "$SCOOT_POWER_TEST_DIR/sets"; exit "$(cat "$SCOOT_POWER_TEST_DIR/set-code")" ;;
        list) cat "$SCOOT_POWER_TEST_DIR/list" ;;
        *) echo "unexpected powerprofilesctl args: $*" >&2; exit 99 ;;
      esac
      EOF
      chmod +x $out/bin/powerprofilesctl
    '')
    // {
      meta = {
        mainProgram = "powerprofilesctl";
      };
    };
  # The slot on, running the stubs: the switch below is the real
  # `scoot-power-profile` from the keymap (installed beside the
  # binds, found by derivation name like the capture scripts -- the
  # keymap is on explicitly, since there is no profile here to turn
  # it on).
  hmPowerScriptTest = evalHome {
    enable = true;
    desktop.keys.enable = true;
    desktop.power.enable = true;
    desktop.power.profiles.package = ppdStubs;
  };
  powerSwitch = slotScriptBin hmPowerScriptTest "scoot-power-profile";
  # The charge script with no trip (`fullAfter = 0`): the trip
  # scenario below runs this build beside the default one.
  chargeScriptNoTrip = import ./modules/power-charge.nix {
    inherit pkgs lib;
    limit = 80;
    fullAfter = 0;
    tripEndsAfter = 86400;
    battery = null;
  };

  # --- display profiles (`programs.scoot.desktop.displays`) evaluations ---
  #
  # The profile: the slot on (it rides with the profile), three
  # profiles (docked with a power-off, undocked, presenting with one
  # output left at the config's scale), the watcher and its profiles
  # file installed, the unit bound to the session scope.
  hmDisplays = evalHome {
    enable = true;
    desktop.enable = true;
    desktop.displays.profiles = [
      {
        name = "docked";
        outputs = [
          "eDP-1"
          "DP-1"
        ];
        scale = {
          "DP-1" = 1.0;
          "eDP-1" = 2.0;
        };
        disabled = [ "eDP-1" ];
      }
      {
        name = "undocked";
        outputs = [ "eDP-1" ];
        scale = {
          "eDP-1" = 2.0;
        };
      }
      {
        name = "presenting";
        outputs = [
          "eDP-1"
          "HDMI-A-1"
        ];
        scale = {
          "eDP-1" = 1.5;
        };
      }
    ];
  };
  # ...the slot off (the profile turns it on; the switch back off
  # disables just its half: no watcher, no profiles file, no unit).
  hmDisplaysOff = evalHome {
    enable = true;
    desktop.enable = true;
    desktop.displays.enable = false;
  };
  # ...standalone (no profile): the watcher and its (empty) profiles
  # file, with the session scope installed for the unit.
  hmDisplaysStandalone = evalHome {
    enable = true;
    desktop.displays.enable = true;
  };
  # ...with no profiles (accepted and idle: the watcher makes no scale
  # or power call at all).
  hmDisplaysNoProfiles = evalHome {
    enable = true;
    desktop.enable = true;
    desktop.displays.enable = true;
  };
  # ...beside a static `[[outputs]]` (accepted: its scale is the
  # baseline a reset, a reload or a restart goes back to, and its mode
  # is the only way to set one)...
  hmDisplaysStaticOutputs = evalHome {
    enable = true;
    desktop.displays.enable = true;
    settings.outputs = [
      {
        name = "DP-1";
        scale = 1.0;
        mode = "3840x2160";
      }
    ];
  };
  # Refusals (pinned by message in `_displaysPins`): a `mode` in a
  # profile, which cannot apply live...
  hmDisplaysMode = evalHome {
    enable = true;
    desktop.displays.enable = true;
    desktop.displays.profiles = [
      {
        name = "docked";
        outputs = [ "DP-1" ];
        mode = {
          "DP-1" = "3840x2160";
        };
      }
    ];
  };
  # ...a blank profile name, an empty connected set, and a blank
  # output name...
  hmDisplaysBlankName = evalHome {
    enable = true;
    desktop.displays.enable = true;
    desktop.displays.profiles = [
      {
        name = "  ";
        outputs = [ "eDP-1" ];
      }
    ];
  };
  hmDisplaysEmptySet = evalHome {
    enable = true;
    desktop.displays.enable = true;
    desktop.displays.profiles = [
      {
        name = "nowhere";
        outputs = [ ];
      }
    ];
  };
  hmDisplaysBlankOutput = evalHome {
    enable = true;
    desktop.displays.enable = true;
    desktop.displays.profiles = [
      {
        name = "docked";
        outputs = [ "" ];
      }
    ];
  };
  # ...a scale outside the compositor's range...
  hmDisplaysBadScale = evalHome {
    enable = true;
    desktop.displays.enable = true;
    desktop.displays.profiles = [
      {
        name = "docked";
        outputs = [ "DP-1" ];
        scale = {
          "DP-1" = 8.0;
        };
      }
    ];
  };
  # ...a scale and a disable outside the profile's own set...
  hmDisplaysScaleOutside = evalHome {
    enable = true;
    desktop.displays.enable = true;
    desktop.displays.profiles = [
      {
        name = "docked";
        outputs = [ "DP-1" ];
        scale = {
          "eDP-1" = 2.0;
        };
      }
    ];
  };
  hmDisplaysDisableOutside = evalHome {
    enable = true;
    desktop.displays.enable = true;
    desktop.displays.profiles = [
      {
        name = "docked";
        outputs = [ "DP-1" ];
        disabled = [ "eDP-1" ];
      }
    ];
  };
  # ...a profile that disables its whole set (every screen dark the
  # moment it matches)...
  hmDisplaysSelfDark = evalHome {
    enable = true;
    desktop.displays.enable = true;
    desktop.displays.profiles = [
      {
        name = "solo";
        outputs = [ "eDP-1" ];
        disabled = [ "eDP-1" ];
      }
    ];
  };
  # ...two profiles alike by name, and two alike by connected set...
  hmDisplaysDupName = evalHome {
    enable = true;
    desktop.displays.enable = true;
    desktop.displays.profiles = [
      {
        name = "docked";
        outputs = [ "DP-1" ];
      }
      {
        name = "docked";
        outputs = [ "eDP-1" ];
      }
    ];
  };
  hmDisplaysDupSet = evalHome {
    enable = true;
    desktop.displays.enable = true;
    desktop.displays.profiles = [
      {
        name = "docked";
        outputs = [ "DP-1" ];
      }
      {
        name = "also-docked";
        outputs = [ "DP-1" ];
      }
    ];
  };
  # The slot on, running the behavior fixtures below: the watcher is
  # the real `scoot-displays` (found by derivation name like the
  # keymap scripts), `scoot` a stub on PATH (the evaluation leaves
  # `package` null, so the script calls the bare name).
  hmDisplaysScriptTest = evalHome {
    enable = true;
    desktop.displays.enable = true;
    desktop.displays.profiles = [
      {
        name = "docked";
        outputs = [
          "eDP-1"
          "DP-1"
        ];
        scale = {
          "DP-1" = 1.0;
          "eDP-1" = 2.0;
        };
        disabled = [ "eDP-1" ];
      }
      {
        name = "undocked";
        outputs = [ "eDP-1" ];
        scale = {
          "eDP-1" = 2.0;
        };
      }
      {
        name = "presenting";
        outputs = [
          "eDP-1"
          "HDMI-A-1"
        ];
        scale = {
          "eDP-1" = 1.5;
        };
      }
    ];
  };
  # ...and the clamshell shape on its own: a docked profile that darkens
  # the laptop panel, with no profile for the panel alone -- the undock
  # that must still light it.
  hmDisplaysClamshell = evalHome {
    enable = true;
    desktop.displays.enable = true;
    desktop.displays.profiles = [
      {
        name = "docked";
        outputs = [
          "eDP-1"
          "DP-1"
        ];
        scale = {
          "DP-1" = 1.5;
        };
        disabled = [ "eDP-1" ];
      }
    ];
  };
  displaysWatcher = slotScriptBin hmDisplaysScriptTest "scoot-displays";
  displaysWatcherIdle = slotScriptBin hmDisplaysNoProfiles "scoot-displays";
  displaysWatcherClamshell = slotScriptBin hmDisplaysClamshell "scoot-displays";
  displaysProfilesJson = hmDisplaysScriptTest.config.xdg.configFile."scoot/displays.json".source;

  # --- audio (`programs.scoot.desktop.audio`) evaluations ---
  #
  # The profile with a look: the whole slot on (the OSD and its unit,
  # the control scripts, the sink helper), the OSD themed by the look.
  hmAudio = evalHome {
    enable = true;
    desktop.enable = true;
    look = "linen";
  };
  # ...without a look: the slot runs unthemed (wob's own colors --
  # pinned by content below).
  hmAudioNoLook = evalHome {
    enable = true;
    desktop.enable = true;
    look = null;
  };
  # ...the slot off (the profile turns it on; the switch back off
  # disables just its half: no OSD, no scripts, the binds run silent).
  hmAudioOff = evalHome {
    enable = true;
    desktop.enable = true;
    desktop.audio.enable = false;
  };
  # ...standalone (no profile): the slot runs, unthemed, its unit in
  # the session scope.
  hmAudioStandalone = evalHome {
    enable = true;
    desktop.audio.enable = true;
  };
  # ...retimed (a longer on-screen hold)...
  hmAudioTimeout = evalHome {
    enable = true;
    desktop.enable = true;
    look = "linen";
    desktop.audio.osd.timeoutMs = 2500;
  };
  # ...opted out of OSD theming (the look leaves wob alone, the muted
  # style still defined so mute never names a missing style).
  hmAudioTargetOff = evalHome {
    enable = true;
    desktop.enable = true;
    look = "linen";
    desktop.theme.targets.osd.enable = false;
  };
  # Refusals: the slot with no OSD to run (pinned by message in
  # `_audioPins`)...
  hmAudioNoPkg = evalHome {
    enable = true;
    desktop.audio.enable = true;
    desktop.audio.osd.package = null;
  };
  # ...with no dump tool for the sink helper...
  hmAudioNoDump = evalHome {
    enable = true;
    desktop.audio.enable = true;
    desktop.audio.dumpPackage = null;
  };
  # ...with a negative hide timeout...
  hmAudioNegTimeout = evalHome {
    enable = true;
    desktop.audio.enable = true;
    desktop.audio.osd.timeoutMs = -1;
  };
  # ...and an unknown daemon, which is an option type error (the
  # `enum`'s own message names the valid value), caught here by
  # `tryEval`.
  hmAudioDaemonBogus =
    builtins.tryEval
      (evalHome {
        enable = true;
        desktop.audio.enable = true;
        desktop.audio.daemon = "bogus-daemon";
      }).config.programs.scoot.desktop.audio.daemon;

  # --- theme (`programs.scoot.desktop.theme`) evaluations ---
  #
  # The profile with a light look: the whole theme on (GTK settings,
  # Qt config, fontconfig default, cursor in the compositor config,
  # the look's app files, session variables). Dark and afterglow
  # variants below reuse the shared look pins; what differs per look
  # (polarity, mono face, shipped files) is pinned by content.
  hmTheme = evalHome {
    enable = true;
    desktop.enable = true;
    look = "linen";
  };
  # ...a dark look (Adwaita-dark, prefer-dark).
  hmThemeDark = evalHome {
    enable = true;
    desktop.enable = true;
    look = "afterglow";
  };
  # ...afterglow by name, as the variant the content pins read.
  hmThemeBurst = evalHome {
    enable = true;
    desktop.enable = true;
    look = "afterglow";
  };
  # ...without a look: the slot is inert (no theme files, no theme
  # packages, no cursor keys in the compositor config).
  hmThemeNoLook = evalHome {
    enable = true;
    desktop.enable = true;
    look = null;
  };
  # ...the slot off beside a look: inert the same way.
  hmThemeOff = evalHome {
    enable = true;
    desktop.enable = true;
    look = "linen";
    desktop.theme.enable = false;
  };
  # ...Stylix with an explicit look: the look carries everything (the
  # theme reads the shipped look, never Stylix slots), and the
  # synthesized theme waits for the `stylix` look.
  hmThemeStylix = evalHomeStylix { } {
    enable = true;
    desktop.enable = true;
    look = "linen";
  };
  # ...Stylix with no explicit look: the theme reads the synthesized
  # `stylix` look (the Stylix palette over the base look's static
  # leaves).
  hmThemeStylixLook = evalHomeStylix { } {
    enable = true;
    desktop.enable = true;
  };
  # ...Stylix, a look, and user values: the user wins per key over
  # the look (compositor cursor, one GTK key).
  hmThemeStylixUser = evalHomeStylix { } {
    enable = true;
    desktop.enable = true;
    look = "linen";
    settings.appearance.cursor_theme = "Adwaita";
    desktop.theme.settings.gtk-xft-hintstyle = "hintslight";
  };
  # ...with extra GTK keys (one winning per key over the generated
  # theme name, one new).
  hmThemeSettings = evalHome {
    enable = true;
    desktop.enable = true;
    look = "linen";
    desktop.theme.settings = {
      gtk-theme-name = "HighContrast";
      gtk-xft-hintstyle = "hintslight";
    };
  };
  # ...each target off drops just its piece (one evaluation per
  # target: GTK files, Qt file, cursor keys, fonts).
  hmThemeGtkOff = evalHome {
    enable = true;
    desktop.enable = true;
    look = "linen";
    desktop.theme.targets.gtk.enable = false;
  };
  hmThemeQtOff = evalHome {
    enable = true;
    desktop.enable = true;
    look = "linen";
    desktop.theme.targets.qt.enable = false;
  };
  hmThemeCursorOff = evalHome {
    enable = true;
    desktop.enable = true;
    look = "linen";
    desktop.theme.targets.cursor.enable = false;
  };
  hmThemeFontsOff = evalHome {
    enable = true;
    desktop.enable = true;
    look = "linen";
    desktop.theme.targets.fonts.enable = false;
  };
  hmThemeTerminalOff = evalHome {
    enable = true;
    desktop.enable = true;
    look = "linen";
    desktop.theme.targets.terminal.enable = false;
  };
  # ...an upstream home-manager module owning the same path wins (its
  # file stands, ours stays out, so the two never merge-conflict).
  # Stub modules standing in for home-manager's own `programs.foot`
  # and friends (only `enable` is read), plus its top-level `gtk` and
  # `qt` modules: `gtk.enable` always owns both `settings.ini` files,
  # `gtk3.extraCss`/`gtk4.extraCss`/a `gtk4.theme` package owns the
  # css, `gtk3.colorScheme` owns the dconf `color-scheme` leaf, and
  # `qt.enable` with `qt6ctSettings` owns `qt6ct.conf` (each default
  # below is the "unowned" shape, so the existing evaluations are
  # unaffected); the bar half rides along, unread.
  upstreamStubs = {
    options.programs.foot.enable = lib.mkOption {
      type = lib.types.bool;
      default = false;
    };
    options.programs.starship.enable = lib.mkOption {
      type = lib.types.bool;
      default = false;
    };
    options.programs.helix.enable = lib.mkOption {
      type = lib.types.bool;
      default = false;
    };
    options.programs.btop.enable = lib.mkOption {
      type = lib.types.bool;
      default = false;
    };
    options.gtk.enable = lib.mkOption {
      type = lib.types.bool;
      default = false;
    };
    options.gtk.gtk3.colorScheme = lib.mkOption {
      type = lib.types.nullOr lib.types.str;
      default = null;
    };
    options.gtk.gtk3.extraCss = lib.mkOption {
      type = lib.types.lines;
      default = "";
    };
    options.gtk.gtk4.extraCss = lib.mkOption {
      type = lib.types.lines;
      default = "";
    };
    options.gtk.gtk4.theme = lib.mkOption {
      type = lib.types.nullOr lib.types.raw;
      default = null;
    };
    options.qt.enable = lib.mkOption {
      type = lib.types.bool;
      default = false;
    };
    options.qt.qt6ctSettings = lib.mkOption {
      type = lib.types.nullOr lib.types.raw;
      default = null;
    };
  };
  hmThemeUpstream = evalHomeDesktopWith [ upstreamStubs ] {
    enable = true;
    package = fakePkg;
    wallpaper.package = fakeBg;
    desktop.enable = true;
    look = "linen";
  } { package = fakeBar; };
  hmThemeUpstreamOn =
    evalHomeDesktopWith
      [
        upstreamStubs
        {
          programs.foot.enable = true;
          programs.starship.enable = true;
          programs.helix.enable = true;
          programs.btop.enable = true;
        }
      ]
      {
        enable = true;
        package = fakePkg;
        wallpaper.package = fakeBg;
        desktop.enable = true;
        look = "linen";
      }
      { package = fakeBar; };
  # ...selecting the look's Neovim colorscheme (off by default): the
  # plugin file selecting `scoot-look` beside the linked colorscheme...
  hmThemeNvimSelect = evalHome {
    enable = true;
    desktop.enable = true;
    look = "linen";
    desktop.theme.targets.editor.nvim.enable = true;
  };
  # ...home-manager's own `programs.neovim` owning the config (a stub:
  # only `enable` is read): the colorscheme still links, but the
  # selection stays out (that module owns the config)...
  hmThemeNvimUpstream =
    evalHomeModules
      [
        {
          options.programs.neovim.enable = lib.mkOption {
            type = lib.types.bool;
            default = false;
          };
          config.programs.neovim.enable = true;
        }
      ]
      {
        enable = true;
        desktop.enable = true;
        look = "linen";
        desktop.theme.targets.editor.nvim.enable = true;
      };
  # ...an upstream GTK module owning `settings.ini` (its text stands,
  # ours stays out) while the css and dconf it does not own stay
  # themed -- including a dconf leaf of its own beside ours, which is
  # what proves the two merge instead of colliding...
  hmThemeGtk =
    evalHomeModules
      [
        upstreamStubs
        {
          gtk.enable = true;
          xdg.configFile."gtk-3.0/settings.ini".text = "[Settings]\nuser-gtk=1\n";
          xdg.configFile."gtk-4.0/settings.ini".text = "[Settings]\nuser-gtk=1\n";
          dconf.settings."org/gnome/desktop/interface".gtk-theme = "UserTheme";
        }
      ]
      {
        enable = true;
        desktop.enable = true;
        look = "linen";
      };
  # ...the same module also owning its css (both versions' files stay
  # out together)...
  hmThemeGtkCss =
    evalHomeModules
      [
        upstreamStubs
        {
          gtk.enable = true;
          gtk.gtk3.extraCss = "/* user css */";
          xdg.configFile."gtk-3.0/settings.ini".text = "[Settings]\nuser-gtk=1\n";
          xdg.configFile."gtk-4.0/settings.ini".text = "[Settings]\nuser-gtk=1\n";
          xdg.configFile."gtk-3.0/gtk.css".text = "/* user css */";
        }
      ]
      {
        enable = true;
        desktop.enable = true;
        look = "linen";
      };
  # ...and owning the dconf `color-scheme` leaf (its value wins, ours
  # stays out)...
  hmThemeGtkScheme =
    evalHomeModules
      [
        upstreamStubs
        {
          gtk.enable = true;
          gtk.gtk3.colorScheme = "dark";
          xdg.configFile."gtk-3.0/settings.ini".text = "[Settings]\nuser-gtk=1\n";
          xdg.configFile."gtk-4.0/settings.ini".text = "[Settings]\nuser-gtk=1\n";
          dconf.settings."org/gnome/desktop/interface".color-scheme = "prefer-dark";
        }
      ]
      {
        enable = true;
        desktop.enable = true;
        look = "linen";
      };
  # ...an upstream Qt module owning `qt6ct.conf` (its source stands,
  # ours stays out, while the scheme beside it stays theme-owned)...
  hmThemeQt =
    evalHomeModules
      [
        upstreamStubs
        {
          qt.enable = true;
          qt.qt6ctSettings = {
            Appearance.style = "kvantum";
          };
          xdg.configFile."qt6ct/qt6ct.conf".source =
            builtins.toFile "user-qt6ct.conf" "[Appearance]\nstyle=kvantum\n";
        }
      ]
      {
        enable = true;
        desktop.enable = true;
        look = "linen";
      };
  # ...Qt enabled without settings (nothing owned: our config stays)...
  hmThemeQtBare =
    evalHomeModules
      [
        upstreamStubs
        { qt.enable = true; }
      ]
      {
        enable = true;
        desktop.enable = true;
        look = "linen";
      };
  # ...a user's own `QT_PLUGIN_PATH` beside the theme (shells compose
  # it with the theme's dirs; the manager default stands)...
  hmThemeUserPluginPath =
    evalHomeModules
      [
        { home.sessionVariables.QT_PLUGIN_PATH = "/user/fcitx-plugins"; }
      ]
      {
        enable = true;
        desktop.enable = true;
        look = "linen";
      };
  # ...and a user's own manager-level value (it wins there, the way
  # home-manager's single-string join works; the shell search list
  # still carries the theme's dirs)...
  hmThemeUserManagerPluginPath =
    evalHomeModules
      [
        { systemd.user.sessionVariables.QT_PLUGIN_PATH = "/user/fcitx-plugins"; }
      ]
      {
        enable = true;
        desktop.enable = true;
        look = "linen";
      };
  # Refusals: each null tool beside its target (pinned by message in
  # `_themePins`).
  hmThemeNoCursorPkg = evalHome {
    enable = true;
    desktop.enable = true;
    look = "linen";
    desktop.theme.cursor.package = null;
  };
  hmThemeNoIconPkg = evalHome {
    enable = true;
    desktop.enable = true;
    look = "linen";
    desktop.theme.icon.package = null;
  };
  hmThemeNoUiPkg = evalHome {
    enable = true;
    desktop.enable = true;
    look = "linen";
    desktop.theme.fonts.uiPackage = null;
  };
  hmThemeNoSansPkg = evalHome {
    enable = true;
    desktop.enable = true;
    look = "linen";
    desktop.theme.fonts.sansPackage = null;
  };
  hmThemeNoMonoPkg = evalHome {
    enable = true;
    desktop.enable = true;
    look = "linen";
    desktop.theme.fonts.monoPackage = null;
  };
  hmThemeNoQtPkg = evalHome {
    enable = true;
    desktop.enable = true;
    look = "linen";
    desktop.theme.qt.package = null;
  };
  hmThemeNoQtStylePkg = evalHome {
    enable = true;
    desktop.enable = true;
    look = "linen";
    desktop.theme.qt.stylePackage = null;
  };
  # ...beside the bar module: the look's UI face as a file (never the
  # icon-less DejaVu default), falling back to it opted out.
  hmThemeBar = evalHomeDesktopWith [ ] {
    enable = true;
    package = fakePkg;
    wallpaper.package = fakeBg;
    desktop.enable = true;
    look = "linen";
  } { package = fakeBar; };
  hmThemeBarFontsOff = evalHomeDesktopWith [ ] {
    enable = true;
    package = fakePkg;
    wallpaper.package = fakeBg;
    desktop.enable = true;
    look = "linen";
    desktop.theme.targets.fonts.enable = false;
  } { package = fakeBar; };
  # A stand-in UI-face package carrying a file named for the look's
  # bar face (`DroidSansM Nerd Font Propo`, the face every look
  # shares): resolving the bar font through it proves a user
  # `uiPackage` override reaches the bar's font file.
  fakeUiPkg = pkgs.runCommand "fake-ui-font" { } ''
    mkdir -p $out/share/fonts
    printf 'fake font' > $out/share/fonts/DroidSansMNerdFontPropo.ttf
  '';
  # ...beside the bar module with that override: the bar font resolves
  # into the override package, not the theme default.
  hmThemeBarUiPkg = evalHomeDesktopWith [ ] {
    enable = true;
    package = fakePkg;
    wallpaper.package = fakeBg;
    desktop.enable = true;
    look = "linen";
    desktop.theme.fonts.uiPackage = fakeUiPkg;
  } { package = fakeBar; };

  # --- theme greeter evaluations (NixOS) ---
  #
  # The greeter behind the profile with a look: backdrop pairing, the
  # dark setting, the look's CSS and font.
  osThemeGreeterDark = evalNixosRegreet {
    enable = true;
    package = fakePkg;
    desktop.enable = true;
    look = "afterglow";
    greeter.enable = true;
  } greeterUser;
  # ...the light look: its own backdrop behind a light login card.
  osThemeGreeterLight = evalNixosRegreet {
    enable = true;
    package = fakePkg;
    desktop.enable = true;
    look = "linen";
    greeter.enable = true;
  } greeterUser;
  # ...opted out of greeter theming: ReGreet stands unthemed.
  osThemeGreeterOff = evalNixosRegreet {
    enable = true;
    package = fakePkg;
    desktop.enable = true;
    look = "afterglow";
    desktop.theme.targets.greeter.enable = false;
    greeter.enable = true;
  } greeterUser;
  # ...no look: the greeter stands unthemed.
  osThemeGreeterNoLook = evalNixosRegreet {
    enable = true;
    package = fakePkg;
    desktop.enable = true;
    look = null;
    greeter.enable = true;
  } greeterUser;
  # ...pinned to another look than the session default: the login
  # screen follows `greeter.look`, never `look`.
  osThemeGreeterExplicit = evalNixosRegreet {
    enable = true;
    package = fakePkg;
    desktop.enable = true;
    look = "afterglow";
    greeter.enable = true;
    greeter.look = "linen";
  } greeterUser;
  # ...a custom catalog look outside the shipped set: polarity, sans,
  # backdrop and CSS all read from its manifest down the `extends`
  # chain (light through no local table, Inter through afterglow, no
  # backdrop from a color wallpaper, its own CSS leaf).
  osThemeGreeterCustom = evalNixosRegreet {
    enable = true;
    package = fakePkg;
    desktop.enable = true;
    looks = [
      "afterglow"
      "linen"
      ./test-looks/greeter-oak
    ];
    look = "afterglow";
    greeter.enable = true;
    greeter.look = "greeter-oak";
  } greeterUser;
  # ...a custom look with no CSS leaf of its own: the sheet walks the
  # `extends` chain to its base's leaf (with polarity, sans and
  # backdrop walking the same chain).
  osThemeGreeterChainCss = evalNixosRegreet {
    enable = true;
    package = fakePkg;
    desktop.enable = true;
    looks = [
      "afterglow"
      "linen"
      ./test-looks/greeter-oak
      ./test-looks/greeter-pine
    ];
    look = "afterglow";
    greeter.enable = true;
    greeter.look = "greeter-pine";
  } greeterUser;
  # ...an unknown greeter look: refused, naming the catalog.
  osThemeGreeterBadLook = evalNixosRegreet {
    enable = true;
    package = fakePkg;
    desktop.enable = true;
    look = "afterglow";
    greeter.enable = true;
    greeter.look = "nosuchlook";
  } greeterUser;
  # ...a greeter look without the profile: refused.
  osThemeGreeterNoEnable = evalNixosRegreet {
    enable = true;
    package = fakePkg;
    greeter.enable = true;
    greeter.look = "afterglow";
  } greeterUser;

  # --- audio system evaluations ---
  osAudio = evalNixos {
    enable = true;
    package = fakePkg;
    desktop.enable = true;
  };
  osAudioOff = evalNixos {
    enable = true;
    package = fakePkg;
    desktop.enable = true;
    desktop.audio.enable = false;
  };
  osAudioStandalone = evalNixos {
    enable = true;
    package = fakePkg;
    desktop.audio.enable = true;
  };
  osAudioTimeout = evalNixos {
    enable = true;
    package = fakePkg;
    desktop.enable = true;
    desktop.audio.osd.timeoutMs = 3000;
  };
  osAudioNoPkg = evalNixos {
    enable = true;
    package = fakePkg;
    desktop.enable = true;
    desktop.audio.osd.package = null;
  };
  osAudioNoDump = evalNixos {
    enable = true;
    package = fakePkg;
    desktop.enable = true;
    desktop.audio.dumpPackage = null;
  };

  # A fake audio toolchain for the control-script behavior tests:
  # stub `wpctl`, `brightnessctl`, `pw-dump` and `wob`, scripted at
  # RUN time through files under `$SCOOT_AUDIO_TEST_DIR`, so one HM
  # evaluation covers every scenario. `wpctl get-volume` prints `vol`
  # (exit `vol-code`); `set-volume`/`set-mute` append their argv to
  # `calls` (exit `set-code`); `inspect` prints `inspect` (exit 0);
  # `set-default` appends to `calls` and records the id in
  # `default-id`; `brightnessctl -m -l` prints `devs` (exit 0);
  # `brightnessctl set` appends to `calls`; `pw-dump` prints `dump`
  # (exit `dump-code`); `wob` is never run (the OSD writer is tested
  # against a fifo, not the daemon). `jq`, `awk`, `tail` and `mkfifo`
  # stay the real ones from the scripts' own references.
  audioStubs = pkgs.runCommand "audio-stubs" { } ''
    mkdir -p $out/bin
    cat > $out/bin/wpctl <<'EOF'
    #!${pkgs.runtimeShell}
    case "$1" in
      get-volume) cat "$SCOOT_AUDIO_TEST_DIR/vol"; exit "$(cat "$SCOOT_AUDIO_TEST_DIR/vol-code")" ;;
      set-volume|set-mute) printf '%s\n' "wpctl-$1 $*" >> "$SCOOT_AUDIO_TEST_DIR/calls"; exit "$(cat "$SCOOT_AUDIO_TEST_DIR/set-code")" ;;
      inspect) cat "$SCOOT_AUDIO_TEST_DIR/inspect"; exit 0 ;;
      set-default) printf '%s\n' "set-default $2" >> "$SCOOT_AUDIO_TEST_DIR/calls"; printf '%s' "$2" > "$SCOOT_AUDIO_TEST_DIR/default-id"; exit 0 ;;
      *) echo "unexpected wpctl args: $*" >&2; exit 99 ;;
    esac
    EOF
    cat > $out/bin/brightnessctl <<'EOF'
    #!${pkgs.runtimeShell}
    case "$*" in
      *"-m -l"*) cat "$SCOOT_AUDIO_TEST_DIR/devs"; exit 0 ;;
      *" set "*) printf '%s\n' "brightness-set $*" >> "$SCOOT_AUDIO_TEST_DIR/calls"; exit "$(cat "$SCOOT_AUDIO_TEST_DIR/set-code")" ;;
      *) echo "unexpected brightnessctl args: $*" >&2; exit 99 ;;
    esac
    EOF
    cat > $out/bin/pw-dump <<'EOF'
    #!${pkgs.runtimeShell}
    cat "$SCOOT_AUDIO_TEST_DIR/dump"; exit "$(cat "$SCOOT_AUDIO_TEST_DIR/dump-code")"
    EOF
    cat > $out/bin/wob <<'EOF'
    #!${pkgs.runtimeShell}
    echo "unexpected wob run: $*" >&2; exit 99
    EOF
    chmod +x $out/bin/wpctl $out/bin/brightnessctl $out/bin/pw-dump $out/bin/wob
  '';
  # The slot on, running the stubs: every package option points at
  # them, so the scripts under test resolve all three controls by
  # absolute path into this package.
  hmAudioBehavior = evalHome {
    enable = true;
    desktop.audio.enable = true;
    desktop.keys.volumePackage = audioStubs;
    desktop.keys.brightnessPackage = audioStubs;
    desktop.audio.dumpPackage = audioStubs;
    desktop.audio.osd.package = audioStubs;
  };
  audioBehaviorVolume = slotScriptBin hmAudioBehavior "scoot-volume";
  audioBehaviorBrightness = slotScriptBin hmAudioBehavior "scoot-brightness";
  audioBehaviorSink = slotScriptBin hmAudioBehavior "scoot-audio-sink";
  audioBehaviorOsd = slotScriptBin hmAudioBehavior "scoot-osd";
  # The retimed OSD script (what the unit runs the daemon with).
  audioTimeoutOsd = slotScriptBin hmAudioTimeout "scoot-osd";

  # Refusals: the profile without scoot, and a look without the profile
  # (both pinned by message in `_desktopPins`)...
  hmDeskNoEnable = evalHome { desktop.enable = true; };
  hmDeskLookNoEnable = evalHome {
    enable = true;
    look = "linen";
  };
  # ...and an unknown look, which fails the catalog assertion (naming
  # the catalog), caught here through the collected assertions.
  hmDeskUnknownLook = evalHome {
    enable = true;
    desktop.enable = true;
    look = "bogus-look";
  };

  osDesk = evalNixos {
    enable = true;
    package = fakePkg;
    desktop.enable = true;
  };
  # Stylix beside the profile on the NixOS side, no explicit look:
  # the synthesized `stylix` default wins (one rung above the
  # profile), and the login screen follows it.
  osDeskStylix = evalNixosStylix { } {
    enable = true;
    package = fakePkg;
    desktop.enable = true;
  };
  # ...with an explicit look: the user's look wins over the
  # synthesized default.
  osDeskStylixExplicit = evalNixosStylix { } {
    enable = true;
    package = fakePkg;
    desktop.enable = true;
    look = "linen";
  };
  # ...without the profile: the synthesis carries its own catalog
  # (the look and greeter assertions exempt the synthesized look).
  osStylixNoProfile = evalNixosStylix { } {
    enable = true;
    package = fakePkg;
  };
  osDeskSlotOn = evalNixos {
    enable = true;
    package = fakePkg;
    desktop.enable = true;
    desktop.auth.enable = true;
  };
  # The knob is accepted here (its effect is home-manager wiring; the
  # package choice stays `programs.scoot.package`).
  osDeskXwayland = evalNixos {
    enable = true;
    package = fakePkg;
    desktop.enable = true;
    desktop.xwayland.enable = true;
  };
  osDeskNoEnable = evalNixos { desktop.enable = true; };
  osDeskLookNoEnable = evalNixos {
    enable = true;
    package = fakePkg;
    look = "afterglow";
  };
  # TTY autologin (gh-462): the console logs in as "alice". Without
  # `linger` her user manager never starts, so the profile warns,
  # naming her and the one-line fix; with it (or with no autologin, or
  # with a display-manager autologin, which is class `user`) it stays
  # quiet. linger=false, linger=null (the real default: unmanaged) and
  # a missing user all warn: an unknown linger state must not read as
  # enabled, and only the explicitly configured autologin user is ever
  # named.
  autologinAlice = linger: {
    services.getty.autologinUser = "alice";
    users.users.alice = {
      linger = linger;
    };
  };
  osDeskAutologinNoLinger =
    evalNixosWith
      [
        ./modules/nixos.nix
        { programs.scoot.wallpaper.package = lib.mkDefault fakeBg; }
        (autologinAlice false)
      ]
      testPkgs
      {
        enable = true;
        package = fakePkg;
        desktop.enable = true;
      };
  osDeskAutologinLinger =
    evalNixosWith
      [
        ./modules/nixos.nix
        { programs.scoot.wallpaper.package = lib.mkDefault fakeBg; }
        (autologinAlice true)
      ]
      testPkgs
      {
        enable = true;
        package = fakePkg;
        desktop.enable = true;
      };
  osDeskAutologinNoUser =
    evalNixosWith
      [
        ./modules/nixos.nix
        { programs.scoot.wallpaper.package = lib.mkDefault fakeBg; }
        { services.getty.autologinUser = "alice"; }
      ]
      testPkgs
      {
        enable = true;
        package = fakePkg;
        desktop.enable = true;
      };
  # ...an explicitly unmanaged `linger` (null, the real default)
  # warns too: unmanaged means the manager does not start at boot.
  osDeskAutologinLingerNull =
    evalNixosWith
      [
        ./modules/nixos.nix
        { programs.scoot.wallpaper.package = lib.mkDefault fakeBg; }
        (autologinAlice null)
      ]
      testPkgs
      {
        enable = true;
        package = fakePkg;
        desktop.enable = true;
      };
  osDeskDmAutologin =
    evalNixosWith
      [
        ./modules/nixos.nix
        { programs.scoot.wallpaper.package = lib.mkDefault fakeBg; }
        {
          services.displayManager.autoLogin.enable = true;
          services.displayManager.autoLogin.user = "alice";
        }
      ]
      testPkgs
      {
        enable = true;
        package = fakePkg;
        desktop.enable = true;
      };
  # The shared keymap off: the profile's other packages only.
  osKeysOff = evalNixos {
    enable = true;
    package = fakePkg;
    desktop.enable = true;
    desktop.keys.enable = false;
  };
  # --- idle policy (`programs.scoot.desktop.idle`) system evaluations ---
  #
  # The profile: the tools installed, the docked-lid rule locking, the
  # locker's PAM service present, still additive (no default session).
  osIdle = evalNixos {
    enable = true;
    package = fakePkg;
    desktop.enable = true;
    look = null;
  };
  # ...the policy off: the rule untouched, the PAM service staying
  # (the home side can lock on its own), the profile's own
  # packages only.
  osIdleOff = evalNixos {
    enable = true;
    package = fakePkg;
    desktop.enable = true;
    desktop.idle.enable = false;
  };
  # ...the lock off: the PAM service staying (the home side can lock
  # on its own) and no locker, the lid rule still locking
  # (dim and screens-off still run from the home-manager side).
  osLockOff = evalNixos {
    enable = true;
    package = fakePkg;
    desktop.enable = true;
    desktop.idle.lock.enable = false;
  };
  # The locker's PAM service with scoot on but the desktop profile off
  # at NixOS level: the home-manager side can enable the lock on its
  # own, so the service must already be there. And with scoot off: no
  # service (nothing can lock).
  osPamHomeLock = evalNixos {
    enable = true;
    package = fakePkg;
  };
  osPamOff = evalNixos { enable = false; };
  # scootlock as the locker on the system side: both PAM services
  # stay declared, and none with scoot off.
  osIdleScootlock = evalNixos {
    enable = true;
    package = fakePkg;
    desktop.enable = true;
    look = null;
    desktop.idle.lock.daemon = "scootlock";
  };
  # The home side's PAM warning for scootlock, seen through an
  # `osConfig` (a home configuration inside NixOS): a system with only
  # the swaylock service (no scoot NixOS module, or the user's own PAM
  # setup) gets a warning naming `scootlock` under the default daemon
  # (nothing set: the case a swaylock-era setup meets once scootlock
  # became the default); with the service it is quiet.
  hmScootlockOsNoPam =
    evalHomeModules [ { _module.args.osConfig.security.pam.services.swaylock = { }; } ]
      {
        enable = true;
        package = fakePkg;
        desktop.enable = true;
        look = null;
      };
  hmScootlockOsPam =
    evalHomeModules [ { _module.args.osConfig.security.pam.services.scootlock = { }; } ]
      {
        enable = true;
        package = fakePkg;
        desktop.enable = true;
        look = null;
        desktop.idle.lock.daemon = "scootlock";
      };
  # The scootlock locker script run for real, against a stand-in
  # `scootlock` that speaks `--ready-fd`: it writes the ready line after
  # 0.2 s and keeps running (`ok`), exits before it is ready (`busy`: 3,
  # another locker; `left`: 4, stopped after asking for the lock;
  # `early`: 1, did not lock), never gets ready (`hang`), or closes the
  # pipe and keeps running (`closer`).
  fakeLockRunner = pkgs.writeShellScriptBin "scootlock" ''
    echo "$$" > "$LOCK_T/pid"
    [ "$1" = --ready-fd ] && [ "$#" = 2 ] || exit 9
    fd=$2
    case "$LOCK_T_MODE" in
      busy) exit 3 ;;
      left) exit 4 ;;
      early) exit 1 ;;
      hang) exec ${pkgs.coreutils}/bin/sleep 30 ;;
      closer) exec {fd}>&-; exec ${pkgs.coreutils}/bin/sleep 30 ;;
    esac
    ${pkgs.coreutils}/bin/sleep 0.2
    : > "$LOCK_T/locked"
    printf '\n' >&"$fd"
    exec {fd}>&-
    exec ${pkgs.coreutils}/bin/sleep 30
  '';
  hmScootlockRun = evalHome {
    enable = true;
    package = fakePkg;
    desktop.enable = true;
    look = null;
    desktop.idle.lock.daemon = "scootlock";
    desktop.idle.lock.package = fakeLockRunner;
  };
  osPamOffScootlock = evalNixos {
    enable = false;
    desktop.idle.lock.daemon = "scootlock";
  };
  # ...with an explicit lid rule: the user's value wins over the
  # profile's docked-lock default (a separate module, the way the
  # greeter's overrides ride along -- the evaluation above can only
  # set `programs.scoot`).
  osIdleLidOverride =
    evalNixosWith
      [
        ./modules/nixos.nix
        { programs.scoot.wallpaper.package = lib.mkDefault fakeBg; }
        { services.logind.settings.Login.HandleLidSwitchDocked = "ignore"; }
      ]
      testPkgs
      {
        enable = true;
        package = fakePkg;
        desktop.enable = true;
      };
  # Refusals: the lock without the policy (pinned by message), and the
  # policy with no swayidle to install.
  osLockNoIdle = evalNixos {
    enable = true;
    package = fakePkg;
    desktop.idle.lock.enable = true;
  };
  osIdleNoPkg = evalNixos {
    enable = true;
    package = fakePkg;
    desktop.enable = true;
    desktop.idle.package = null;
  };
  # --- notification daemon system evaluations ---
  #
  # The profile: the notification daemon installed beside scoot and
  # scootbg, still additive (no default session).
  osNotif = evalNixos {
    enable = true;
    package = fakePkg;
    desktop.enable = true;
    look = null;
  };
  # ...the daemon off: the profile's own packages only.
  osNotifOff = evalNixos {
    enable = true;
    package = fakePkg;
    desktop.enable = true;
    desktop.notifications.enable = false;
  };
  # Refusal: the daemon with no scootnotify to install (pinned by message in
  # `_notifPins`).
  osNotifNoPkg = evalNixos {
    enable = true;
    package = fakePkg;
    desktop.enable = true;
    desktop.notifications.package = null;
  };
  # ...with the daemon spelled out (`desktop.notifications.daemon =
  # "scootnotify", like the default): the package follows the daemon
  # on this side too -- the test set's stand-in here, the flake's own
  # build with the overlay below.
  osNotifScoot = evalNixos {
    enable = true;
    package = fakePkg;
    desktop.enable = true;
    look = null;
    desktop.notifications.daemon = "scootnotify";
  };
  osNotifScootPkg = evalNixos {
    enable = true;
    package = fakePkg;
    desktop.enable = true;
    look = null;
    desktop.notifications.daemon = "scootnotify";
    desktop.notifications.package = fakeNotifyScoot;
  };
  # ...on the mako escape hatch: the scootnotify unit stays down.
  osNotifMako = evalNixos {
    enable = true;
    package = fakePkg;
    desktop.enable = true;
    look = null;
    desktop.notifications.daemon = "mako";
  };
  # ...with an empty lock action, and a quote-carrying one (each
  # refused at eval on this side as well).
  osLockCmdEmpty = evalNixos {
    enable = true;
    package = fakePkg;
    desktop.enable = true;
    desktop.idle.lock.command = "";
  };
  osLockCmdQuote = evalNixos {
    enable = true;
    package = fakePkg;
    desktop.enable = true;
    desktop.idle.lock.command = "loginctl lock-session'; reboot";
  };
  # ...and with newlines, as on the home side.
  osLockCmdTrailing = evalNixos {
    enable = true;
    package = fakePkg;
    desktop.enable = true;
    desktop.idle.lock.command = ''
      loginctl lock-session
    '';
  };
  osLockCmdNewlines = map (
    command:
    evalNixos {
      enable = true;
      package = fakePkg;
      desktop.enable = true;
      desktop.idle.lock.command = command;
    }
  ) lockNewlineCommands;
  # `desktop.greeter` is an alias for `programs.scoot.greeter`: through it
  # the profile lists a session in a ReGreet login.
  osDeskGreeter = evalNixosRegreet {
    enable = true;
    package = fakePkg;
    desktop.enable = true;
    desktop.greeter.enable = true;
  } greeterUser;

  # The profile beside the bar module: the bar halves have something to
  # set. A stand-in bar package (the pure nixpkgs set has no scootbar, and
  # a null one is refused by name).
  fakeBar = pkgs.runCommand "fake-scootbar" { } ''
    mkdir -p $out/bin
    echo '#!/bin/sh' > $out/bin/scootbar
    chmod +x $out/bin/scootbar
  '';
  evalHomeDesktopWith =
    extra: scootCfg: barCfg:
    lib.evalModules {
      modules = [
        ./modules/home.nix
        ./modules/scootbar-home.nix
        baseStubs
        homeStubs
        ({ config, ... }: {
          programs.scoot = {
            lookPackage = lib.mkDefault fakeLook;
          }
          // scootCfg;
          programs.scootbar = barCfg;
        })
      ]
      ++ extra;
      specialArgs = {
        pkgs = testPkgs;
      };
    };
  evalHomeDesktop = evalHomeDesktopWith [ ];
  evalNixosDesktopWith =
    extra: scootCfg: barCfg:
    lib.evalModules {
      modules = [
        ./modules/nixos.nix
        ./modules/scootbar-nixos.nix
        baseStubs
        nixosStubs
        regreetStubs
        { programs.scoot.wallpaper.package = lib.mkDefault fakeBg; }
        ({ config, ... }: {
          programs.scoot = {
            lookPackage = lib.mkDefault fakeLook;
          }
          // scootCfg;
          programs.scootbar = barCfg;
        })
      ]
      ++ extra;
      specialArgs = {
        pkgs = testPkgs;
        modulesPath = "${testPkgs.path}/nixos/modules";
      };
    };
  evalNixosDesktop = evalNixosDesktopWith [ ];
  hmDeskBar = evalHomeDesktop {
    enable = true;
    package = fakePkg;
    wallpaper.package = fakeBg;
    desktop.enable = true;
    look = "linen";
  } { package = fakeBar; };
  hmDeskBarUserWins =
    evalHomeDesktop
      {
        enable = true;
        package = fakePkg;
        wallpaper.package = fakeBg;
        desktop.enable = true;
        look = "linen";
      }
      {
        package = fakeBar;
        settings.colors.accent = "#123456";
      };
  hmDeskBarStylix = evalHomeDesktopWith [ (stylixStub { }) ] {
    enable = true;
    package = fakePkg;
    wallpaper.package = fakeBg;
    desktop.enable = true;
    look = "linen";
  } { package = fakeBar; };
  hmDeskBarOff = evalHomeDesktop {
    enable = true;
    package = fakePkg;
    desktop.enable = true;
    look = "linen";
    desktop.bar.enable = false;
  } { package = fakeBar; };
  hmDeskBarDark = evalHomeDesktop {
    enable = true;
    package = fakePkg;
    wallpaper.package = fakeBg;
    desktop.enable = true;
    look = "afterglow";
  } { package = fakeBar; };
  osDeskBar = evalNixosDesktop {
    enable = true;
    package = fakePkg;
    desktop.enable = true;
    look = "afterglow";
  } { package = fakeBar; };
  osDeskBarOff = evalNixosDesktop {
    enable = true;
    package = fakePkg;
    desktop.enable = true;
    look = "afterglow";
    desktop.bar.enable = false;
  } { package = fakeBar; };
  # A standalone bar (no profile at all): the unit stays a generic
  # `graphical-session.target` unit, the way other compositors run it.
  hmBarStandalone =
    evalHomeDesktop
      {
        enable = true;
        package = fakePkg;
      }
      {
        enable = true;
        package = fakeBar;
      };
  osBarStandalone =
    evalNixosDesktop
      {
        enable = true;
        package = fakePkg;
      }
      {
        enable = true;
        package = fakeBar;
      };
  # ...and beside a profile that leaves the bar alone (the
  # `hmDeskBarOff`/`osDeskBarOff` shape with the user's own bar enabled
  # instead of none): still the shared target, never the scoot scope.
  hmDeskBarOffStandalone =
    evalHomeDesktop
      {
        enable = true;
        package = fakePkg;
        desktop.enable = true;
        look = "linen";
        desktop.bar.enable = false;
      }
      {
        enable = true;
        package = fakeBar;
      };
  osDeskBarOffStandalone =
    evalNixosDesktop
      {
        enable = true;
        package = fakePkg;
        desktop.enable = true;
        look = "afterglow";
        desktop.bar.enable = false;
      }
      {
        enable = true;
        package = fakeBar;
      };
  # The notification feed's bar half: the profile beside the bar
  # module (linen, so the daemon runs themed). The default daemon is
  # scootnotify, so the module is the bell: an empty `[bell.notifications]`
  # table whose defaults open the center and toggle DND.
  hmDeskBarNotif = evalHomeDesktop {
    enable = true;
    package = fakePkg;
    wallpaper.package = fakeBg;
    desktop.enable = true;
    look = "linen";
  } { package = fakeBar; };
  # ...on the mako escape hatch: the same feed module id, the click on
  # `makoctl mode -t do-not-disturb` by absolute path (pinned by
  # content below), and no bell (mako has no center to open).
  hmDeskBarNotifMako = evalHomeDesktop {
    enable = true;
    package = fakePkg;
    wallpaper.package = fakeBg;
    desktop.enable = true;
    look = "linen";
    desktop.notifications.daemon = "mako";
  } { package = fakeBar; };
  # ...with the daemon spelled out but no module beside it (nothing
  # explicit but the switch and the package): the bell table is the
  # same, rendering byte-identical to the profile default -- the
  # byte-equality pin below reads from here.
  hmDeskBarNotifScootBare = evalHomeDesktop {
    enable = true;
    package = fakePkg;
    wallpaper.package = fakeBg;
    desktop.enable = true;
    look = "linen";
    desktop.notifications.daemon = "scootnotify";
    desktop.notifications.package = fakeNotifyScoot;
  } { package = fakeBar; };
  # ...with the scootnotify module beside it (nothing explicit but the
  # package): the bell table renders, the click and right click its own
  # defaults (pinned in `_notifPins`).
  hmDeskBarNotifScoot =
    evalHomeDesktopWith
      [
        ./modules/scootnotify-home.nix
        { programs.scootnotify.package = fakeNotifyScoot; }
      ]
      {
        enable = true;
        package = fakePkg;
        wallpaper.package = fakeBg;
        desktop.enable = true;
        look = "linen";
        desktop.notifications.daemon = "scootnotify";
        desktop.notifications.package = fakeNotifyScoot;
      }
      { package = fakeBar; };
  # ...with the daemon off: no feed module (the bar is entirely the
  # user's, the bell table absent).
  hmDeskBarNoNotif = evalHomeDesktop {
    enable = true;
    package = fakePkg;
    wallpaper.package = fakeBg;
    desktop.enable = true;
    look = "linen";
    desktop.notifications.enable = false;
  } { package = fakeBar; };
  # The apps pickers' bar half: with the pickers off, the bar keeps
  # no picker commands...
  hmDeskBarPickersOff = evalHomeDesktop {
    enable = true;
    package = fakePkg;
    wallpaper.package = fakeBg;
    desktop.enable = true;
    look = "linen";
    desktop.apps.network.enable = false;
    desktop.apps.bluetooth.enable = false;
  } { package = fakeBar; };
  # ...and a build without the network module gets no `[network]`
  # keys (the bar would refuse them at startup), while bluetooth,
  # built in, stays wired.
  hmDeskBarNoNetModule =
    evalHomeDesktop
      {
        enable = true;
        package = fakePkg;
        wallpaper.package = fakeBg;
        desktop.enable = true;
        look = "linen";
      }
      {
        package = fakeBar // {
          override =
            {
              buildNoDefaultFeatures ? false,
              buildFeatures ? [ ],
            }:
            fakeBar;
        };
        features = [
          "clock"
          "bluetooth"
        ];
      };
  # The power policy beside the bar module: the charge button's fill
  # unit renders (its `ExecStart` names the system-wide `scoot-charge`
  # by absolute path -- pinned in `_powerPins`, which fails on a bare
  # name).
  hmPowerBar = evalHomeDesktop {
    enable = true;
    package = fakePkg;
    wallpaper.package = fakeBg;
    desktop.enable = true;
    desktop.power.enable = true;
  } { package = fakeBar; };
  # ...with overridden state icons on the mako path (the push module
  # carries them): the bar's static icon follows the custom idle, the
  # feed bridge pays the custom unread and empty DND.
  hmDeskBarNotifIcons = evalHomeDesktop {
    enable = true;
    package = fakePkg;
    wallpaper.package = fakeBg;
    desktop.enable = true;
    look = "linen";
    desktop.notifications.daemon = "mako";
    desktop.notifications.bar.icons = {
      idle = "✉";
      unread = "!";
      dnd = "";
    };
  } { package = fakeBar; };
  # ...with the daemon on but a bar built without the push module: a
  # warning names the missing feature and the table/layout entry are left
  # out (pinned in `_notifPins`).
  # The stand-in bar is a plain derivation, so it gains the `.override`
  # the features option asks of a real package (returning itself: only
  # the option plumbing is under test here, not a rebuild).
  hmDeskBarNoPush =
    evalHomeDesktopWith [ ]
      {
        enable = true;
        package = fakePkg;
        wallpaper.package = fakeBg;
        desktop.enable = true;
        look = "linen";
      }
      {
        package = fakeBar // {
          override =
            {
              buildNoDefaultFeatures ? false,
              buildFeatures ? [ ],
            }:
            fakeBar;
        };
        features = [ "clock" ];
      };

  # --- eval-time structural pins (fail `nix flake check` at eval) ---
  #
  # Note on what these prove: standalone `lib.evalModules` COLLECTS
  # `config.assertions` but does not enforce them (enforcement is the
  # host module system's job -- real `nixos-rebuild` / `home-manager
  # switch` fail loudly on a false one). So instead of relying on
  # enforcement, the pins below assert directly on the collected values:
  # every configuration under test must have all assertions true, and
  # the known-bad combination (session entry with no package) must have
  # a false one. Verified manually that the false assertions carry the
  # helpful messages (see the resolved ticket's evidence record).
  allAssertionsHold = cfg: lib.all (a: a.assertion) cfg.assertions;

  _pins = [
    (
      assert allAssertionsHold hmEmpty.config;
      true
    )
    (
      assert allAssertionsHold hmFull.config;
      true
    )
    (
      assert allAssertionsHold hmOff.config;
      true
    )
    (
      assert allAssertionsHold hmNoPortals.config;
      true
    )
    (
      assert allAssertionsHold hmRelocated.config;
      true
    )
    (
      assert allAssertionsHold osBin.config;
      true
    )
    (
      assert allAssertionsHold osSession.config;
      true
    )
    (
      assert allAssertionsHold osSessionCmd.config;
      true
    )
    (
      assert allAssertionsHold osSessionWrapper.config;
      true
    )
    (
      assert allAssertionsHold osSessionQuoting.config;
      true
    )
    (
      assert allAssertionsHold osCmdNoSession.config;
      true
    )
    (
      assert allAssertionsHold osOff.config;
      true
    )
    # Session entry with no package is refused (both assertions false).
    (
      assert
        !allAssertionsHold
          (evalNixos {
            enable = true;
            session.enable = true;
          }).config;
      true
    )
    # ...likewise with a command set: no package still refuses, so a
    # wrapper-shaped command never renders a broken entry on its own.
    (
      assert
        !allAssertionsHold
          (evalNixos {
            enable = true;
            session.enable = true;
            session.command = "${sessionWrapper}/bin/scoot-session";
          }).config;
      true
    )
    # An explicitly empty command is refused (it would render an empty
    # `Exec=` that fails at the greeter, not at eval).
    (
      assert
        !allAssertionsHold
          (evalNixos {
            enable = true;
            package = fakePkg;
            session.enable = true;
            session.command = "";
          }).config;
      true
    )
    # ...and so is a whitespace-only one (it would render an `Exec=`
    # of nothing but blanks that fails the same way).
    (
      assert
        !allAssertionsHold
          (evalNixos {
            enable = true;
            package = fakePkg;
            session.enable = true;
            session.command = "   ";
          }).config;
      true
    )
    # enable=false manages nothing on either side.
    (
      assert hmOff.config.xdg.configFile == { };
      true
    )
    (
      assert hmOff.config.home.packages == [ ];
      true
    )
    (
      assert osOff.config.environment.systemPackages == [ ];
      true
    )
    (
      assert osOff.config.services.displayManager.sessionPackages == [ ];
      true
    )

    # The session entry is additive: default session untouched...
    (
      assert osSession.config.services.displayManager.defaultSession == null;
      true
    )
    # ...whatever the command (a custom Exec line never pre-selects or
    # auto-runs anything either -- the never-strand rule holds for the
    # wrapper shape too)...
    (
      assert osSessionCmd.config.services.displayManager.defaultSession == null;
      true
    )
    (
      assert osSessionWrapper.config.services.displayManager.defaultSession == null;
      true
    )
    # ...exactly one session package added...
    (
      assert builtins.length osSession.config.services.displayManager.sessionPackages == 1;
      true
    )
    # ...carrying the `providedSessions` nixpkgs' sessionPackages
    # option demands of every element (rejected at eval without it).
    (
      assert
        (builtins.head osSession.config.services.displayManager.sessionPackages).providedSessions
        == [ "scoot" ];
      true
    )
    # ...and nothing added when the session entry stays off.
    (
      assert osBin.config.services.displayManager.sessionPackages == [ ];
      true
    )
    # ...including when a command is set but the entry stays off.
    (
      assert osCmdNoSession.config.services.displayManager.sessionPackages == [ ];
      true
    )

    # The launcher's units ride with the entry: all three installed...
    (
      assert osSession.config.systemd.user.units ? "scoot.service";
      true
    )
    (
      assert osSession.config.systemd.user.units ? "scoot-session.target";
      true
    )
    (
      assert osSession.config.systemd.user.units ? "scoot-shutdown.target";
      true
    )
    # ...the service bound to the session target it stops with, and to
    # no graphical target (starting the service must not pull the
    # session in: the launcher starts `scoot-session.target` past the
    # display import, and anything binding the graphical target at
    # fork time reintroduces the skipped-`ConditionEnvironment` bug)...
    (
      assert lib.hasInfix "PartOf=scoot-session.target" sessionServiceText;
      true
    )
    # ...and to no graphical target: only exact directive lines count
    # (the comments discuss the target they deliberately do not bind).
    (
      assert !(builtins.elem "BindsTo=graphical-session.target" sessionServiceLines);
      true
    )
    (
      assert !(builtins.elem "Before=graphical-session.target" sessionServiceLines);
      true
    )
    # ...the session target pulling in the graphical target once the
    # launcher starts it (a requirement dependency: starting the
    # session target starts the graphical one, which is how a
    # `RefuseManualStart=yes` target is reached at all)...
    (
      assert lib.hasInfix "BindsTo=graphical-session.target" sessionTargetText;
      true
    )
    # ...launching this package's binary on `--tty` (the same build the
    # entry names, wrapper included)...
    (
      assert contains "ExecStart=${fakePkg}/bin/scoot --tty" sessionServiceText;
      true
    )
    # ...and the shutdown target conflicting every session target away
    # (which is what stops the compositor through `PartOf`, and the
    # session-bound units through theirs, when scoot exits).
    (
      assert lib.hasInfix "Conflicts=scoot-session.target graphical-session.target" sessionShutdownText;
      true
    )
    # ...while no entry means no units either (a command with the entry
    # off, or scoot off entirely).
    (
      assert osBin.config.systemd.user.units == { };
      true
    )
    (
      assert osCmdNoSession.config.systemd.user.units == { };
      true
    )
    (
      assert osOff.config.systemd.user.units == { };
      true
    )

    # Portals file present by default, absent when opted out.
    (
      assert hmEmpty.config.xdg.configFile ? "xdg-desktop-portal/scoot-portals.conf";
      true
    )
    (
      assert !(hmNoPortals.config.xdg.configFile ? "xdg-desktop-portal/scoot-portals.conf");
      true
    )

    # The session script follows the config: a relocated config carries
    # its script beside it, with nothing left at the default path...
    (
      assert hmRelocated.config.xdg.configFile ? "myscoot/session.sh";
      true
    )
    (
      assert !(hmRelocated.config.xdg.configFile ? "scoot/session.sh");
      true
    )
    # ...while the default config keeps the default script path.
    (
      assert hmFull.config.xdg.configFile ? "scoot/session.sh";
      true
    )

    # --- scootbg ([wallpaper]) ---
    # NixOS: on with `enable`, the package installed beside scoot.
    (
      assert allAssertionsHold osWallOn.config;
      true
    )
    (
      assert osWallOn.config.programs.scoot.wallpaper.enable;
      true
    )
    (
      assert
        sorted osWallOn.config.environment.systemPackages == sorted [
          fakePkg
          fakeBg
        ];
      true
    )
    # ...off: nothing of scootbg, and no package needed.
    (
      assert allAssertionsHold osWallOff.config;
      true
    )
    (
      assert drvs osWallOff.config.environment.systemPackages == drvs [ fakePkg ];
      true
    )
    # ...follows `enable`: off with scoot off.
    (
      assert !osOff.config.programs.scoot.wallpaper.enable;
      true
    )
    # ...on its own, without scoot.
    (
      assert allAssertionsHold osWallOnly.config;
      true
    )
    (
      assert drvs osWallOnly.config.environment.systemPackages == drvs [ fakeBg ];
      true
    )
    # ...direct module, no overlay, no package: off by default, every
    # assertion holds, only scoot installed (N4, review of PR #297)...
    (
      assert !osWallNoPkg.config.programs.scoot.wallpaper.enable;
      true
    )
    (
      assert allAssertionsHold osWallNoPkg.config;
      true
    )
    (
      assert drvs osWallNoPkg.config.environment.systemPackages == drvs [ fakePkg ];
      true
    )
    # ...and enabled explicitly with no package: exactly one failing
    # assertion, naming the option to set.
    (
      assert builtins.length (failing osWallNoPkgExplicit.config) == 1;
      true
    )
    (
      assert lib.hasInfix "programs.scoot.wallpaper.package is null" (
        builtins.head (failing osWallNoPkgExplicit.config)
      );
      true
    )
    # Home-manager: a `[wallpaper]` table installs scootbg...
    (
      assert allAssertionsHold hmWall.config;
      true
    )
    (
      assert hmWall.config.programs.scoot.wallpaper.enable;
      true
    )
    (
      assert
        drvs hmWall.config.home.packages == drvs [
          fakePkg
          fakeBg
        ];
      true
    )
    (
      assert drvs hmWallOwnCommand.config.home.packages == drvs [ fakeBg ];
      true
    )
    # ...no table: nothing.
    (
      assert !hmNoWall.config.programs.scoot.wallpaper.enable;
      true
    )
    (
      assert hmNoWall.config.home.packages == [ ];
      true
    )
    # ...opted out: nothing installed.
    (
      assert hmWallOff.config.home.packages == [ ];
      true
    )
    # ...not a table: evaluates (and installs; nothing is injected).
    (
      assert drvs hmWallNotTable.config.home.packages == drvs [ fakeBg ];
      true
    )
    # ...a `{ url, hash }` image is fetched at build time (which is what
    # turns `wallpaper.enable` on and installs scootbg for it; the
    # rendered TOML below names the fetched file, while `settings` keeps
    # the user's value verbatim until render)...
    (
      assert allAssertionsHold hmWallUrl.config;
      true
    )
    (
      assert hmWallUrl.config.programs.scoot.wallpaper.enable;
      true
    )
    # ...and a set without string `url` and `hash` never renders.
    (
      assert !(allAssertionsHold hmWallUrlBad.config);
      true
    )
    # ...and a per-output `{ url, hash }` image is fetched at build time
    # too (the rendered TOML below names the fetched file).
    (
      assert allAssertionsHold hmWallPerOutputUrl.config;
      true
    )
    (
      assert hmWallPerOutputUrl.config.programs.scoot.wallpaper.enable;
      true
    )

    # --- Stylix synthesis (`programs.scoot.stylix`) ---
    # On: the declared default is the synthesized `stylix` look, the
    # catalog installs it beside the configs, and no settings carry
    # Stylix (a value set there is the user's alone).
    (
      assert allAssertionsHold hmStylix.config;
      true
    )
    (
      assert hmStylix.config.programs.scoot.look == "stylix";
      true
    )
    (
      assert hmStylix.config.programs.scoot.settings == { };
      true
    )
    (
      assert hmStylix.config.xdg.dataFile ? "scoot/looks/stylix";
      true
    )
    # The `stylix` look's compositor colors equal today's leaves (the
    # focused ring `base0D`, every other ring `base03`, the background
    # `base00` -- what Stylix's own sway, hyprland and river targets
    # use), over the null base (no `extends` without the profile).
    (
      assert
        hmStylix.config.programs.scoot.stylix.theme.appearance == {
          background_color = "#101010";
          focus_ring_active_color = "#0000ff";
          focus_ring_inactive_color = "#303030";
        };
      true
    )
    # ...and its bar tokens equal today's six (background `base00`,
    # foreground `base05`, accent and hover `base0D`, dim `base03`,
    # urgent `base08`).
    (
      assert
        hmStylix.config.programs.scoot.stylix.theme.barColors == {
          background = "#101010";
          foreground = "#e0e0e0";
          accent = "#0000ff";
          hover = "#0000ff";
          dim = "#303030";
          urgent = "#ff0000";
        };
      true
    )
    # ...dark by the luma rule (`either` over a dark background
    # against light text), with the Stylix faces (sans for UI).
    (
      assert hmStylix.config.programs.scoot.stylix.theme.isDark;
      true
    )
    (
      assert
        hmStylix.config.programs.scoot.stylix.theme.fonts == {
          ui = "DejaVu Sans";
          sans = "DejaVu Sans";
          mono = "DejaVu Sans Mono";
        };
      true
    )
    # ...while an explicit light polarity resolves light even for a
    # dark palette.
    (
      assert !hmStylixLight.config.programs.scoot.stylix.theme.isDark;
      true
    )
    (
      assert hmStylixLight.config.programs.scoot.look == "stylix";
      true
    )
    # Either switch off is as if Stylix were absent: the default stays
    # null and no `stylix` look installs.
    (
      assert hmStylixDisabled.config.programs.scoot.look == null;
      true
    )
    (
      assert !(hmStylixDisabled.config.xdg.dataFile ? "scoot/looks/stylix");
      true
    )
    (
      assert !(hmStylixDisabled.config.xdg.configFile ? "scoot/look-stylix-targets");
      true
    )
    (
      assert hmStylixOptOut.config.programs.scoot.look == null;
      true
    )
    (
      assert !(hmStylixOptOut.config.xdg.dataFile ? "scoot/looks/stylix");
      true
    )
    # The install carries the Stylix font packages (sans and mono,
    # unique: one store path) beside scoot -- but never the cursor
    # package, which Stylix's own cursor target owns, and no scootbg
    # (no `[wallpaper]` settings exist for it to serve).
    (
      assert
        sorted hmStylix.config.home.packages == sorted [
          fakePkg
          pkgs.dejavu_fonts.minimal
        ];
      true
    )
    # A user value beside the synthesis still renders as written (it
    # is the user's own file, above any look), while the rest of the
    # table stays absent -- the look, not settings, carries the theme.
    (
      assert
        (evalHomeStylix { } {
          enable = true;
          settings.appearance.focus_ring_active_color = "#abcdef";
        }).config.programs.scoot.settings.appearance.focus_ring_active_color == "#abcdef";
      true
    )
    (
      assert
        (evalHomeStylix { } {
          enable = true;
          settings.wallpaper.color = "#101014";
          stylix.wallpaper.enable = false;
        }).config.programs.scoot.settings == {
          wallpaper = {
            color = "#101014";
          };
        };
      true
    )
    # No cursor set: the synthesis stays, without the cursor half (the
    # theme carries no cursor from Stylix either way -- the cursor
    # files are never installed here).
    (
      assert hmStylixNoCursor.config.programs.scoot.look == "stylix";
      true
    )
    # No image set: the synthesis stays, without the image half.
    (
      assert hmStylixNoImage.config.programs.scoot.look == "stylix";
      true
    )
    # `stylix.wallpaper.enable = false` leaves the image out even with
    # one set, while the palette stays Stylix's...
    (
      assert hmStylixWallpaperOff.config.programs.scoot.look == "stylix";
      true
    )
    (
      assert hmStylixWallpaperOff.config.programs.scoot.stylix.theme.barColors.background == "#101010";
      true
    )
    # ...and a non-default scaling mode reaches the synthesis (the
    # derivation input pins it field by field below).
    (
      assert hmStylixTile.config.programs.scoot.look == "stylix";
      true
    )
    # The trap resolved: a user color with Stylix's image set and the
    # wallpaper half off is just the color (no image beside it), and
    # no appearance keys leak into settings.
    (
      assert hmStylixColor.config.programs.scoot.settings.wallpaper == { color = "#101014"; };
      true
    )
    (
      assert !(hmStylixColor.config.programs.scoot.settings ? appearance);
      true
    )
    # D14: the targets file lists the owning Stylix targets, one app
    # per line -- and stays empty with none on.
    (
      assert hmStylixTargets.config.xdg.configFile."scoot/look-stylix-targets".text == "gtk\nfoot";
      true
    )
    (
      assert hmStylix.config.xdg.configFile."scoot/look-stylix-targets".text == "";
      true
    )
    # The pure mapping, pinned field by field through `fromJSON` (the
    # derivation input `scoot-look import-base16` reads): every slot
    # echoes, the faces/sizes/opacities/cursor/image/mode land under
    # their keys, and polarity is explicit.
    (
      assert
        builtins.fromJSON stylixSynthFull.json == {
          name = "stylix";
          title = "Stylix";
          description = "The Stylix palette as a scoot look.";
          polarity = "dark";
          base00 = "#101010";
          base01 = "#1c1c1c";
          base02 = "#2a2a2a";
          base03 = "#303030";
          base04 = "#4a4a4a";
          base05 = "#e0e0e0";
          base06 = "#ececec";
          base07 = "#f5f5f5";
          base08 = "#ff0000";
          base09 = "#ff8800";
          base0A = "#ffee00";
          base0B = "#00dd00";
          base0C = "#00dddd";
          base0D = "#0000ff";
          base0E = "#cc00cc";
          base0F = "#885522";
          fonts = {
            sansSerif = "DejaVu Sans";
            monospace = "DejaVu Sans Mono";
          };
          sizes = {
            desktop = 10;
            popups = 9;
            applications = 12;
            terminal = 11;
          };
          opacity = {
            popups = 0.8;
            terminal = 0.9;
          };
          cursor = {
            name = "Vanilla-DMZ";
            size = 24;
          };
          image = "wallpaper.png";
          imageScalingMode = "tile";
        };
      true
    )
    (
      assert stylixSynthFull.imageFile == "wallpaper.png";
      true
    )
    (
      assert
        stylixSynthFull.fontPackages == [
          "/store/sans"
          "/store/mono"
        ];
      true
    )
    (
      assert stylixSynthFull.hasWallpaper;
      true
    )
    # ...without an image or cursor, and over a base: no image keys,
    # no wallpaper, the palette over the base's static leaves.
    (
      assert !(builtins.fromJSON stylixSynthBase.json ? image);
      true
    )
    (
      assert !(builtins.fromJSON stylixSynthBase.json ? cursor);
      true
    )
    (
      assert stylixSynthBase.imageFile == null;
      true
    )
    (
      assert !stylixSynthBase.hasWallpaper;
      true
    )
    (
      assert stylixSynthBase.themeLook.appearance.background_color == "#101010";
      true
    )
    (
      assert stylixSynthBase.themeLook.barColors.hover == "#0000ff";
      true
    )
    (
      assert !stylixSynthBase.themeLook.isDark;
      true
    )
    (
      assert stylixSynthBase.themeLook.nightTemp == defaultShippedLook.nightTemp;
      true
    )
    # ...a missing slot and a bad image suffix each refuse loudly...
    (
      assert !(builtins.tryEval stylixSynthMissingSlot.json).success;
      true
    )
    (
      assert !(builtins.tryEval stylixSynthBadImage.json).success;
      true
    )
    # ...while out-of-range numbers clamp (200pt to 192, 0pt to 4,
    # 1.5 opacity to 1.0, cursor 300 to 256) instead of refusing.
    (
      assert
        let
          got = builtins.fromJSON stylixSynthClamped.json;
        in
        got.sizes == {
          desktop = 192;
          popups = 4;
          applications = 12;
          terminal = 11;
        }
        &&
          got.opacity == {
            popups = 1.0;
            terminal = 0.9;
          }
        &&
          got.cursor == {
            name = "Vanilla-DMZ";
            size = 256;
          }
        && !(got ? image);
      true
    )
    # ...while non-grammar companion names (a non-Latin face, an
    # injection-shaped cursor name) are left out with a warning
    # instead of refusing: no `sansSerif` key, the cursor keeps its
    # size without the name, and the theme falls back to DejaVu.
    (
      assert
        let
          got = builtins.fromJSON stylixSynthNonLatin.json;
        in
        !(got.fonts ? sansSerif)
        && got.fonts.monospace == "DejaVu Sans Mono"
        && got.cursor == { size = 24; }
        &&
          stylixSynthNonLatin.themeLook.fonts == {
            ui = "DejaVu Sans";
            sans = "DejaVu Sans";
            mono = "DejaVu Sans Mono";
          };
      true
    )
    # ...and through the module the synthesis stays: the declared
    # default is still `stylix`, the evaluation holds, and the face
    # falls back to DejaVu.
    (
      assert allAssertionsHold hmStylixNonLatin.config;
      true
    )
    (
      assert hmStylixNonLatin.config.programs.scoot.look == "stylix";
      true
    )
    (
      assert hmStylixNonLatin.config.programs.scoot.stylix.theme.fonts.sans == "DejaVu Sans";
      true
    )
    # M1: a literal `stylix` in `looks` with synthesis off refuses
    # loudly instead of vanishing (before the synthesis that string
    # threw "unknown shipped look").
    (
      assert !stylixLiteralOff.success;
      true
    )

    # Look packs: a directory of looks expands to one entry per look
    # directory (sorted), a single look directory stays one entry, and
    # the pack beside shipped names and single entries composes.
    (
      assert
        packNames [ ./test-looks ] == [
          "greeter-oak"
          "greeter-pine"
          "my-green"
        ];
      true
    )
    (
      assert packNames [ ./test-looks/my-green ] == [ "my-green" ];
      true
    )
    (
      assert
        packNames [
          "afterglow"
          ./test-looks
          ./test-looks/my-green
        ] == [
          "afterglow"
          "greeter-oak"
          "greeter-pine"
          "my-green"
        ];
      true
    )
    # A context-free absolute path string is a pack too.
    (
      assert
        packNames [ (toString ./test-looks) ] == [
          "greeter-oak"
          "greeter-pine"
          "my-green"
        ];
      true
    )
    # A string carrying store-path context (what `"${inputs.foo}/looks"`
    # and `inputs.foo + "/looks"` give; a path interpolated into a
    # string copies to the store and gives the same thing) is a pack,
    # a single look and a source for the other readers, and keeps its
    # context: that context is what makes the source a build input.
    (
      assert builtins.hasContext ctxPack;
      assert
        packNames [ ctxPack ] == [
          "greeter-oak"
          "greeter-pine"
          "my-green"
        ];
      assert packNames [ "${ctxPack}/my-green" ] == [ "my-green" ];
      assert packNames [ (ctxPack + "/my-green") ] == [ "my-green" ];
      assert
        packNames [
          "afterglow"
          ctxPack
          "${ctxPack}/my-green"
        ] == [
          "afterglow"
          "greeter-oak"
          "greeter-pine"
          "my-green"
        ];
      true
    )
    (
      let
        entry = builtins.head (packLib.mkEntries [ "${ctxPack}/my-green" ]);
      in
      assert builtins.hasContext entry.src;
      assert builtins.elem (builtins.unsafeDiscardStringContext ctxPack) (
        builtins.attrNames (builtins.getContext entry.src)
      );
      true
    )
    # The same refusals hold for a string with context.
    (
      assert packRefused [ "${ctxPackEmpty}" ];
      true
    )
    # Files and dot-directories in a pack are skipped.
    (
      assert packNames [ ./test-look-packs/skips ] == [ "pack-real" ];
      true
    )
    # Refusals: a name two sources share (inside one pack, against a
    # shipped name, against a single entry), a subdirectory that is not
    # a look, an empty pack, and a pack look with a bad name.
    (
      assert packRefused [ ./test-look-packs/dup ];
      true
    )
    (
      assert packRefused [
        "afterglow"
        ./test-look-packs/shadow
      ];
      true
    )
    (
      assert packRefused [
        ./test-look-packs/shadow
        "afterglow"
      ];
      true
    )
    (
      assert packRefused [
        ./test-look-packs/dup/one
        ./test-look-packs/dup
      ];
      true
    )
    (
      assert packRefused [ ./test-look-packs/notlook ];
      true
    )
    (
      assert packRefused [ ./test-look-packs/empty ];
      true
    )
    (
      assert packRefused [ ./test-look-packs/badname ];
      true
    )
    # A symlink in a pack refuses loudly (also when it is all the pack
    # holds), rather than vanishing.
    (
      assert packRefused [ ./test-look-packs/symlink ];
      true
    )
    (
      assert packRefused [ ./test-look-packs/symlinkonly ];
      true
    )
    # A collision between two single entries stays first-wins even
    # when a pack sits in the same list.
    (
      assert
        packNames [
          ./test-look-packs/skips
          ./test-look-packs/dup/one
          ./test-look-packs/dup/two
        ] == [
          "pack-real"
          "twin"
        ];
      true
    )
    # Without a pack the first-wins rule is unchanged.
    (
      assert
        packNames [
          "linen"
          ../looks/linen
        ] == [ "linen" ];
      true
    )
    # A look listed beside the pack that holds it is no collision.
    (
      assert
        packNames [
          ./test-looks/my-green
          ./test-looks
        ] == [
          "my-green"
          "greeter-oak"
          "greeter-pine"
        ];
      true
    )
    # The repo's own `lookPacks.shipped` output expands to the shipped
    # looks.
    (
      assert packNames [ ../looks ] == packLib.shippedNames;
      true
    )

    # The representable-but-wrong scoot type (a string for `gap`)
    # type-checks: the refusal happens at session start, fail-safe
    # (whole file discarded for defaults, session still boots) -- NOT
    # as a build-time TOML error. The `wrongTypeToml` content check
    # below proves it renders.
    (
      assert tomlFormat.type.check { layout.gap = "wide"; };
      true
    )
  ];

  # The flake's own outputs, when evaluated from flake.nix.
  _flakePins =
    lib.optionals withFlake [
      (
        assert allAssertionsHold hmFlake.config;
        true
      )
      # The add-on look evergreen: in the overlay only, marked unfree but
      # redistributable (its photo's Unsplash License), so nixpkgs' default
      # config refuses it and `allowUnfree` builds it, with the look at
      # share/scoot/looks/evergreen.
      (
        assert overlaid ? scoot-look-evergreen;
        assert isUnfree overlaid.scoot-look-evergreen;
        assert lib.all (l: l.redistributable or true) overlaid.scoot-look-evergreen.meta.license;
        assert !(builtins.tryEval overlaid.scoot-look-evergreen.drvPath).success;
        assert (builtins.tryEval unfreeOverlaid.scoot-look-evergreen.drvPath).success;
        true
      )
      # ...never a `packages` output, and the only unfree `packages`
      # output is the docs site (below): the default package set (and the
      # ISO built from it) stays free.
      (
        assert !(built ? scoot-look-evergreen);
        assert
          lib.attrNames (lib.filterAttrs (_: isUnfree) built) == lib.optional (built ? docs-site) "docs-site";
        true
      )
      # The docs site is a package on x86_64-linux alone: its pnpm deps
      # hashes are that system's (nix/docs-site.nix).
      (
        assert (built ? docs-site) == (system == "x86_64-linux");
        true
      )
      # The allowance is the Unsplash License alone: any other unfree
      # licence, alone or beside it, is refused.
      (
        assert allowUnsplashOnly (withLicense unsplashLicense);
        assert allowUnsplashOnly (withLicense [
          lib.licenses.mit
          unsplashLicense
        ]);
        assert !(allowUnsplashOnly (withLicense lib.licenses.unfreeRedistributable));
        assert !(allowUnsplashOnly (withLicense lib.licenses.unfree));
        assert
          !(allowUnsplashOnly (withLicense [
            unsplashLicense
            lib.licenses.unfreeRedistributable
          ]));
        # A look-alike with Unsplash's name but other terms is not it.
        assert !(allowUnsplashOnly (withLicense (unsplashLicense // { redistributable = false; })));
        true
      )
    ]
    ++ lib.optionals (withFlake && built ? docs-site) [
      # The docs site declares every licence it carries: MIT, the shipped
      # looks' wallpaper licences and the Unsplash License of the evergreen
      # screenshots (NOTICE), so nixpkgs counts it unfree, redistributable.
      (
        assert
          lib.sort lib.lessThan (map (l: l.shortName) (lib.toList built.docs-site.meta.license))
          == lib.sort lib.lessThan [
            lib.licenses.mit.shortName
            lib.licenses.cc-by-40.shortName
            lib.licenses.cc0.shortName
            unsplashLicense.shortName
          ];
        assert builtins.elem unsplashLicense (lib.toList built.docs-site.meta.license);
        assert isUnfree built.docs-site;
        assert lib.all (l: l.redistributable or true) (lib.toList built.docs-site.meta.license);
        true
      )
      # ...and still evaluates from the flake with no `allowUnfree`: the
      # flake allows exactly that licence for it, so CI's Docs site job, the
      # deploy and `nix flake check` build it as before. The lab it serves
      # stays free.
      (
        assert (builtins.tryEval built.docs-site.drvPath).success;
        assert (builtins.tryEval built.docs-site.lab.drvPath).success;
        assert !(isUnfree built.docs-site.lab);
        true
      )
      # Built from a package set without the allowance (nixpkgs' default
      # config), the docs site is refused like any unfree package.
      (
        assert
          !(builtins.tryEval (pkgs.callPackage ./docs-site.nix { design-lab = built.docs-site.lab; }).drvPath)
          .success;
        true
      )
    ]
    ++ lib.optionals withFlake [
      # ...never a shipped look: the module default (every shipped look)
      # and `lookPacks.shipped` (../looks) leave it out.
      (
        assert !(builtins.elem "evergreen" packLib.shippedNames);
        assert !(builtins.elem "evergreen" (packNames [ ../looks ]));
        true
      )
      # `programs.scoot.looks` takes the add-on package as its look: allowed
      # unfree, it is the look `evergreen`; refused, the evaluation fails
      # (nixpkgs' unfree refusal, naming the package); any other package
      # refuses.
      (
        assert packNames [ (lookItem unfreeOverlaid.scoot-look-evergreen) ] == [ "evergreen" ];
        assert !(builtins.tryEval (lookItem overlaid.scoot-look-evergreen)).success;
        assert !(builtins.tryEval (lookItem pkgs.hello)).success;
        true
      )
    ]
    # NixOS is Linux: on this check's Darwin run there is no scootbg to
    # install, and no NixOS to install it on.
    ++ lib.optionals (withFlake && isLinux) [
      # A home-manager user who adds evergreen beside a shipped look and
      # picks it: every assertion holds and the declared look is evergreen.
      # Linux only, like the desktop pins: it turns the desktop on, whose
      # assertions fail on Darwin (the local-only aarch64-darwin
      # `nix flake check` run).
      (
        assert allAssertionsHold hmAddon.config;
        assert hmAddon.config.programs.scoot.look == "evergreen";
        true
      )
      # A flake NixOS consumer who only sets `enable`: scoot and scootbg,
      # the flake's own builds, and every assertion holds.
      # Merely importing the module into a real NixOS evaluates (the
      # M2's shape: imported, nothing enabled), and the greeter wires
      # nixpkgs' own greetd and ReGreet there, not only in the stubs.
      (
        assert !osRealImported.config.programs.scoot.enable;
        assert !osRealImported.config.services.greetd.enable;
        true
      )
      (
        assert osRealGreeter.config.services.displayManager.regreet.enable;
        assert osRealGreeter.config.services.greetd.enable;
        assert osRealGreeter.config.systemd.user.units ? "scoot.service";
        assert osRealGreeter.config.systemd.user.units ? "scoot-session.target";
        # The one-screen cage default holds in a real NixOS evaluation
        # too, not only against the stubs.
        assert
          osRealGreeter.config.services.displayManager.regreet.cageArgs == [
            "-s"
            "-d"
            "-m"
            "last"
          ];
        # The greeter's session cleanup holds there too, and renders
        # into logind.conf (the freeform `KillOnlyUsers` list as one
        # `greeter` line).
        assert osRealGreeter.config.services.logind.settings.Login.KillUserProcesses == true;
        assert osRealGreeter.config.services.logind.settings.Login.KillOnlyUsers == [ "greeter" ];
        assert lib.hasInfix "KillOnlyUsers=greeter"
          osRealGreeter.config.environment.etc."systemd/logind.conf".text;
        # ...and the switch reload hook rides with it: the unit carries
        # the settings' identity, bound to this evaluation's settings
        # (not a constant), so a switch that changes them HUPs logind.
        assert
          osRealGreeter.config.systemd.services.systemd-logind.unitConfig."X-ScootLogindSettings"
          == builtins.hashString "sha256" (
            builtins.toJSON osRealGreeter.config.services.logind.settings.Login
          );
        true
      )
      # The profile's idle half in a real NixOS evaluation too: the
      # docked-lid rule on the canonical logind path, the locker's PAM
      # service, the tools installed -- and still no default session.
      # (No `allAssertionsHold`: a bare `eval-config.nix` always carries
      # the generic no-filesystem/no-bootloader failures, the way
      # `osRealGreeter` shows; the stubs above are where every
      # assertion is held.)
      (
        assert osRealIdle.config.services.logind.settings.Login.HandleLidSwitchDocked == "lock";
        assert osRealIdle.config.security.pam.services ? swaylock;
        assert osRealIdle.config.security.pam.services ? scootlock;
        assert osRealIdle.config.services.displayManager.defaultSession == null;
        assert lib.any (p: (p.pname or "") == "swayidle") osRealIdle.config.environment.systemPackages;
        assert lib.any (p: (p.pname or "") == "scootlock") osRealIdle.config.environment.systemPackages;
        true
      )
      # The policy's power half in a real NixOS evaluation too: the
      # profiles daemon enabled, low-battery suspend through UPower's
      # own options, the lid actions on the canonical logind path, the
      # charge service, timer and udev rules merged with nixpkgs' own
      # -- and still no default session. (Same `allAssertionsHold`
      # caveat as above.)
      (
        assert osRealPower.config.services.power-profiles-daemon.enable;
        assert osRealPower.config.services.upower.enable;
        assert osRealPower.config.services.upower.percentageAction == 2;
        assert osRealPower.config.services.upower.criticalPowerAction == "Suspend";
        assert osRealPower.config.services.logind.settings.Login.HandleLidSwitch == "suspend";
        assert osRealPower.config.services.logind.settings.Login.HandleLidSwitchDocked == "lock";
        assert osRealPower.config.services.logind.settings.Login.KillUserProcesses == false;
        # ...and no reload hook without the greeter (the identity key
        # rides with the greeter's cleanup, not with the module).
        assert !(osRealPower.config.systemd.services.systemd-logind.unitConfig ? "X-ScootLogindSettings");
        assert osRealPower.config.systemd.services ? scoot-charge-sync;
        assert osRealPower.config.systemd.timers ? scoot-charge-sync;
        assert lib.hasInfix "charge_control_end_threshold" osRealPower.config.services.udev.extraRules;
        assert osRealPower.config.services.displayManager.defaultSession == null;
        assert lib.any (
          p: (p.pname or "") == "power-profiles-daemon"
        ) osRealPower.config.environment.systemPackages;
        true
      )
      # Greeter beside power in a real NixOS evaluation: both halves'
      # logind keys present together (the cleanup pair plus the lid
      # actions) and all rendered into logind.conf -- the two switches
      # compose, neither shadows the other.
      (
        assert osRealGreeterPower.config.services.logind.settings.Login.KillUserProcesses == true;
        assert osRealGreeterPower.config.services.logind.settings.Login.KillOnlyUsers == [ "greeter" ];
        assert osRealGreeterPower.config.services.logind.settings.Login.HandleLidSwitch == "suspend";
        assert osRealGreeterPower.config.services.logind.settings.Login.HandleLidSwitchDocked == "lock";
        assert lib.hasInfix "KillOnlyUsers=greeter"
          osRealGreeterPower.config.environment.etc."systemd/logind.conf".text;
        assert lib.hasInfix "KillUserProcesses=true"
          osRealGreeterPower.config.environment.etc."systemd/logind.conf".text;
        assert lib.hasInfix "HandleLidSwitch=suspend"
          osRealGreeterPower.config.environment.etc."systemd/logind.conf".text;
        assert lib.hasInfix "HandleLidSwitchDocked=lock"
          osRealGreeterPower.config.environment.etc."systemd/logind.conf".text;
        true
      )
      # The auth/secrets pair in a real NixOS evaluation beside the
      # greeter: the authority on, the keyring's D-Bus files and
      # wrapper present, and the unlock pair merged into greetd's own
      # stacks beside its `login` substack (each ten past it) -- while
      # the `login` service keeps no active keyring rule (the change
      # is confined to greetd). (Same `allAssertionsHold` caveat as
      # above.)
      (
        assert osRealAuth.config.security.polkit.enable;
        assert osRealAuth.config.services.greetd.enable;
        assert
          osRealAuth.config.security.pam.services.greetd.rules.auth.gnome_keyring.control == "optional";
        assert lib.hasInfix "pam_gnome_keyring"
          osRealAuth.config.security.pam.services.greetd.rules.auth.gnome_keyring.modulePath;
        assert
          osRealAuth.config.security.pam.services.greetd.rules.auth.gnome_keyring.order
          == osRealAuth.config.security.pam.services.greetd.rules.auth.login.order + 10;
        assert
          osRealAuth.config.security.pam.services.greetd.rules.session.gnome_keyring.control == "optional";
        assert
          osRealAuth.config.security.pam.services.greetd.rules.session.gnome_keyring.settings.auto_start
          == true;
        assert
          osRealAuth.config.security.pam.services.greetd.rules.session.gnome_keyring.order
          == osRealAuth.config.security.pam.services.greetd.rules.session.login.order + 10;
        assert
          !((osRealAuth.config.security.pam.services.login.rules.auth.gnome_keyring or { }).enable or false);
        assert
          !((osRealAuth.config.security.pam.services.login.rules.session.gnome_keyring or { }).enable or false
          );
        assert lib.any (p: (p.pname or "") == "polkit-gnome") osRealAuth.config.environment.systemPackages;
        assert lib.any (p: (p.pname or "") == "gnome-keyring") osRealAuth.config.environment.systemPackages;
        true
      )
      # ...and without the greeter the PAM pair stays out (no login
      # path, no stack to extend): the idle evaluation above enables
      # no greetd, so greetd's service owns no active keyring rule
      # there (nixpkgs' own template carries the rule name disabled
      # on every default-rules service -- the pin checks `enable`,
      # not presence).
      (
        assert
          !(((osRealIdle.config.security.pam.services.greetd or { }).rules.auth.gnome_keyring or { }).enable
            or false
          );
        true
      )
      # System dconf (nixpkgs' own module): on with the profile and a
      # look, so home-manager's dconf activation can land the look's
      # `color-scheme` -- the service really on the bus -- while a
      # user's plain `false` wins, and scoot without the profile
      # leaves it alone.
      (
        assert osRealDconf.config.programs.dconf.enable;
        assert lib.any (p: (p.pname or "") == "dconf") osRealDconf.config.services.dbus.packages;
        assert !osRealDconfOff.config.programs.dconf.enable;
        assert !osRealNoProfile.config.programs.dconf.enable;
        true
      )
      # The system look catalog reaches the runtime against real
      # nixpkgs modules too (not just the stubs above): the profile
      # with a look links `share/scoot` into `/run/current-system/sw`
      # (nixpkgs' own default links only its own subpaths, never this
      # one), and the declared default and its sidecar files land in
      # `/etc/scoot`.
      (
        assert builtins.elem "/share/scoot" osRealDconf.config.environment.pathsToLink;
        true
      )
      (
        assert osRealDconf.config.environment.etc."scoot/look-default".text == "linen";
        true
      )
      (
        assert osRealDconf.config.environment.etc."scoot/look-nix-claims".text == "";
        true
      )
      (
        assert osRealDconf.config.environment.etc."scoot/look-nix-targets".text == "";
        true
      )
      # The documented install configs (desktop/index.md) evaluate with
      # the profile on: the minimal NixOS desktop, the GPU-package plus
      # opt-in-greeter variant, and standalone home-manager. A renamed
      # option or a restructured profile breaks the page's snippets, so
      # it breaks here first.
      (
        assert allAssertionsHold osDocsDesktop.config;
        assert osDocsDesktop.config.programs.scoot.look == "linen";
        assert osDocsDesktop.config.programs.scoot.session.enable;
        true
      )
      (
        assert allAssertionsHold osDocsDesktopFull.config;
        assert osDocsDesktopFull.config.programs.scoot.package.drvPath == built.scoot.drvPath;
        assert osDocsDesktopFull.config.services.displayManager.regreet.enable;
        true
      )
      (
        assert allAssertionsHold hmDocsDesktop.config;
        assert hmDocsDesktop.config.programs.scoot.look == "linen";
        # The old `homeManagerModules` output is gone: no alias, no shim.
        # (Accessing it is an eval error on the flake itself; here the
        # wiring pins its absence — `flake.nix` no longer passes it in.)
        assert !(flake ? homeManagerModules);
        true
      )
      (
        assert allAssertionsHold osFlake.config;
        true
      )
      (
        assert
          sorted osFlake.config.environment.systemPackages == sorted [
            built.default
            built.scootbg
          ];
        true
      )
      (
        assert
          drvs hmFlake.config.home.packages == drvs [
            built.default
            built.scootbg
          ];
        true
      )
      # ...and the flake's own look renderer as the catalog default, on
      # both sides (the wrapper injects the same build the overlay
      # carries).
      (
        assert osFlake.config.programs.scoot.lookPackage.drvPath == built.scoot-look.drvPath;
        true
      )
      (
        assert hmFlake.config.programs.scoot.lookPackage.drvPath == built.scoot-look.drvPath;
        true
      )
      # The overlay is the flake's own builds...
      (
        assert overlaid.scootbg.drvPath == built.scootbg.drvPath;
        true
      )
      (
        assert overlaid.scoot.drvPath == built.scoot.drvPath;
        true
      )
      # No `scootctl` anywhere in the overlay: the standalone client is
      # gone, `scoot msg` is the only client.
      (
        assert !(overlaid ? scootctl);
        true
      )
      (
        assert overlaid.scootbar.drvPath == built.scootbar.drvPath;
        true
      )
      # The demo is something to run, not to build on: not in the overlay.
      (
        assert !(overlaid ? scootbar-demo);
        true
      )
      # The overlay carries the flake's own scootlaunch...
      (
        assert overlaid.scootlaunch.drvPath == built.scootlaunch.drvPath;
        true
      )
      # ...whose Cargo features are `.override` arguments that reach the
      # cargo hook: the default build names none (the crate's default,
      # SVG icons on).
      (
        assert
          !built.scootlaunch.cargoBuildNoDefaultFeatures && built.scootlaunch.cargoBuildFeatures == [ ];
        true
      )
      (
        assert lib.getExe built.scootlaunch == "${built.scootlaunch}/bin/scootlaunch";
        true
      )
      # ...and what the pure modules default to, with the daemon opted
      # in: the flake's own build behind the launcher and every menu, on
      # both sides, with every assertion holding.
      (
        assert allAssertionsHold hmOverlaidScoot.config;
        true
      )
      (
        assert
          hmOverlaidScoot.config.programs.scoot.desktop.launcher.package.drvPath == built.scootlaunch.drvPath;
        true
      )
      (
        assert
          hmOverlaidScoot.config.programs.scoot.desktop.clipboard.menuPackage.drvPath
          == built.scootlaunch.drvPath;
        true
      )
      (
        assert
          hmOverlaidScoot.config.programs.scoot.desktop.apps.network.menuPackage.drvPath
          == built.scootlaunch.drvPath;
        true
      )
      (
        assert
          hmOverlaidScoot.config.programs.scoot.desktop.capture.menuPackage.drvPath
          == built.scootlaunch.drvPath;
        true
      )
      (
        assert allAssertionsHold osOverlaidScoot.config;
        true
      )
      (
        assert
          osOverlaidScoot.config.programs.scoot.desktop.launcher.package.drvPath == built.scootlaunch.drvPath;
        true
      )
      (
        assert
          osOverlaidScoot.config.programs.scoot.desktop.clipboard.menuPackage.drvPath
          == osOverlaidScoot.config.programs.scoot.desktop.launcher.package.drvPath;
        true
      )
      (
        assert
          osOverlaidScoot.config.programs.scoot.desktop.apps.network.menuPackage.drvPath
          == osOverlaidScoot.config.programs.scoot.desktop.launcher.package.drvPath;
        true
      )
      (
        assert
          osOverlaidScoot.config.programs.scoot.desktop.apps.bluetooth.menuPackage.drvPath
          == osOverlaidScoot.config.programs.scoot.desktop.launcher.package.drvPath;
        true
      )
      (
        assert
          osOverlaidScoot.config.programs.scoot.desktop.capture.menuPackage.drvPath
          == osOverlaidScoot.config.programs.scoot.desktop.launcher.package.drvPath;
        true
      )
      (
        assert lib.any (
          p: p.drvPath == built.scootlaunch.drvPath
        ) osOverlaidScoot.config.environment.systemPackages;
        true
      )
      # By default every OS-side menu is the flake's scootlaunch (the
      # default daemon), on the same derivation both sides install.
      (
        assert
          osOverlaid.config.programs.scoot.desktop.clipboard.menuPackage.drvPath == built.scootlaunch.drvPath;
        true
      )
      (
        assert
          osOverlaid.config.programs.scoot.desktop.apps.network.menuPackage.drvPath
          == built.scootlaunch.drvPath;
        true
      )
      (
        assert
          osOverlaid.config.programs.scoot.desktop.apps.bluetooth.menuPackage.drvPath
          == built.scootlaunch.drvPath;
        true
      )
      (
        assert
          osOverlaid.config.programs.scoot.desktop.capture.menuPackage.drvPath == built.scootlaunch.drvPath;
        true
      )
      # The overlay carries the flake's own scootnotify...
      (
        assert overlaid.scootnotify.drvPath == built.scootnotify.drvPath;
        true
      )
      # ...and scootlock, which the flake wrappers make the locker's
      # package while `lock.daemon = "scootlock"` (the default; with
      # `daemon = "swaylock-effects"` nixpkgs' swaylock-effects stands)...
      (
        assert overlaid.scootlock.drvPath == built.scootlock.drvPath;
        true
      )
      (
        assert lib.getExe built.scootlock == "${built.scootlock}/bin/scootlock";
        true
      )
      (
        assert
          hmFlakeScootlock.config.programs.scoot.desktop.idle.lock.package.drvPath == built.scootlock.drvPath;
        true
      )
      (
        assert
          osFlakeScootlock.config.programs.scoot.desktop.idle.lock.package.drvPath == built.scootlock.drvPath;
        true
      )
      (
        assert osFlakeScootlock.config.security.pam.services ? scootlock;
        true
      )
      (
        assert
          !(lib.any (m: lib.hasInfix "whose program is not `scootlock`" m) (failing hmDocsDesktop.config));
        true
      )
      (
        assert
          hmDocsDesktop.config.programs.scoot.desktop.idle.lock.package.drvPath == built.scootlock.drvPath;
        true
      )
      (
        assert
          hmFlakeSwaylock.config.programs.scoot.desktop.idle.lock.package.drvPath
          == pkgs.swaylock-effects.drvPath;
        true
      )
      (
        assert lib.getExe built.scootnotify == "${built.scootnotify}/bin/scootnotify";
        true
      )
      # ...the flake's own portal backend, the same shape...
      (
        assert overlaid.scoot-globalshortcuts-portal.drvPath == built.scoot-globalshortcuts-portal.drvPath;
        true
      )
      (
        assert
          lib.getExe built.scoot-globalshortcuts-portal
          == "${built.scoot-globalshortcuts-portal}/bin/scoot-globalshortcuts-portal";
        true
      )
      # ...and what the pure modules default to, with the notify daemon
      # opted in: the flake's own build behind the slot on both sides
      # (the OS-side default follows the daemon, the #681 lesson: no
      # consumer keeps pointing at mako), with every assertion holding.
      (
        assert allAssertionsHold hmOverlaidNotify.config;
        true
      )
      (
        assert
          hmOverlaidNotify.config.programs.scoot.desktop.notifications.package.drvPath
          == built.scootnotify.drvPath;
        true
      )
      (
        assert allAssertionsHold osOverlaidNotify.config;
        true
      )
      (
        assert
          osOverlaidNotify.config.programs.scoot.desktop.notifications.package.drvPath
          == built.scootnotify.drvPath;
        true
      )
      (
        assert lib.any (
          p: p.drvPath == built.scootnotify.drvPath
        ) osOverlaidNotify.config.environment.systemPackages;
        true
      )
      # Without any daemon spelled out the overlay default is the
      # flake's own scootnotify (the default daemon), on the same
      # derivation either side alone installs.
      (
        assert
          osOverlaid.config.programs.scoot.desktop.notifications.package.drvPath == built.scootnotify.drvPath;
        true
      )
      # scootbar's Cargo features are `.override` arguments that reach the
      # cargo hook: the default build names none (the crate's default,
      # the clock), and a build without modules turns the defaults off.
      (
        assert !built.scootbar.cargoBuildNoDefaultFeatures && built.scootbar.cargoBuildFeatures == [ ];
        true
      )
      (
        assert scootbarNoModules.cargoBuildNoDefaultFeatures && scootbarNoModules.cargoBuildFeatures == [ ];
        true
      )
      (
        assert
          scootbarClockOnly.cargoBuildNoDefaultFeatures
          && scootbarClockOnly.cargoBuildFeatures == [ "clock" ];
        true
      )
      (
        assert scootbarNoModules.drvPath != built.scootbar.drvPath;
        true
      )
      # One binary named for the bar in each, and the demo runs the bare
      # build (it is a wrapper, not a second compile) with the font as a
      # separate store path; no input of `scootbar` names a font.
      (
        assert lib.getExe built.scootbar == "${built.scootbar}/bin/scootbar";
        true
      )
      (
        assert lib.getExe built.scootbar-demo == "${built.scootbar-demo}/bin/scootbar";
        true
      )
      (
        assert contains (lib.getExe built.scootbar) built.scootbar-demo.text;
        true
      )
      (
        assert contains "${pkgs.dejavu_fonts.minimal}/share/fonts/truetype/DejaVuSans.ttf"
          built.scootbar-demo.text;
        true
      )
      (
        assert lib.all (input: !(contains "font" "${input}")) (
          built.scootbar.buildInputs
          ++ built.scootbar.nativeBuildInputs
          ++ built.scootbar.propagatedBuildInputs
        );
        true
      )
      # ...and what the pure module defaults to, with no package set.
      (
        assert allAssertionsHold osOverlaid.config;
        true
      )
      (
        assert
          sorted osOverlaid.config.environment.systemPackages == sorted [
            overlaid.scoot
            overlaid.scootbg
          ];
        true
      )
    ]
    ++ lib.optionals (withFlake && !isLinux) [
      # This check run on Darwin itself: no scootbg, and the client-only
      # scoot installed.
      (
        assert hmFlake.config.programs.scoot.wallpaper.package == null;
        true
      )
      (
        assert drvs hmFlake.config.home.packages == drvs [ built.default ];
        true
      )
    ]
    ++ lib.optionals (withFlake && darwinPkgs != null) [
      # A macOS home configuration with a `[wallpaper]` table evaluates,
      # with no scootbg (Linux-only), installing the client-only scoot and
      # rendering the table as written for the Linux box it deploys to.
      (
        assert allAssertionsHold hmDarwin.config;
        true
      )
      (
        assert hmDarwin.config.programs.scoot.wallpaper.package == null;
        true
      )
      (
        assert drvs hmDarwin.config.home.packages == drvs [ flake.packages.aarch64-darwin.default ];
        true
      )
      (
        assert builtins.isString hmDarwin.config.xdg.configFile."scoot/config.toml".source.drvPath;
        true
      )
      # The overlay gives Darwin the client-only scoot, and no scootbg or
      # scootbar (nor any standalone scootctl).
      (
        assert !(darwinOverlaid ? scootbg);
        true
      )
      (
        assert !(darwinOverlaid ? scootbar);
        true
      )
      (
        assert !(darwinOverlaid ? scootlaunch);
        true
      )
      (
        assert !(darwinOverlaid ? scootnotify);
        true
      )
      (
        assert !(darwinOverlaid ? scoot-globalshortcuts-portal);
        true
      )
      (
        assert !(flake.packages.aarch64-darwin ? scootbar || flake.packages.aarch64-darwin ? scootbar-demo);
        true
      )
      (
        assert !(flake.packages.aarch64-darwin ? scootlaunch);
        true
      )
      (
        assert !(flake.packages.aarch64-darwin ? scootnotify);
        true
      )
      (
        assert !(flake.packages.aarch64-darwin ? scoot-globalshortcuts-portal);
        true
      )
      (
        assert darwinOverlaid.scoot.drvPath == flake.packages.aarch64-darwin.scoot.drvPath;
        true
      )
      (
        assert !(darwinOverlaid ? scootctl);
        true
      )
      # ...and the look renderer beside it (pure, so it builds
      # everywhere the client does).
      (
        assert darwinOverlaid.scoot-look.drvPath == flake.packages.aarch64-darwin.scoot-look.drvPath;
        true
      )
    ];

  # Renders (build succeeds); the live loader proof boots it and shows
  # the session starting on defaults with an error logged.
  wrongTypeToml = tomlFormat.generate "wrong-type.toml" { layout.gap = "wide"; };

  emptyToml = hmEmpty.config.xdg.configFile."scoot/config.toml".source;
  fullToml = hmFull.config.xdg.configFile."scoot/config.toml".source;
  relocatedToml = hmRelocated.config.xdg.configFile."myscoot/custom.toml".source;
  relocatedSessionText = hmRelocated.config.xdg.configFile."myscoot/session.sh".text;
  relocatedSessionExe = hmRelocated.config.xdg.configFile."myscoot/session.sh".executable;
  portalsFile = hmEmpty.config.xdg.configFile."xdg-desktop-portal/scoot-portals.conf".source;
  sessionText = hmFull.config.xdg.configFile."scoot/session.sh".text;
  sessionExe = hmFull.config.xdg.configFile."scoot/session.sh".executable;
  desktopPkg = builtins.head osSession.config.services.displayManager.sessionPackages;
  desktopFile = "${desktopPkg}/share/wayland-sessions/scoot.desktop";
  # The default entry with the prompt on (its `Exec` carries the
  # agent for the leader to spawn), off (plain launcher), and one
  # per remaining agent -- content-pinned in the shell checks below.
  authEntryFile = "${builtins.head osAuth.config.services.displayManager.sessionPackages}/share/wayland-sessions/scoot.desktop";
  authOffEntryFile = "${builtins.head osAuthOff.config.services.displayManager.sessionPackages}/share/wayland-sessions/scoot.desktop";
  authLxqtEntryFile = "${builtins.head osAuthLxqt.config.services.displayManager.sessionPackages}/share/wayland-sessions/scoot.desktop";
  authHyprEntryFile = "${builtins.head osAuthHypr.config.services.displayManager.sessionPackages}/share/wayland-sessions/scoot.desktop";
  # The session leader both entries run, as it ships in the tree
  # (eval reads it as source -- the harness drives its behavior).
  launcherScript = builtins.readFile ../resources/scoot-session;
  # The launcher's units, as the entry's configuration renders them.
  sessionServiceText = osSession.config.systemd.user.units."scoot.service".text;
  sessionServiceLines = lib.splitString "\n" sessionServiceText;
  sessionTargetText = osSession.config.systemd.user.units."scoot-session.target".text;
  # The single source both `scoot-session.target` installs share: the
  # NixOS side installs these bytes verbatim, the home-manager side
  # sources this file (see `nix/modules/home.nix`).
  scootSessionTargetFile = ../resources/systemd/user/scoot-session.target;
  scootSessionTargetText = builtins.readFile scootSessionTargetFile;
  sessionShutdownText = osSession.config.systemd.user.units."scoot-shutdown.target".text;
  cmdDesktopFile = "${builtins.head osSessionCmd.config.services.displayManager.sessionPackages}/share/wayland-sessions/scoot.desktop";
  wrapperDesktopFile = "${builtins.head osSessionWrapper.config.services.displayManager.sessionPackages}/share/wayland-sessions/scoot.desktop";
  quotingDesktopFile = "${builtins.head osSessionQuoting.config.services.displayManager.sessionPackages}/share/wayland-sessions/scoot.desktop";
  hmWallToml = hmWall.config.xdg.configFile."scoot/config.toml".source;
  hmWallOwnCommandToml = hmWallOwnCommand.config.xdg.configFile."scoot/config.toml".source;
  hmWallOffToml = hmWallOff.config.xdg.configFile."scoot/config.toml".source;
  hmNoWallToml = hmNoWall.config.xdg.configFile."scoot/config.toml".source;
  hmWallNotTableToml = hmWallNotTable.config.xdg.configFile."scoot/config.toml".source;
  hmWallUrlToml = hmWallUrl.config.xdg.configFile."scoot/config.toml".source;
  hmWallPerOutputUrlToml = hmWallPerOutputUrl.config.xdg.configFile."scoot/config.toml".source;
  hmStylixToml = hmStylix.config.xdg.configFile."scoot/config.toml".source;
  hmStylixColorToml = hmStylixColor.config.xdg.configFile."scoot/config.toml".source;
  hmDeskMusicToml = hmDeskLookMusic.config.xdg.configFile."scoot/config.toml".source;
  hmDeskBurstToml = hmDeskLookBurst.config.xdg.configFile."scoot/config.toml".source;
  # The documented standalone home-manager desktop renders the linen
  # look (site/desktop/index.md's home.nix snippet, end to end).
  hmDocsDesktopToml = hmDocsDesktopPure.config.xdg.configFile."scoot/config.toml".source;
  keysToml = hmKeys.config.xdg.configFile."scoot/config.toml".source;
  keysSlotsToml = hmKeysSlots.config.xdg.configFile."scoot/config.toml".source;
  keysPowerToml = hmPower.config.xdg.configFile."scoot/config.toml".source;
  hmDeskBarToml = hmDeskBar.config.programs.scootbar.configFile;
  hmDeskBarDarkToml = hmDeskBarDark.config.programs.scootbar.configFile;
  osDeskBarToml = osDeskBar.config.programs.scootbar.configFile;
  # The idle policy's generated files: the swayidle config (timeouts,
  # sleep lock, lock event) and the swaylock config (themed leaves),
  # plus the lock-off, zeroed, retimed, rebound, recolored, unthemed
  # and opt-out variants the content checks read.
  idleConf = hmIdle.config.xdg.configFile."swayidle/config".source;
  idleLockConf = hmIdleSwaylock.config.xdg.configFile."swaylock/config".source;
  idleNoLockConf = hmLockOff.config.xdg.configFile."swayidle/config".source;
  idleTimeoutsConf = hmIdleTimeouts.config.xdg.configFile."swayidle/config".source;
  idleStandaloneConf = hmIdleStandalone.config.xdg.configFile."swayidle/config".source;
  idleZeroConf = hmIdleZero.config.xdg.configFile."swayidle/config".source;
  idleCmdConf = hmLockCmd.config.xdg.configFile."swayidle/config".source;
  idleSettingsConf = hmLockSettings.config.xdg.configFile."swaylock/config".source;
  idleTargetOffConf = hmThemeTargetOff.config.xdg.configFile."swaylock/config".source;
  idleNoLookConf = hmIdleNoLook.config.xdg.configFile."swaylock/config".source;
  idleLocker = slotScriptBin hmIdleSwaylock "scoot-locker";
  idleSwaylockConf = hmIdleSwaylock.config.xdg.configFile."swayidle/config".source;
  idleDefaultLocker = slotScriptBin hmIdle "scoot-locker";
  idleScootlockConf = hmIdleScootlock.config.xdg.configFile."swayidle/config".source;
  idleScootlockLocker = slotScriptBin hmIdleScootlock "scoot-locker";
  idleScootlockRunLocker = slotScriptBin hmScootlockRun "scoot-locker";
  idleLockerSettings = slotScriptBin hmLockSettings "scoot-locker";
  idleLockerOwnImage = slotScriptBin hmLockOwnImage "scoot-locker";
  idleLockerTargetOff = slotScriptBin hmThemeTargetOff "scoot-locker";
  # The notification daemon's generated files: the mako config
  # (overlay layer, DND section, themed leaves, critical ring) from
  # the mako escape-hatch evaluation, plus the lookless, recolored and
  # opt-out variants the content checks read, and the bar file
  # carrying the feed's push module.
  notifConf = hmNotifMako.config.xdg.configFile."mako/config".source;
  # The theme's generated files: GTK settings (light look, dark look,
  # user-recolored, Stylix-beside-look), the Qt config (both
  # polarities), the fontconfig default, and the look's static app
  # files the content checks read.
  gtkLightConf = hmTheme.config.xdg.configFile."gtk-3.0/settings.ini".source;
  gtkDarkConf = hmThemeDark.config.xdg.configFile."gtk-3.0/settings.ini".source;
  gtkSettingsConf = hmThemeSettings.config.xdg.configFile."gtk-3.0/settings.ini".source;
  gtkStylixUserConf = hmThemeStylixUser.config.xdg.configFile."gtk-3.0/settings.ini".source;
  qtLightConf = hmTheme.config.xdg.configFile."qt6ct/qt6ct.conf".source;
  qtDarkConf = hmThemeDark.config.xdg.configFile."qt6ct/qt6ct.conf".source;
  qtSchemeLight = hmTheme.config.xdg.configFile."qt6ct/colors/scoot-look.conf".source;
  qtSchemeDark = hmThemeDark.config.xdg.configFile."qt6ct/colors/scoot-look.conf".source;
  qtSchemeBurst = hmThemeBurst.config.xdg.configFile."qt6ct/colors/scoot-look.conf".source;
  gtkCssLight = hmTheme.config.xdg.configFile."gtk-4.0/gtk.css".source;
  gtkCssDark = hmThemeDark.config.xdg.configFile."gtk-4.0/gtk.css".source;
  gtkCssBurst = hmThemeBurst.config.xdg.configFile."gtk-4.0/gtk.css".source;
  themeFontsConf = hmTheme.config.xdg.configFile."fontconfig/conf.d/10-scoot-look.conf".source;
  themeFootConf = hmTheme.config.xdg.configFile."foot/foot.ini".source;
  themeStarshipConf = hmTheme.config.xdg.configFile."starship.toml".source;
  # Nix-declared user targets as directory symlinks: one store directory
  # per target (`target.toml` + `template` as regular files), linked as
  # `scoot/look-targets/<name>`. No per-file entries under the target.
  userTargetKittyDir = hmUserTargets.config.xdg.configFile."scoot/look-targets/kitty-colors".source;
  userTargetQuotingDir = hmUserTargets.config.xdg.configFile."scoot/look-targets/quoting".source;
  userTargetGhosttyDir =
    hmUserTargets.config.xdg.configFile."scoot/look-targets/ghostty-theme".source;
  userTargetTofileDir = hmUserTargets.config.xdg.configFile."scoot/look-targets/tofile-theme".source;
  themeHelixConf = hmTheme.config.xdg.configFile."helix/config.toml".source;
  themeHelixTheme = hmTheme.config.xdg.configFile."helix/themes/scoot-linen.toml".source;
  themeBtopConf = hmTheme.config.xdg.configFile."btop/btop.conf".source;
  notifNoLookConf = hmNotifNoLook.config.xdg.configFile."mako/config".source;
  notifSettingsConf = hmNotifSettings.config.xdg.configFile."mako/config".source;
  notifTargetOffConf = hmNotifTargetOff.config.xdg.configFile."mako/config".source;
  notifBarToml = hmDeskBarNotifMako.config.programs.scootbar.configFile;
  notifIconsBarToml = hmDeskBarNotifIcons.config.programs.scootbar.configFile;
  # The clipboard slot's generated files: the swayidle config with the
  # slot off (lock lines without the wipe), plus the store entry and
  # the picker as the units and the keymap run them -- themed (the
  # profile with linen), lookless, opt-out, rebound and relocated
  # variants the content checks read.
  idleClipOffConf = hmClipOff.config.xdg.configFile."swayidle/config".source;
  idleClipOffLocker = slotScriptBin hmClipOff "scoot-locker";
  idleClipBoundsConf = hmClipBounds.config.xdg.configFile."swayidle/config".source;
  clipEntry = clipEntryOf hmClip "scoot-clipboard-store";
  clipBoundsEntry = clipEntryOf hmClipBounds "scoot-clipboard-store";
  clipPickerThemed = slotScriptBin hmClipFuzzel "scoot-clipboard-pick";
  clipBoundsPicker = slotScriptBin hmClipBounds "scoot-clipboard-pick";
  clipPickerNoLook = slotScriptBin hmClipNoLook "scoot-clipboard-pick";
  clipPickerTargetOff = slotScriptBin hmClipTargetOff "scoot-clipboard-pick";
  clipPickerBurst = slotScriptBin hmClipLookBurst "scoot-clipboard-pick";
  # The launcher slot's generated file: the wrapper script as the
  # keymap runs it -- themed (linen) from the escape-hatch
  # evaluation, lookless, opt-out and afterglow, the content checks
  # read.
  launchThemed = slotScriptBin hmLaunchFuzzel "scoot-launcher";
  launchNoLook = slotScriptBin hmLaunchNoLook "scoot-launcher";
  launchTargetOff = slotScriptBin hmLaunchTargetOff "scoot-launcher";
  launchBurst = slotScriptBin hmLaunchLookBurst "scoot-launcher";
  # The capture slot's generated files: the per-desktop chooser file
  # xdpw reads first -- themed (linen), lookless, opt-out, the
  # slurp picker, no picker on a named output and on any output --
  # plus the keymap's three screenshot scripts as their binds run
  # them.
  captureThemed = hmCaptureFuzzel.config.xdg.configFile."xdg-desktop-portal-wlr/scoot".source;
  captureNoLook = hmCaptureNoLook.config.xdg.configFile."xdg-desktop-portal-wlr/scoot".source;
  captureTargetOff = hmCaptureTargetOff.config.xdg.configFile."xdg-desktop-portal-wlr/scoot".source;
  captureSlurp = hmCaptureSlurp.config.xdg.configFile."xdg-desktop-portal-wlr/scoot".source;
  captureNoneNamed = hmCaptureNoneNamed.config.xdg.configFile."xdg-desktop-portal-wlr/scoot".source;
  captureNoneAny = hmCaptureNoneAny.config.xdg.configFile."xdg-desktop-portal-wlr/scoot".source;
  captureOutputScript = slotScriptBin hmCapture "scoot-capture-output";
  captureRegionScript = slotScriptBin hmCapture "scoot-capture-region";
  captureRegionNoLook = slotScriptBin hmCaptureNoLook "scoot-capture-region";
  captureClipboardScript = slotScriptBin hmCapture "scoot-capture-clipboard";
  captureToastClipboard = slotScriptBin hmCaptureToast "scoot-capture-clipboard";
  # The opt-in's generated files: the launcher wrapper, the clipboard
  # picker, both pickers and the screencast chooser as the keymap and
  # xdpw run them -- all through scootlaunch, with no color flags.
  launchScoot = slotScriptBin hmLaunchScoot "scoot-launcher";
  clipPickerScoot = slotScriptBin hmLaunchScoot "scoot-clipboard-pick";
  netPickScoot = slotScriptBin hmLaunchScoot "scoot-network-pick";
  bluePickScoot = slotScriptBin hmLaunchScoot "scoot-bluetooth-pick";
  captureScoot = hmLaunchScoot.config.xdg.configFile."xdg-desktop-portal-wlr/scoot".source;
  # The power policy's generated files: the switch script as the
  # keymap runs it, the charge script as the service runs it (the
  # `sync` verb stripped), the merged udev rules, and the charge
  # unit, timer and tmpfiles rule the content checks read.
  powerSwitchScript = slotScriptBin hmPower "scoot-power-profile";
  chargeScript = lib.removeSuffix " sync" osPower.config.systemd.services.scoot-charge-sync.serviceConfig.ExecStart;
  chargeService = osPower.config.systemd.services.scoot-charge-sync;
  chargeTimer = osPower.config.systemd.timers.scoot-charge-sync;
  chargeTmpfiles = osPower.config.systemd.tmpfiles.rules;
  chargeUdev = osPower.config.services.udev.extraRules;
  chargeAutoUdev = osPowerAuto.config.services.udev.extraRules;
  # The audio slot's generated files: the wob config -- themed
  # (linen), lookless, opt-out -- plus the OSD script and the
  # three control scripts as the keymap's binds run them.
  audioThemed = hmAudio.config.xdg.configFile."wob/wob.ini".source;
  audioNoLook = hmAudioNoLook.config.xdg.configFile."wob/wob.ini".source;
  audioTargetOff = hmAudioTargetOff.config.xdg.configFile."wob/wob.ini".source;
  audioOsdScript = slotScriptBin hmAudio "scoot-osd";
  audioNoLookOsd = slotScriptBin hmAudioNoLook "scoot-osd";
  audioTargetOffOsd = slotScriptBin hmAudioTargetOff "scoot-osd";
  audioVolumeScript = slotScriptBin hmAudio "scoot-volume";
  audioBrightnessScript = slotScriptBin hmAudio "scoot-brightness";
  audioSinkScript = slotScriptBin hmAudio "scoot-audio-sink";
  # The night-light wrappers: the unit's `ExecStart` itself, whose
  # content carries the daemon's flags with the temperature resolved
  # at unit start (live) or baked in (an explicit nightTemp, an
  # opted-out target, or no look).
  nightExec = hmNight.config.systemd.user.services.scoot-nightlight.Service.ExecStart;
  nightLocatedExec = hmNightLocated.config.systemd.user.services.scoot-nightlight.Service.ExecStart;
  nightGammaExec = hmNightGamma.config.systemd.user.services.scoot-nightlight.Service.ExecStart;
  nightUserExec = hmNightUserWins.config.systemd.user.services.scoot-nightlight.Service.ExecStart;
  nightTargetOffExec =
    hmNightTargetOff.config.systemd.user.services.scoot-nightlight.Service.ExecStart;

  # --- greeter structural pins (fail `nix flake check` at eval) ---
  #
  # Linux only: these import nixpkgs' own regreet module, a system-level
  # display-manager wiring with no meaning on Darwin (same gating as the
  # flake/overlay pins below). Each refusal pin also proves the message
  # names the conflict (the `hasInfix` half), not just that something
  # fails.
  _greeterPins = lib.optionals isLinux [
    # On: every assertion holds (including nixpkgs regreet's own login
    # user one)...
    (
      assert allAssertionsHold osGreeter.config;
      true
    )
    # ...ReGreet enabled through nixpkgs' option (not an alias)...
    (
      assert osGreeter.config.services.displayManager.regreet.enable;
      true
    )
    # ...the session entry forced on beside it (what the greeter lists)...
    (
      assert builtins.length osGreeter.config.services.displayManager.sessionPackages == 1;
      true
    )
    # ...the launcher's units beside that...
    (
      assert osGreeter.config.systemd.user.units ? "scoot.service";
      true
    )
    (
      assert osGreeter.config.systemd.user.units ? "scoot-session.target";
      true
    )
    (
      assert osGreeter.config.systemd.user.units ? "scoot-shutdown.target";
      true
    )
    # ...and no backdrop by default (ReGreet's own stands, and Stylix
    # with its regreet target sets it from `stylix.image`).
    (
      assert !(osGreeter.config.services.displayManager.regreet.settings ? background);
      true
    )
    # With a backdrop: ReGreet's `background.path` is the image, and
    # every assertion still holds.
    (
      assert allAssertionsHold osGreeterBg.config;
      true
    )
    (
      assert contains "${
        wallpaperImage
      }" osGreeterBg.config.services.displayManager.regreet.settings.background.path;
      true
    )
    # One screen by default: cage confined to a single output, on top of
    # nixpkgs' spanning `[ "-s" "-d" ]` default (our `mkDefault` beats
    # the option default)...
    (
      assert
        osGreeter.config.services.displayManager.regreet.cageArgs == [
          "-s"
          "-d"
          "-m"
          "last"
        ];
      true
    )
    # The greeter command runs ReGreet through the launcher
    # (`greeter.softwareRendering`, default "auto"): nixpkgs' shape
    # (dbus-run-session, cage, the one-screen `cageArgs`) with the
    # launcher as the program cage execs. Its content is checked, and
    # run against fake `/dev/dri` trees, in 24d below.
    (
      assert osGreeterSwAuto.config.programs.scoot.greeter.softwareRendering == "auto";
      assert greeterExecOf osGreeterSwAuto == "${launcherOf { }}";
      assert lib.hasInfix "/bin/dbus-run-session "
        osGreeterSwAuto.config.services.greetd.settings.default_session.command;
      assert lib.hasInfix "/bin/cage -s -d -m last -- "
        osGreeterSwAuto.config.services.greetd.settings.default_session.command;
      true
    )
    # ..."on" runs the always-software launcher...
    (
      assert greeterExecOf osGreeterSwOn == "${launcherOf { softwareRendering = "on"; }}";
      true
    )
    # ..."off" leaves nixpkgs' own command: cage execs `regreet` itself.
    (
      assert greeterExecOf osGreeterSwOff == lib.getExe stubRegreet;
      true
    )
    # ...and everything before the last word is nixpkgs' own command,
    # byte for byte: the launcher's `mkOverride 900` copy of nixpkgs'
    # shape cannot silently drop a later nixpkgs change to it.
    (
      assert greeterPrefixOf osGreeterSwAuto == greeterPrefixOf osGreeterSwOff;
      assert greeterPrefixOf osGreeterSwOn == greeterPrefixOf osGreeterSwOff;
      true
    )
    # ...and a user's own greetd command wins outright.
    (
      assert osGreeterSwCommand.config.services.greetd.settings.default_session.command == "my-greeter";
      true
    )
    # ...while a user's own `cageArgs` wins over it (a plain assignment
    # beats our `mkDefault`).
    (
      assert allAssertionsHold osGreeterCageOverride.config;
      true
    )
    (
      assert osGreeterCageOverride.config.services.displayManager.regreet.cageArgs == [ "-s" ];
      true
    )
    # ...the greeter's session cleanup: logind kills what the greeter
    # session leaves behind (`KillUserProcesses`), scoped to the
    # greeter user (`KillOnlyUsers`), so other users' lingering
    # processes are untouched.
    (
      assert osGreeter.config.services.logind.settings.Login.KillUserProcesses == true;
      true
    )
    (
      assert osGreeter.config.services.logind.settings.Login.KillOnlyUsers == [ "greeter" ];
      true
    )
    # ...while a user's own `KillUserProcesses` wins over it (a plain
    # assignment beats our `mkDefault`): still evaluates, assertions
    # hold, their value stands.
    (
      assert allAssertionsHold osGreeterLogindOverride.config;
      true
    )
    (
      assert osGreeterLogindOverride.config.services.logind.settings.Login.KillUserProcesses == false;
      true
    )
    # ...and a user's own `KillOnlyUsers` replaces ours (no merge: the
    # list is exactly what they wrote, so dropping `"greeter"` opts
    # the greeter back out of the cleanup -- keep `"greeter"` in the
    # list to keep the fix).
    (
      assert allAssertionsHold osGreeterKillOnlyUsersOverride.config;
      true
    )
    (
      assert
        osGreeterKillOnlyUsersOverride.config.services.logind.settings.Login.KillOnlyUsers == [ "alice" ];
      true
    )
    # ...while the switch reloads logind for the new config: the
    # settings' identity rides in the unit (`X-ScootLogindSettings`),
    # so a switch that only flips these keys HUPs the running logind
    # instead of leaving it on its old in-memory config. The key is
    # bound to the settings (not a constant)...
    (
      assert
        osGreeter.config.systemd.services.systemd-logind.unitConfig."X-ScootLogindSettings"
        == builtins.hashString "sha256" (builtins.toJSON osGreeter.config.services.logind.settings.Login);
      true
    )
    # ...changes when the settings change (either key, greeter's or
    # user's)...
    (
      assert
        osGreeter.config.systemd.services.systemd-logind.unitConfig."X-ScootLogindSettings"
        != osGreeterLogindOverride.config.systemd.services.systemd-logind.unitConfig."X-ScootLogindSettings";
      true
    )
    (
      assert
        osGreeter.config.systemd.services.systemd-logind.unitConfig."X-ScootLogindSettings"
        != osGreeterKillOnlyUsersOverride.config.systemd.services.systemd-logind.unitConfig."X-ScootLogindSettings";
      true
    )
    # ...and is absent with the greeter off (no logind unit touch at
    # all, like the settings pair above).
    (
      assert !(osGreeterOff.config.systemd.services ? systemd-logind);
      true
    )
    # Off changes nothing: no ReGreet, and (no session entry either) no
    # entry and no units -- and no logind change either (the cleanup
    # pair rides with the greeter, not with the module).
    (
      assert !osGreeterOff.config.services.displayManager.regreet.enable;
      true
    )
    (
      assert osGreeterOff.config.services.displayManager.sessionPackages == [ ];
      true
    )
    (
      assert osGreeterOff.config.systemd.user.units == { };
      true
    )
    (
      assert !(osGreeterOff.config.services.logind.settings.Login ? KillUserProcesses);
      true
    )
    (
      assert !(osGreeterOff.config.services.logind.settings.Login ? KillOnlyUsers);
      true
    )
    (
      assert allAssertionsHold osGreeterOff.config;
      true
    )
    # Against GDM: exactly one failing assertion, naming the conflict.
    (
      assert builtins.length (failing osGreeterGdm.config) == 1;
      true
    )
    (
      assert lib.hasInfix "conflicts with GDM" (builtins.head (failing osGreeterGdm.config));
      true
    )
    # Against SDDM: the same.
    (
      assert builtins.length (failing osGreeterSddm.config) == 1;
      true
    )
    (
      assert lib.hasInfix "conflicts with SDDM" (builtins.head (failing osGreeterSddm.config));
      true
    )
    # With the session entry explicitly off: refused (a greeter with no
    # scoot to offer), and the message says so.
    (
      assert builtins.length (failing osGreeterNoSession.config) == 1;
      true
    )
    (
      assert lib.hasInfix "needs\nprograms.scoot.session.enable" (
        builtins.head (failing osGreeterNoSession.config)
      );
      true
    )
    # Without scoot itself: refused the same way.
    (
      assert builtins.length (failing osGreeterNoEnable.config) == 1;
      true
    )
    (
      assert lib.hasInfix "needs programs.scoot.enable" (
        builtins.head (failing osGreeterNoEnable.config)
      );
      true
    )
    # With a backdrop beside Stylix's regreet image theming: refused
    # (two owners for one backdrop), naming both switches.
    (
      assert builtins.length (failing osGreeterStylix.config) == 1;
      true
    )
    (
      assert lib.hasInfix "programs.scoot.greeter.background is set" (
        builtins.head (failing osGreeterStylix.config)
      );
      true
    )
  ];

  # --- desktop profile structural pins (fail `nix flake check` at eval) ---
  # The desktop profile is Linux-only (user units, logind, seat
  # rights): off Linux its tools default to null and the policy's own
  # assertions refuse loudly (pinned in `_darwinIdlePins` below), so
  # these pins run only where the policy can run.
  _desktopPins = lib.optionals isLinux [
    # The profile alone (no bar module): assertions hold, portals on,
    # and the default look resolves to afterglow (an empty desktop
    # config themes; `look = null` below opts out)...
    (
      assert allAssertionsHold hmDesk.config;
      true
    )
    (
      assert hmDesk.config.programs.scoot.portals.enable;
      true
    )
    (
      assert hmDesk.config.programs.scoot.look == "afterglow";
      true
    )
    # ...and without the profile the look stays null (the default is
    # profile-gated, so non-desktop configs keep evaluating unthemed)...
    (
      assert hmEmpty.config.programs.scoot.look == null;
      true
    )
    # ...while the profile alone carries no look values in the user
    # config: the default look arrives as a runtime layer, never as
    # eval-time merges...
    (
      assert !(hmDesk.config.programs.scoot.settings ? appearance);
      true
    )
    (
      assert !(hmDesk.config.programs.scoot.settings ? wallpaper);
      true
    )
    # ...and the catalog installs beside it: the default look's source
    # and build-time render, the declared default, no Nix-owned dconf
    # keys, and the sync step after the links and dconf land...
    (
      assert hmDesk.config.xdg.dataFile."scoot/looks/afterglow".source == "${../looks/afterglow}";
      true
    )
    # ...as one store path with the system half's `ln -s ${entry.src}`:
    # string context makes home-manager link it as is, where a bare path
    # would be copied again as `hm_<name>` (a second path, every look
    # listed twice)...
    (
      assert builtins.hasContext (toString hmDesk.config.xdg.dataFile."scoot/looks/afterglow".source);
      true
    )
    (
      assert
        hmDesk.config.xdg.dataFile."scoot/rendered/afterglow".source.name
        == "scoot-look-afterglow-rendered";
      true
    )
    (
      assert hmDesk.config.xdg.configFile."scoot/look-default".text == "afterglow";
      true
    )
    (
      assert hmDesk.config.xdg.configFile."scoot/look-nix-claims".text == "";
      true
    )
    (
      assert
        hmDesk.config.home.activation.scootLookSync.after == [
          "linkGeneration"
          "dconfSettings"
        ];
      true
    )
    (
      assert lib.hasInfix "scoot look sync" hmDesk.config.home.activation.scootLookSync.data;
      true
    )
    # ...while an explicit `look = null` themes nothing (no appearance,
    # no wallpaper, every themed slot inert — but the catalog still
    # installs, so a manual apply finds every look)...
    (
      assert allAssertionsHold hmDeskLookNull.config;
      true
    )
    (
      assert hmDeskLookNull.config.programs.scoot.look == null;
      true
    )
    (
      assert !(hmDeskLookNull.config.programs.scoot.settings ? appearance);
      true
    )
    (
      assert !(hmDeskLookNull.config.programs.scoot.settings ? wallpaper);
      true
    )
    (
      assert hmDeskLookNull.config.xdg.configFile."scoot/look-default".text == "";
      true
    )
    (
      assert hmDeskLookNull.config.programs.scoot.wallpaper.enable;
      true
    )
    # ...and the idle policy on with the profile (the
    # `desktop-idle-lock` child): swayidle, the dim and screens-off
    # tools, the locker and the audio inhibitor.
    (
      assert hmDesk.config.programs.scoot.desktop.idle.enable;
      true
    )
    (
      assert hmDesk.config.programs.scoot.desktop.idle.lock.enable;
      true
    )
    (
      assert hmDesk.config.programs.scoot.desktop.idle.mediaInhibit.enable;
      true
    )
    # ...the M2's timeouts as defaults (dim 2 min to 10%, lock at 4,
    # screens off at 5)...
    (
      assert hmDesk.config.programs.scoot.desktop.idle.dimTimeout == 120;
      true
    )
    (
      assert hmDesk.config.programs.scoot.desktop.idle.dimLevel == 10;
      true
    )
    (
      assert hmDesk.config.programs.scoot.desktop.idle.lockTimeout == 240;
      true
    )
    (
      assert hmDesk.config.programs.scoot.desktop.idle.offTimeout == 300;
      true
    )
    # ...the scootlock daemon behind the lock, and the locker theme
    # opt-out on (with the filled `theme` slot on beside it)...
    (
      assert hmDesk.config.programs.scoot.desktop.idle.lock.daemon == "scootlock";
      true
    )
    (
      assert hmDesk.config.programs.scoot.desktop.theme.targets.lock.enable;
      true
    )
    (
      assert hmDesk.config.programs.scoot.desktop.theme.enable;
      true
    )
    # ...the clipboard slot on with the profile (the
    # `desktop-clipboard` child): history kept, the tools named, the
    # picker themed unless opted out (with the filled `theme` slot on
    # beside it)...
    (
      assert hmDesk.config.programs.scoot.desktop.clipboard.enable;
      true
    )
    (
      assert hmDesk.config.programs.scoot.desktop.clipboard.maxItems == 100;
      true
    )
    (
      assert hmDesk.config.programs.scoot.desktop.clipboard.dbPath == null;
      true
    )
    (
      assert hmDesk.config.programs.scoot.desktop.theme.targets.clipboard.enable;
      true
    )
    # ...the launcher on with the profile (scootlaunch behind the
    # keymap's binds, themed unless opted out)...
    (
      assert hmDesk.config.programs.scoot.desktop.launcher.enable;
      true
    )
    (
      assert hmDesk.config.programs.scoot.desktop.launcher.daemon == "scootlaunch";
      true
    )
    (
      assert hmDesk.config.programs.scoot.desktop.theme.targets.launcher.enable;
      true
    )
    # ...and every remaining future slot off and empty (spot-check
    # across the tree; `notifications` left this list when the
    # `desktop-notifications` child filled it, `clipboard` when the
    # `desktop-clipboard` child did, `launcher` when the
    # `desktop-launcher` child did, `capture` when the
    # `desktop-capture` child did, `audio` when the
    # `desktop-audio-osd` child did, `nightlight` when the
    # `desktop-nightlight` child did, `terminal`, the pickers and the
    # automounter when the `desktop-apps` child did -- `power` stays
    # on it: filled by the `desktop-power` child but opt-in, never
    # with the profile, and the file manager with it: filled but
    # optional, off with the profile).
    (
      assert hmDesk.config.programs.scoot.desktop.capture.enable;
      true
    )
    (
      assert hmDesk.config.programs.scoot.desktop.capture.chooser == "fuzzel";
      true
    )
    (
      assert hmDesk.config.programs.scoot.desktop.capture.maxFps == 30;
      true
    )
    (
      assert hmDesk.config.programs.scoot.desktop.capture.outputName == null;
      true
    )
    (
      assert hmDesk.config.programs.scoot.desktop.theme.targets.capture.enable;
      true
    )
    # ...the privilege prompt and the keyring on with the profile
    # (the `desktop-auth-secrets` child): the agent behind its
    # default daemon, the keyring behind its only daemon...
    (
      assert hmDesk.config.programs.scoot.desktop.auth.enable;
      true
    )
    (
      assert hmDesk.config.programs.scoot.desktop.auth.daemon == "gnome";
      true
    )
    (
      assert hmDesk.config.programs.scoot.desktop.secrets.enable;
      true
    )
    (
      assert hmDesk.config.programs.scoot.desktop.secrets.daemon == "gnome-keyring";
      true
    )
    # ...the audio slot on with the profile (the
    # `desktop-audio-osd` child): PipeWire running, the OSD on the
    # `overlay` layer behind the keymap's volume, brightness and
    # mic-mute binds (routed through its scripts), the sink helper
    # for the future picker, the OSD themed unless opted out
    # (with the filled `theme` slot on beside it)...
    (
      assert hmDesk.config.programs.scoot.desktop.audio.enable;
      true
    )
    (
      assert hmDesk.config.programs.scoot.desktop.audio.daemon == "wob";
      true
    )
    (
      assert hmDesk.config.programs.scoot.desktop.audio.osd.timeoutMs == 1500;
      true
    )
    (
      assert hmDesk.config.programs.scoot.desktop.theme.targets.osd.enable;
      true
    )
    # ...the night light on with the profile (the
    # `desktop-nightlight` child): wlsunset behind the unit, warming
    # on the manual schedule (07:00/19:00, 15 min over, no location
    # needed), themed by the look unless opted out (without forcing
    # the half-built `theme` slot on)...
    (
      assert hmDesk.config.programs.scoot.desktop.nightlight.enable;
      true
    )
    (
      assert hmDesk.config.programs.scoot.desktop.nightlight.daemon == "wlsunset";
      true
    )
    (
      assert hmDesk.config.programs.scoot.desktop.nightlight.dayTemp == 6500;
      true
    )
    # ...and the night warms to the default look's own temperature
    # (afterglow: 3600 K).
    (
      assert hmDesk.config.programs.scoot.desktop.nightlight.nightTemp == 3600;
      true
    )
    (
      assert hmDesk.config.programs.scoot.desktop.nightlight.sunrise == "07:00";
      true
    )
    (
      assert hmDesk.config.programs.scoot.desktop.nightlight.sunset == "19:00";
      true
    )
    (
      assert hmDesk.config.programs.scoot.desktop.nightlight.duration == 900;
      true
    )
    (
      assert hmDesk.config.programs.scoot.desktop.nightlight.gamma == 1.0;
      true
    )
    (
      assert hmDesk.config.programs.scoot.desktop.nightlight.latitude == null;
      true
    )
    (
      assert hmDesk.config.programs.scoot.desktop.nightlight.longitude == null;
      true
    )
    (
      assert hmDesk.config.programs.scoot.desktop.theme.targets.nightlight.enable;
      true
    )
    (
      assert !hmDesk.config.programs.scoot.desktop.power.enable;
      true
    )
    # ...and the charge cap stays off with it (opt-in through the
    # policy, never through the profile) -- while the filled `theme`
    # slot runs with the profile (fonts, cursor, GTK/Qt, the greeter
    # pairing and the look's app files).
    (
      assert !hmDesk.config.programs.scoot.desktop.power.chargeLimit.enable;
      true
    )
    (
      assert hmDesk.config.programs.scoot.desktop.theme.enable;
      true
    )
    (
      assert hmDesk.config.programs.scoot.desktop.apps.terminal.enable;
      true
    )
    (
      assert !hmDesk.config.programs.scoot.desktop.apps.fileManager.enable;
      true
    )
    (
      assert hmDesk.config.programs.scoot.desktop.apps.network.enable;
      true
    )
    (
      assert hmDesk.config.programs.scoot.desktop.apps.bluetooth.enable;
      true
    )
    (
      assert hmDesk.config.programs.scoot.desktop.automount.enable;
      true
    )
    # ...while the profile turns the keymap on (a laptop whose Fn
    # keys do nothing is not daily-drivable): its binds are the
    # `_keysPins` below.
    (
      assert hmDesk.config.programs.scoot.desktop.keys.enable;
      true
    )
    # ...and the output policy (a laptop moving between a desk
    # monitor and no monitor needs its scale to follow: the watcher
    # re-matches the connected set on every output event).
    (
      assert hmDesk.config.programs.scoot.desktop.displays.enable;
      true
    )
    (
      assert !hmDesk.config.programs.scoot.desktop.inputMethod.enable;
      true
    )
    # linen: nothing in the compositor config (the palette arrives
    # as a runtime layer) — but the declared default names it, and the
    # catalog installs its source and build-time render...
    (
      assert allAssertionsHold hmDeskLookMusic.config;
      true
    )
    (
      assert !(hmDeskLookMusic.config.programs.scoot.settings ? appearance);
      true
    )
    (
      assert !(hmDeskLookMusic.config.programs.scoot.settings ? wallpaper);
      true
    )
    (
      assert hmDeskLookMusic.config.xdg.configFile."scoot/look-default".text == "linen";
      true
    )
    (
      assert hmDeskLookMusic.config.xdg.dataFile."scoot/looks/linen".source == "${../looks/linen}";
      true
    )
    (
      assert
        hmDeskLookMusic.config.xdg.dataFile."scoot/rendered/linen".source.name
        == "scoot-look-linen-rendered";
      true
    )
    # ...which is what installs scootbg for it (beside the idle
    # policy's five tools, the notification daemon, the launcher
    # package and its script, the clipboard slot's three, its picker
    # script, the capture slot's four, the audio slot's OSD and its
    # four scripts, the displays watcher, the night light's tool, the
    # agent and the secrets client, the terminal and its `xdg-open`
    # plumbing, both pickers' tools and their scripts, the
    # automounter, and the keymap's three,
    # and the theme's nine (cursor, icon, all three faces plus the two metric-compatible families, qt6ct and
    # its Adwaita style), all on with the profile).
    (
      assert hmDeskLookMusic.config.programs.scoot.wallpaper.enable;
      true
    )
    (
      # `brightnessctl` twice is one package, not two tools: the
      # idle policy's dim tool and the keymap's brightness tool are
      # the same derivation, each declared beside its own binds (and
      # `scootlaunch` five times the same way: the clipboard picker's
      # menu, the launcher package, the capture chooser's menu and
      # both pickers' menus --
      # and `wl-clipboard` twice: the clipboard slot's tools and the
      # capture slot's clipboard bind).
      assert
        sorted hmDeskLookMusic.config.home.packages == sorted [
          fakePkg
          fakeBg
          pkgs.swayidle
          pkgs.brightnessctl
          pkgs.wlopm
          fakeLockScoot
          (slotScriptDrv hmDeskLookMusic "scoot-locker")
          pkgs.sway-audio-idle-inhibit
          fakeNotifyScoot
          leanClip
          pkgs.wl-clipboard
          fakeLaunchScoot
          (slotScriptDrv hmDeskLookMusic "scoot-clipboard-pick")
          fakeLaunchScoot
          (slotScriptDrv hmDeskLookMusic "scoot-launcher")
          pkgs.grim
          pkgs.slurp
          fakeLaunchScoot
          pkgs.wl-clipboard
          (slotScriptDrv hmDeskLookMusic "scoot-capture-output")
          (slotScriptDrv hmDeskLookMusic "scoot-capture-region")
          (slotScriptDrv hmDeskLookMusic "scoot-capture-clipboard")
          pkgs.wob
          (slotScriptDrv hmDeskLookMusic "scoot-osd")
          (slotScriptDrv hmDeskLookMusic "scoot-volume")
          (slotScriptDrv hmDeskLookMusic "scoot-brightness")
          (slotScriptDrv hmDeskLookMusic "scoot-audio-sink")
          (slotScriptDrv hmDeskLookMusic "scoot-displays")
          pkgs.wlsunset
          pkgs.polkit_gnome
          pkgs.libsecret
          pkgs.foot
          pkgs.xdg-utils
          pkgs.networkmanager
          fakeLaunchScoot
          (slotScriptDrv hmDeskLookMusic "scoot-network-pick")
          pkgs.bluez
          fakeLaunchScoot
          (slotScriptDrv hmDeskLookMusic "scoot-bluetooth-pick")
          defaultUdiskie
          pkgs.brightnessctl
          pkgs.wireplumber
          pkgs.playerctl
          mocuTheme
          pkgs.adwaita-icon-theme
          pkgs.inter
          pkgs.inter
          pkgs.jetbrains-mono
          pkgs.liberation_ttf
          pkgs.gyre-fonts
          pkgs.qt6Packages.qt6ct
          pkgs.adwaita-qt6
        ];
      true
    )
    # afterglow: no eval-time colors (they arrive as a runtime
    # layer) -- but the catalog installs its source and render, the
    # declared default names it, and the shipped wallpaper pairs,
    # which is what installs scootbg for it (the catalog ships images,
    # so the binary installs even with no user table).
    (
      assert allAssertionsHold hmDeskLookBurst.config;
      true
    )
    (
      assert !(hmDeskLookBurst.config.programs.scoot.settings ? appearance);
      true
    )
    (
      assert !(hmDeskLookBurst.config.programs.scoot.settings ? wallpaper);
      true
    )
    (
      assert hmDeskLookBurst.config.programs.scoot.wallpaper.enable;
      true
    )
    (
      assert hmDeskLookBurst.config.xdg.configFile."scoot/look-default".text == "afterglow";
      true
    )
    (
      assert
        hmDeskLookBurst.config.xdg.dataFile."scoot/looks/afterglow".source == "${../looks/afterglow}";
      true
    )
    (
      assert
        hmDeskLookBurst.config.xdg.dataFile."scoot/rendered/afterglow".source.name
        == "scoot-look-afterglow-rendered";
      true
    )
    # ...and an explicit older look still resolves to itself.
    (
      assert hmDeskLookMusic.config.programs.scoot.look == "linen";
      true
    )
    # A user value beside a look wins per key; the look's own keys are
    # gone from the file (they arrive as a runtime layer), so only the
    # user's table renders here.
    (
      assert hmDeskUserWins.config.programs.scoot.settings.appearance.background_color == "#123456";
      true
    )
    (
      assert !(hmDeskUserWins.config.programs.scoot.settings.appearance ? focus_ring_active_color);
      true
    )
    (
      assert hmDeskUserWins.config.programs.scoot.settings.wallpaper.image == "/user/wall.png";
      true
    )
    (
      assert hmDeskUserWins.config.programs.scoot.settings.wallpaper.mode == "center";
      true
    )
    # Stylix beside the profile, no explicit look: the declared
    # default is the synthesized `stylix` look (one rung above the
    # profile's), and the evaluation holds -- no priority clash
    # between the `mkDefault`, the profile's `mkOverride 1200` and the
    # option's own default.
    (
      assert allAssertionsHold hmDeskStylix.config;
      true
    )
    (
      assert hmDeskStylix.config.programs.scoot.look == "stylix";
      true
    )
    (
      assert hmDeskStylix.config.xdg.dataFile ? "scoot/looks/stylix";
      true
    )
    # ...while an explicit look wins over the synthesized default (the
    # user's rung beats both).
    (
      assert hmDeskStylixExplicit.config.programs.scoot.look == "linen";
      true
    )
    (
      assert allAssertionsHold hmDeskStylixExplicit.config;
      true
    )
    # NixOS beside the profile with Stylix, no explicit look: the
    # declared default is the synthesized `stylix` look (one rung
    # above the profile's), the system catalog carries it, and the
    # login screen follows it.
    (
      assert allAssertionsHold osDeskStylix.config;
      true
    )
    (
      assert osDeskStylix.config.programs.scoot.look == "stylix";
      true
    )
    (
      assert osDeskStylix.config.programs.scoot.greeter.look == "stylix";
      true
    )
    (
      assert osDeskStylix.config.environment.etc."scoot/look-default".text == "stylix";
      true
    )
    (
      assert lib.any (
        p: (p.name or "") == "scoot-looks-catalog"
      ) osDeskStylix.config.environment.systemPackages;
      true
    )
    # ...while an explicit look wins over the synthesized default.
    (
      assert osDeskStylixExplicit.config.programs.scoot.look == "linen";
      true
    )
    (
      assert allAssertionsHold osDeskStylixExplicit.config;
      true
    )
    # ...and without the profile the synthesis carries its own
    # catalog: the look defaults to `stylix`, the login screen
    # follows, the declared default lands, and no assertion fires.
    (
      assert allAssertionsHold osStylixNoProfile.config;
      true
    )
    (
      assert osStylixNoProfile.config.programs.scoot.look == "stylix";
      true
    )
    (
      assert osStylixNoProfile.config.programs.scoot.greeter.look == "stylix";
      true
    )
    (
      assert osStylixNoProfile.config.environment.etc."scoot/look-default".text == "stylix";
      true
    )
    (
      assert lib.any (
        p: (p.name or "") == "scoot-looks-catalog"
      ) osStylixNoProfile.config.environment.systemPackages;
      true
    )
    # The xwayland knob defaults the compositor flag on...
    (
      assert hmDeskXwayland.config.programs.scoot.settings.xwayland.enabled;
      true
    )
    # ...and a future slot on is accepted and inert.
    (
      assert allAssertionsHold hmDeskSlotOn.config;
      true
    )
    (
      assert drvs hmDeskSlotOn.config.home.packages == drvs hmDesk.config.home.packages;
      true
    )
    # Refusals: the profile without scoot...
    (
      assert builtins.length (failing hmDeskNoEnable.config) == 1;
      true
    )
    (
      assert lib.hasInfix "desktop.enable needs" (builtins.head (failing hmDeskNoEnable.config));
      true
    )
    # ...a look without the profile...
    (
      assert builtins.length (failing hmDeskLookNoEnable.config) == 1;
      true
    )
    (
      assert lib.hasInfix "programs.scoot.look needs" (builtins.head (failing hmDeskLookNoEnable.config));
      true
    )
    # ...and an unknown look, a catalog assertion failure (naming the
    # catalog).
    (
      assert builtins.length (failing hmDeskUnknownLook.config) == 1;
      true
    )
    (
      assert lib.hasInfix "bogus-look" (builtins.head (failing hmDeskUnknownLook.config));
      true
    )
    # NixOS: the profile turns on the session entry and its units, the
    # wallpaper default, and stays additive (no default session, ever)...
    (
      assert allAssertionsHold osDesk.config;
      true
    )
    (
      assert builtins.length osDesk.config.services.displayManager.sessionPackages == 1;
      true
    )
    (
      assert osDesk.config.systemd.user.units ? "scoot.service";
      true
    )
    (
      assert osDesk.config.programs.scoot.wallpaper.enable;
      true
    )
    (
      assert osDesk.config.services.displayManager.defaultSession == null;
      true
    )
    # ...and stays quiet with no autologin (no warning is the default:
    # greeter logins need no linger)...
    (
      assert osDesk.config.warnings == [ ];
      true
    )
    # ...TTY autologin without linger (gh-462): exactly one warning,
    # naming the one-line fix for the autologin user...
    (
      assert allAssertionsHold osDeskAutologinNoLinger.config;
      true
    )
    (
      assert builtins.length osDeskAutologinNoLinger.config.warnings == 1;
      true
    )
    (
      assert lib.hasInfix "users.users.\"alice\".linger = true" (
        builtins.head osDeskAutologinNoLinger.config.warnings
      );
      true
    )
    # ...an autologin user the config never declares warns too (an
    # unknown linger state never reads as enabled, and only the
    # explicitly configured user is ever named)...
    (
      assert builtins.length osDeskAutologinNoUser.config.warnings == 1;
      true
    )
    (
      assert lib.hasInfix "users.users.\"alice\".linger = true" (
        builtins.head osDeskAutologinNoUser.config.warnings
      );
      true
    )
    # ...an explicitly unmanaged `linger` (null, the real default)
    # warns too: unmanaged means the manager does not start at boot...
    (
      assert builtins.length osDeskAutologinLingerNull.config.warnings == 1;
      true
    )
    (
      assert lib.hasInfix "users.users.\"alice\".linger = true" (
        builtins.head osDeskAutologinLingerNull.config.warnings
      );
      true
    )
    # ...while lingering, and a display-manager autologin (class
    # `user`, whose manager starts), both stay quiet...
    (
      assert osDeskAutologinLinger.config.warnings == [ ];
      true
    )
    (
      assert osDeskDmAutologin.config.warnings == [ ];
      true
    )
    # ...and the real-nixpkgs evaluation agrees (the stubs match the
    # real option shapes; only the linger warning is pinned there,
    # since real nixpkgs may warn about its own business too)...
    (
      assert lib.any (
        w: lib.hasInfix "users.users.\"alice\".linger = true" w
      ) osRealAutologin.config.warnings;
      true
    )
    # ...the capture slot on with it: the portal service with both
    # backends, the `scoot` backend selection (ScreenCast/Screenshot
    # to `wlr`, the rest to `gtk`), PipeWire running, and the tools
    # on PATH...
    (
      assert osDesk.config.programs.scoot.desktop.capture.enable;
      true
    )
    (
      assert osDesk.config.xdg.portal.enable;
      true
    )
    (
      assert
        osDesk.config.xdg.portal.extraPortals == [
          osDesk.config.programs.scoot.desktop.capture.portalWlrPackage
          osDesk.config.programs.scoot.desktop.capture.portalGtkPackage
        ];
      true
    )
    (
      assert
        osDesk.config.xdg.portal.config.scoot == {
          default = [ "gtk" ];
          "org.freedesktop.impl.portal.Screenshot" = [ "wlr" ];
          "org.freedesktop.impl.portal.ScreenCast" = [ "wlr" ];
        };
      true
    )
    (
      assert osDesk.config.services.pipewire.enable;
      true
    )
    # ...the audio slot on with it: the OSD installed, PipeWire
    # running (the capture slot defaults the same switch, which
    # merges), and `wpctl` on PATH through the keymap's volume tool...
    (
      assert osDesk.config.programs.scoot.desktop.audio.enable;
      true
    )
    (
      assert osDesk.config.programs.scoot.desktop.audio.daemon == "wob";
      true
    )
    (
      assert lib.any (p: (p.pname or "") == "wob") osDesk.config.environment.systemPackages;
      true
    )
    # ...the privilege prompt on with it: the polkit authority
    # running, the default agent on PATH...
    (
      assert osDesk.config.programs.scoot.desktop.auth.enable;
      true
    )
    (
      assert osDesk.config.programs.scoot.desktop.auth.daemon == "gnome";
      true
    )
    (
      assert osDesk.config.security.polkit.enable;
      true
    )
    (
      assert lib.any (p: (p.pname or "") == "polkit-gnome") osDesk.config.environment.systemPackages;
      true
    )
    # ...the keyring on with it: the daemon and its client on PATH,
    # its D-Bus activation files published, the IPC-lock wrapper
    # beside them...
    (
      assert osDesk.config.programs.scoot.desktop.secrets.enable;
      true
    )
    (
      assert osDesk.config.programs.scoot.desktop.secrets.daemon == "gnome-keyring";
      true
    )
    (
      assert lib.any (p: (p.pname or "") == "gnome-keyring") osDesk.config.environment.systemPackages;
      true
    )
    (
      assert lib.any (p: (p.pname or "") == "libsecret") osDesk.config.environment.systemPackages;
      true
    )
    (
      assert lib.any (
        p: p == osDesk.config.programs.scoot.desktop.secrets.package
      ) osDesk.config.services.dbus.packages;
      true
    )
    (
      assert
        osDesk.config.security.wrappers.gnome-keyring-daemon.source
        == "${osDesk.config.programs.scoot.desktop.secrets.package}/bin/gnome-keyring-daemon";
      true
    )
    # ...a future slot on is accepted and inert there too...
    (
      assert allAssertionsHold osDeskSlotOn.config;
      true
    )
    (
      assert
        drvs osDeskSlotOn.config.environment.systemPackages
        == drvs osDesk.config.environment.systemPackages;
      true
    )
    # ...the xwayland knob is accepted (its effect is home-manager wiring;
    # the package choice stays `programs.scoot.package`)...
    (
      assert allAssertionsHold osDeskXwayland.config;
      true
    )
    # ...and the refusals name the profile on this side as well.
    (
      assert lib.any (m: lib.hasInfix "desktop.enable needs" m) (failing osDeskNoEnable.config);
      true
    )
    (
      assert lib.any (m: lib.hasInfix "programs.scoot.look needs" m) (failing osDeskLookNoEnable.config);
      true
    )
    # `desktop.greeter` is the greeter: through it the profile lists a
    # session in a ReGreet login (entry forced on beside it).
    (
      assert allAssertionsHold osDeskGreeter.config;
      true
    )
    (
      assert osDeskGreeter.config.services.displayManager.regreet.enable;
      true
    )
    (
      assert builtins.length osDeskGreeter.config.services.displayManager.sessionPackages == 1;
      true
    )
    # With the bar module: enable turns the bar on with the look's colors
    # and its unit...
    (
      assert allAssertionsHold hmDeskBar.config;
      true
    )
    (
      assert hmDeskBar.config.programs.scootbar.enable;
      true
    )
    # ...the profile's bar is the crate's built-in layout (a rendered
    # file replaces the built-in one, and an empty list would leave the
    # clock alone, with no volume/brightness module to toast from)...
    (
      assert
        hmDeskBar.config.programs.scootbar.settings.left == [
          "workspaces"
          "minimap"
          "window-title"
        ];
      true
    )
    (
      assert
        hmDeskBar.config.programs.scootbar.settings.right == [
          "network"
          "volume"
          "battery"
          "bluetooth"
          "media"
          "brightness"
          "tray"
          "notifications"
          "clock"
          "power"
        ];
      true
    )
    # ...and the power button opens its menu (its icon is the module's own
    # symbol, so the profile writes no icon key a user's could clash with)...
    (
      assert
        hmDeskBar.config.programs.scootbar.settings.power == {
          on-click = "popup";
          # ...and its Lock row runs the one lock action the idle policy
          # and the keymap's lock bind run...
          lock-command = [
            testPkgs.runtimeShell
            "-c"
            hmDeskBar.config.programs.scoot.desktop.idle.lock.command
          ];
        };
      true
    )
    # ...with the locker off there is nothing to lock with, so no Lock...
    (
      assert
        (evalHomeDesktop {
          enable = true;
          package = fakePkg;
          wallpaper.package = fakeBg;
          desktop.enable = true;
          desktop.idle.lock.enable = false;
          look = "linen";
        } { package = fakeBar; }).config.programs.scootbar.settings.power == {
          on-click = "popup";
        };
      true
    )
    # ...nor on the NixOS side, where nothing listens for the lock...
    (
      assert osDeskBar.config.programs.scootbar.settings.power == { on-click = "popup"; };
      true
    )
    # ...a user's own list wins over that default...
    (
      assert
        (evalHomeDesktop
          {
            enable = true;
            package = fakePkg;
            wallpaper.package = fakeBg;
            desktop.enable = true;
            look = "linen";
          }
          {
            package = fakeBar;
            settings.right = [ "clock" ];
          }
        ).config.programs.scootbar.settings.right == [ "clock" ];
      true
    )
    # ...and a standalone bar (no desktop profile) keeps the clock-only
    # empty layout the option documents.
    (
      assert !(hmBarStandalone.config.programs.scootbar.settings ? right);
      true
    )
    (
      assert hmDeskBar.config.systemd.user.services ? scootbar;
      true
    )
    # ...and no look colors reach its file either: the look arrives as
    # a runtime layer under the user's file, never as eval-time values
    # (the bar equivalent of the compositor pins above)...
    (
      assert (hmDeskBar.config.programs.scootbar.settings.colors or { }) == { };
      true
    )
    # ...and the afterglow look leaves it alone the same way (its
    # palette renders at build time into the catalog beside this file).
    (
      assert (hmDeskBarDark.config.programs.scootbar.settings.colors or { }) == { };
      true
    )
    # ...a user color still renders (the runtime layer sits below it)...
    (
      assert hmDeskBarUserWins.config.programs.scootbar.settings.colors.accent == "#123456";
      true
    )
    (
      assert (hmDeskBarUserWins.config.programs.scootbar.settings.colors.background or null) == null;
      true
    )
    # ...Stylix reaches the bar only as a look layer at runtime, never
    # as eval-time values: with the catalog present the bar-only path
    # stays off...
    (
      assert (hmDeskBarStylix.config.programs.scootbar.settings.colors or { }) == { };
      true
    )
    (
      assert (hmDeskBarStylix.config.programs.scootbar.settings.look or { }) == { };
      true
    )
    # ...and says so in an evaluation warning naming the opt-out...
    (
      assert lib.any (w: lib.hasInfix "has no effect" w) hmDeskBarStylix.config.warnings;
      true
    )
    # ...while the compositor side follows the explicit look (the
    # user's rung), with no Stylix keys beside it.
    (
      assert hmDeskBarStylix.config.programs.scoot.look == "linen";
      true
    )
    (
      assert !(hmDeskBarStylix.config.programs.scoot.settings ? appearance);
      true
    )
    # ...and `bar.enable = false` leaves the bar entirely alone (no
    # bar service beside the profile's idle ones).
    (
      assert !hmDeskBarOff.config.programs.scootbar.enable;
      true
    )
    # ...and no look colors reach it either (no `colors` at all).
    (
      assert (hmDeskBarOff.config.programs.scootbar.settings.colors or { }) == { };
      true
    )
    (
      assert !(hmDeskBarOff.config.systemd.user.services ? scootbar);
      true
    )
    # ...including unthemed: no look color reaches a bar the profile
    # does not manage.
    (
      assert (hmDeskBarOff.config.programs.scootbar.settings.colors or { }) == { };
      true
    )
    # NixOS with the bar module: the unit and the /etc file beside the
    # session entry; the look stays out of the file (runtime layer),
    # while the system catalog installs beside it (pinned below).
    (
      assert allAssertionsHold osDeskBar.config;
      true
    )
    (
      assert osDeskBar.config.programs.scootbar.enable;
      true
    )
    (
      assert osDeskBar.config.systemd.user.services ? scootbar;
      true
    )
    (
      assert osDeskBar.config.environment.etc ? "scootbar/bar.toml";
      true
    )
    (
      assert (osDeskBar.config.programs.scootbar.settings.colors or { }) == { };
      true
    )
    (
      assert osDeskBar.config.services.displayManager.defaultSession == null;
      true
    )
    (
      assert !osDeskBarOff.config.programs.scootbar.enable;
      true
    )
    (
      assert (osDeskBarOff.config.programs.scootbar.settings.colors or { }) == { };
      true
    )
    (
      assert !(osDeskBarOff.config.systemd.user.services ? scootbar);
      true
    )
    (
      assert (osDeskBarOff.config.programs.scootbar.settings.colors or { }) == { };
      true
    )
  ];

  # --- session scope structural pins (fail `nix flake check` at eval) ---
  # Linux only: the scope is a user-session wiring, and the units it
  # scopes exist only there (off Linux the slots' tools are null and
  # no unit is written -- pinned in the `_darwin*Pins`).
  _sessionPins = lib.optionals isLinux [
    # The home-manager side installs `scoot-session.target` itself
    # (the NixOS side installs the same file beside its login entry):
    # the same bytes, not a second definition -- `xdg.configFile`
    # sources `resources/systemd/user/scoot-session.target` directly,
    # so the two installs cannot drift. Pinned by content: the
    # installed file reads back identical to the canonical one...
    (
      assert hmIdle.config.xdg.configFile ? "systemd/user/scoot-session.target";
      true
    )
    (
      assert
        builtins.readFile hmIdle.config.xdg.configFile."systemd/user/scoot-session.target".source
        == scootSessionTargetText;
      true
    )
    # ...and the NixOS install is those same bytes too (pinned where
    # the module reads them, so a hand-written copy there fails as
    # well)...
    (
      assert sessionTargetText == scootSessionTargetText;
      true
    )
    # ...whose wiring -- pulling in the shared graphical target,
    # ordered after the pre-session hook -- is pinned here, so the
    # scope's contract is stated where both installs are checked...
    (
      assert lib.hasInfix "Description=scoot session (display ready)" scootSessionTargetText;
      true
    )
    (
      assert lib.hasInfix "BindsTo=graphical-session.target" scootSessionTargetText;
      true
    )
    (
      assert lib.hasInfix "Wants=graphical-session-pre.target" scootSessionTargetText;
      true
    )
    (
      assert lib.hasInfix "After=graphical-session-pre.target" scootSessionTargetText;
      true
    )
    # ...present with the profile (which turns every slot on)...
    (
      assert hmDesk.config.xdg.configFile ? "systemd/user/scoot-session.target";
      true
    )
    # ...present for a standalone slot too (no profile: the slot still
    # runs in the scoot session, never in another desktop's)...
    (
      assert hmIdleStandalone.config.xdg.configFile ? "systemd/user/scoot-session.target";
      true
    )
    (
      assert hmNotifStandalone.config.xdg.configFile ? "systemd/user/scoot-session.target";
      true
    )
    (
      assert hmClipStandalone.config.xdg.configFile ? "systemd/user/scoot-session.target";
      true
    )
    (
      assert hmAudioStandalone.config.xdg.configFile ? "systemd/user/scoot-session.target";
      true
    )
    (
      assert hmNightStandalone.config.xdg.configFile ? "systemd/user/scoot-session.target";
      true
    )
    (
      assert !(hmAuthStandalone.config.xdg.configFile ? "systemd/user/scoot-session.target");
      true
    )
    # ...and absent with nothing to scope (an idle target file with no
    # unit wanting it starts nothing, so none is written).
    (
      assert !(hmOff.config.xdg.configFile ? "systemd/user/scoot-session.target");
      true
    )
    # No profile unit is left on the shared target: besides the five
    # pins above (idle, the notification daemon, clipboard, audio,
    # auth), the mako escape hatch's feed and the
    # profile-managed bar ride the same scope...
    (
      assert hmAudio.config.systemd.user.services.scoot-osd.Unit.PartOf == [ "scoot-session.target" ];
      true
    )
    (
      assert
        hmNotifMako.config.systemd.user.services.scoot-notify-sync.Unit.PartOf
        == [ "scoot-session.target" ];
      true
    )
    (
      assert
        hmDeskBar.config.systemd.user.services.scootbar.Install.WantedBy == [ "scoot-session.target" ];
      true
    )
    (
      assert hmDeskBar.config.systemd.user.services.scootbar.Unit.PartOf == [ "scoot-session.target" ];
      true
    )
    (
      assert hmDeskBar.config.systemd.user.services.scootbar.Unit.After == [ "scoot-session.target" ];
      true
    )
    # ...and on the NixOS side too (the system-wide bar unit beside the
    # session entry, in the profile's look)...
    (
      assert osDeskBar.config.systemd.user.services.scootbar.wantedBy == [ "scoot-session.target" ];
      true
    )
    (
      assert osDeskBar.config.systemd.user.services.scootbar.partOf == [ "scoot-session.target" ];
      true
    )
    (
      assert osDeskBar.config.systemd.user.services.scootbar.after == [ "scoot-session.target" ];
      true
    )
    # A standalone bar stays a generic `graphical-session.target` unit
    # on both sides: with no profile at all...
    (
      assert
        hmBarStandalone.config.systemd.user.services.scootbar.Install.WantedBy
        == [ "graphical-session.target" ];
      true
    )
    (
      assert
        hmBarStandalone.config.systemd.user.services.scootbar.Unit.PartOf == [ "graphical-session.target" ];
      true
    )
    (
      assert
        hmBarStandalone.config.systemd.user.services.scootbar.Unit.After == [ "graphical-session.target" ];
      true
    )
    (
      assert
        osBarStandalone.config.systemd.user.services.scootbar.wantedBy == [ "graphical-session.target" ];
      true
    )
    (
      assert
        osBarStandalone.config.systemd.user.services.scootbar.partOf == [ "graphical-session.target" ];
      true
    )
    (
      assert
        osBarStandalone.config.systemd.user.services.scootbar.after == [ "graphical-session.target" ];
      true
    )
    # ...and beside a profile that leaves the bar alone (the
    # `hmDeskBarOff`/`osDeskBarOff` shape with the user's own bar
    # enabled): still the shared target, so a bar under another
    # compositor starts even where the profile is on.
    (
      assert
        hmDeskBarOffStandalone.config.systemd.user.services.scootbar.Install.WantedBy
        == [ "graphical-session.target" ];
      true
    )
    (
      assert
        hmDeskBarOffStandalone.config.systemd.user.services.scootbar.Unit.PartOf
        == [ "graphical-session.target" ];
      true
    )
    (
      assert
        hmDeskBarOffStandalone.config.systemd.user.services.scootbar.Unit.After
        == [ "graphical-session.target" ];
      true
    )
    (
      assert
        osDeskBarOffStandalone.config.systemd.user.services.scootbar.wantedBy
        == [ "graphical-session.target" ];
      true
    )
    (
      assert
        osDeskBarOffStandalone.config.systemd.user.services.scootbar.partOf
        == [ "graphical-session.target" ];
      true
    )
    (
      assert
        osDeskBarOffStandalone.config.systemd.user.services.scootbar.after
        == [ "graphical-session.target" ];
      true
    )
    # ...while the bar's tray ordering survives the move on both sides
    # (an ordering against an absent unit does nothing).
    (
      assert hmDeskBar.config.systemd.user.services.scootbar.Unit.Before == [ "tray.target" ];
      true
    )
    (
      assert osDeskBar.config.systemd.user.services.scootbar.before == [ "tray.target" ];
      true
    )
  ];

  # --- start-rate-limit placement pins (issue #449) ---
  # systemd reads `StartLimitIntervalSec`/`StartLimitBurst` only in
  # `[Unit]` and logs "Unknown key ... in section [Service]" otherwise,
  # silently keeping the default burst limit (5 starts in 10 s). Every
  # profile unit that retries unendingly names the interval here, so a
  # future unit that puts it in `[Service]` fails `nix flake check` at
  # eval (the automounter, the one finite limit, is pinned last). `hmDeskBar` is the full profile beside the bar module: its
  # services are every user unit the profile can install.
  _startLimitPins = lib.optionals isLinux (
    let
      hmUnits = hmDeskBar.config.systemd.user.services;
      retryUnits = [
        "scoot-clipboard-store"
        "scoot-clipboard-primary-store"
        "scoot-idle"
        "scoot-audio-inhibit"
        "scoot-osd"
        "scoot-nightlight"
        "scootbar"
      ];
    in
    # The key sits in `[Unit]` on every retrying unit...
    (map (
      name:
      (
        assert hmUnits.${name}.Unit.StartLimitIntervalSec == 0;
        true
      )
    ) retryUnits)
    # ...and in `[Service]` on none of them, nor `StartLimitBurst`
    # in either section...
    ++ (map (
      name:
      (
        assert !(hmUnits.${name}.Service ? StartLimitIntervalSec);
        true
      )
    ) retryUnits)
    ++ (map (
      name:
      (
        assert !(hmUnits.${name}.Service ? StartLimitBurst);
        true
      )
    ) retryUnits)
    ++ (map (
      name:
      (
        assert !(hmUnits.${name}.Unit ? StartLimitBurst);
        true
      )
    ) retryUnits)
    # ...and no other profile unit smuggles either key into its
    # service section either (the sweep: every unit the profile can
    # install, not just the retrying seven)...
    ++ (map (
      name:
      (
        assert !((hmUnits.${name}.Service or { }) ? StartLimitIntervalSec);
        true
      )
    ) (builtins.attrNames hmUnits))
    ++ (map (
      name:
      (
        assert !((hmUnits.${name}.Service or { }) ? StartLimitBurst);
        true
      )
    ) (builtins.attrNames hmUnits))
    # ...and the NixOS bar unit keeps the same placement through
    # `unitConfig` (the NixOS side installs no other profile unit).
    ++ [
      (
        assert osDeskBar.config.systemd.user.services.scootbar.unitConfig.StartLimitIntervalSec == 0;
        true
      )
      (
        assert !(osDeskBar.config.systemd.user.services.scootbar.serviceConfig ? StartLimitIntervalSec);
        true
      )
      (
        assert !(osDeskBar.config.systemd.user.services.scootbar.serviceConfig ? StartLimitBurst);
        true
      )
    ]
    # ...and the automounter alone retries finitely (a malformed
    # `~/.config/udiskie/config.yml` of the user's fails every start):
    # both keys in `[Unit]`, and a limit that actually trips at the
    # unit's own restart pace -- starts land `RestartSec` apart, so the
    # burst-plus-one start must fall inside the interval (systemd's
    # default 5-in-10-s never trips at 2 s apart).
    ++ (
      let
        automount = hmUnits.scoot-automount;
      in
      [
        (
          assert automount.Unit.StartLimitIntervalSec == 60;
          true
        )
        (
          assert automount.Unit.StartLimitBurst == 5;
          true
        )
        (
          assert
            automount.Unit.StartLimitBurst * automount.Service.RestartSec
            < automount.Unit.StartLimitIntervalSec;
          true
        )
      ]
    )
  );

  # --- idle policy structural pins (fail `nix flake check` at eval) ---
  # Linux only, like the profile above: every evaluation here runs the
  # policy, whose tools refuse evaluation on Darwin (the null
  # degradation itself is pinned in `_darwinIdlePins`).
  _idlePins = lib.optionals isLinux [
    # The default locker is scootlock: the profile with nothing set
    # runs it (its package, no swaylock config, the `--ready-fd` locker
    # script behind both the lock event and before-sleep), and the
    # system side declares its PAM service beside swaylock's.
    (
      assert hmIdle.config.programs.scoot.desktop.idle.lock.daemon == "scootlock";
      true
    )
    # ...and a hand-set swaylock package beside the default daemon is
    # refused naming both fixes (never a session that silently stops
    # locking); with its daemon named it evaluates, and the flake's own
    # scootlock build passes the same check.
    (
      assert lib.any (
        m:
        lib.hasInfix "whose program is not `scootlock`" m && lib.hasInfix "daemon = \"swaylock-effects\"" m
      ) (failing hmLockPkgOnly.config);
      true
    )
    (
      assert allAssertionsHold hmLockPkgWithDaemon.config;
      true
    )
    (
      assert hmIdle.config.programs.scoot.desktop.idle.lock.package == fakeLockScoot;
      true
    )
    (
      assert lib.elem fakeLockScoot hmIdle.config.home.packages;
      true
    )
    (
      assert !(hmIdle.config.xdg.configFile ? "swaylock/config");
      true
    )
    (
      assert osIdle.config.programs.scoot.desktop.idle.lock.daemon == "scootlock";
      true
    )
    (
      assert lib.elem fakeLockScoot osIdle.config.environment.systemPackages;
      true
    )
    # scootlock as the locker (`lock.daemon = "scootlock"`): every
    # assertion holds, its package is the default (the overlay's), it
    # is installed, no swaylock config is written, and the swayidle
    # lines still run the one locker script.
    (
      assert allAssertionsHold hmIdleScootlock.config;
      true
    )
    (
      assert hmIdleScootlock.config.programs.scoot.desktop.idle.lock.package == fakeLockScoot;
      true
    )
    (
      assert lib.elem fakeLockScoot hmIdleScootlock.config.home.packages;
      true
    )
    (
      assert !(hmIdleScootlock.config.xdg.configFile ? "swaylock/config");
      true
    )
    (
      assert hmIdleScootlock.config.xdg.configFile ? "swayidle/config";
      true
    )
    (
      assert hmIdleScootlock.config.warnings == [ ];
      true
    )
    # ...swaylock settings beside it: one warning saying they are
    # ignored.
    (
      assert lib.any (
        w: lib.hasInfix "reads no swaylock settings" w
      ) hmIdleScootlockSettings.config.warnings;
      true
    )
    # ...the PAM warning names the `scootlock` service, and stays quiet
    # once the system has it.
    (
      assert lib.any (
        w: lib.hasInfix "no `security.pam.services.scootlock`" w
      ) hmScootlockOsNoPam.config.warnings;
      true
    )
    (
      assert !(lib.any (w: lib.hasInfix "security.pam.services" w) hmScootlockOsPam.config.warnings);
      true
    )
    # ...and on the system side both PAM services, whatever the
    # system-side daemon (the home side picks the locker that runs),
    # its package installed, neither with scoot off.
    (
      assert allAssertionsHold osIdleScootlock.config;
      true
    )
    (
      assert osIdleScootlock.config.security.pam.services ? scootlock;
      true
    )
    (
      assert osIdleScootlock.config.security.pam.services ? swaylock;
      true
    )
    (
      assert osIdleScootlock.config.programs.scoot.desktop.idle.lock.package == fakeLockScoot;
      true
    )
    (
      assert lib.elem fakeLockScoot osIdleScootlock.config.environment.systemPackages;
      true
    )
    (
      assert !(osPamOffScootlock.config.security.pam.services ? scootlock);
      true
    )
    (
      assert osIdle.config.security.pam.services ? scootlock;
      true
    )
    (
      assert osPamHomeLock.config.security.pam.services ? scootlock;
      true
    )
    (
      assert !(osPamOff.config.security.pam.services ? scootlock);
      true
    )
    # Home-manager: the whole policy on (units, files, tools beside
    # the profile's own)...
    (
      assert allAssertionsHold hmIdle.config;
      true
    )
    (
      assert hmIdle.config.systemd.user.services ? scoot-idle;
      true
    )
    (
      assert hmIdle.config.systemd.user.services ? scoot-audio-inhibit;
      true
    )
    (
      assert hmIdle.config.xdg.configFile ? "swayidle/config";
      true
    )
    (
      assert hmIdleSwaylock.config.xdg.configFile ? "swaylock/config";
      true
    )
    # ...bound to scoot's own session scope (`scoot-session.target`,
    # started by the launcher past the display import -- never the
    # shared `graphical-session.target`, which every other desktop
    # reaches too), retried rather than conditioned...
    (
      assert
        hmIdle.config.systemd.user.services.scoot-idle.Install.WantedBy == [ "scoot-session.target" ];
      true
    )
    (
      assert hmIdle.config.systemd.user.services.scoot-idle.Unit.PartOf == [ "scoot-session.target" ];
      true
    )
    (
      assert hmIdle.config.systemd.user.services.scoot-idle.Unit.After == [ "scoot-session.target" ];
      true
    )
    # ...and the audio inhibitor bound to the same scope...
    (
      assert
        hmIdle.config.systemd.user.services.scoot-audio-inhibit.Install.WantedBy
        == [ "scoot-session.target" ];
      true
    )
    (
      assert
        hmIdle.config.systemd.user.services.scoot-audio-inhibit.Unit.PartOf == [ "scoot-session.target" ];
      true
    )
    (
      assert
        hmIdle.config.systemd.user.services.scoot-audio-inhibit.Unit.After == [ "scoot-session.target" ];
      true
    )
    # ...waiting for each command (the before-sleep lock lands before
    # logind sleeps) from the generated config...
    (
      assert lib.hasInfix "/bin/swayidle -w -C "
        hmIdle.config.systemd.user.services.scoot-idle.Service.ExecStart;
      true
    )
    # ...exactly the forty-seven packages installed (swayidle, dim,
    # off, locker, inhibitor, the notification daemon, the clipboard slot's three, its
    # picker script, the launcher package and its script, the capture
    # slot's four tools and its three scripts, the night light's
    # tool, the OSD and its four scripts, the displays watcher, the
    # terminal and its `xdg-open` plumbing, both pickers' tools and
    # their scripts, the automounter, the agent and the secrets
    # client, the theme's nine -- no scoot package
    # set here, so nothing else -- plus the keymap's brightness,
    # volume and media tools; `brightnessctl` serves two features, so
    # it appears twice, and `scootlaunch` five (the clipboard picker, the
    # launcher, the capture chooser and both pickers' menus).
    (
      assert builtins.length hmIdle.config.home.packages == 50;
      true
    )
    (
      assert
        sorted hmIdle.config.home.packages == sorted [
          pkgs.swayidle
          pkgs.brightnessctl
          pkgs.wlopm
          fakeLockScoot
          (slotScriptDrv hmIdle "scoot-locker")
          pkgs.sway-audio-idle-inhibit
          fakeNotifyScoot
          leanClip
          pkgs.wl-clipboard
          fakeLaunchScoot
          (slotScriptDrv hmIdle "scoot-clipboard-pick")
          fakeLaunchScoot
          (slotScriptDrv hmIdle "scoot-launcher")
          pkgs.grim
          pkgs.slurp
          fakeLaunchScoot
          pkgs.wl-clipboard
          (slotScriptDrv hmIdle "scoot-capture-output")
          (slotScriptDrv hmIdle "scoot-capture-region")
          (slotScriptDrv hmIdle "scoot-capture-clipboard")
          pkgs.wob
          (slotScriptDrv hmIdle "scoot-osd")
          (slotScriptDrv hmIdle "scoot-volume")
          (slotScriptDrv hmIdle "scoot-brightness")
          (slotScriptDrv hmIdle "scoot-audio-sink")
          (slotScriptDrv hmIdle "scoot-displays")
          pkgs.wlsunset
          pkgs.polkit_gnome
          pkgs.libsecret
          pkgs.foot
          pkgs.xdg-utils
          pkgs.networkmanager
          fakeLaunchScoot
          (slotScriptDrv hmIdle "scoot-network-pick")
          pkgs.bluez
          fakeLaunchScoot
          (slotScriptDrv hmIdle "scoot-bluetooth-pick")
          defaultUdiskie
          pkgs.brightnessctl
          pkgs.wireplumber
          pkgs.playerctl
          mocuTheme
          pkgs.adwaita-icon-theme
          pkgs.inter
          pkgs.inter
          pkgs.jetbrains-mono
          pkgs.liberation_ttf
          pkgs.gyre-fonts
          pkgs.qt6Packages.qt6ct
          pkgs.adwaita-qt6
        ];
      true
    )
    # Without a look the policy runs on the fallback leaves (the
    # files and units are still there; the locker keeps the navy
    # screen, white ring and text, blur and message -- pinned by
    # content below).
    (
      assert allAssertionsHold hmIdleNoLook.config;
      true
    )
    (
      assert hmIdleNoLook.config.systemd.user.services ? scoot-idle;
      true
    )
    (
      assert hmIdleNoLook.config.xdg.configFile ? "swaylock/config";
      true
    )
    # The policy off: no units, no files beyond the profile's own --
    # but the notification daemon stays (its switch is its own, on
    # with the profile), the clipboard slot stays too (its switch is
    # its own as well) and the keymap stays too (the other child,
    # still on with the profile), so the notification daemon, the
    # clipboard watchers and
    # their tools stay.
    (
      assert allAssertionsHold hmIdleOff.config;
      true
    )
    (
      assert
        builtins.attrNames hmIdleOff.config.systemd.user.services == [
          "scoot-automount"
          "scoot-clipboard-primary-store"
          "scoot-clipboard-store"
          "scoot-displays"
          "scoot-nightlight"
          "scoot-osd"
          "scootnotify"
        ];
      true
    )
    (
      assert !(hmIdleOff.config.xdg.configFile ? "swayidle/config");
      true
    )
    (
      assert !(hmIdleOff.config.xdg.configFile ? "swaylock/config");
      true
    )
    (
      assert !(hmIdleOff.config.xdg.configFile ? "mako/config");
      true
    )
    (
      assert
        sorted hmIdleOff.config.home.packages == sorted [
          fakeNotifyScoot
          leanClip
          pkgs.wl-clipboard
          fakeLaunchScoot
          (slotScriptDrv hmIdleOff "scoot-clipboard-pick")
          fakeLaunchScoot
          (slotScriptDrv hmIdleOff "scoot-launcher")
          pkgs.grim
          pkgs.slurp
          fakeLaunchScoot
          pkgs.wl-clipboard
          (slotScriptDrv hmIdleOff "scoot-capture-output")
          (slotScriptDrv hmIdleOff "scoot-capture-region")
          (slotScriptDrv hmIdleOff "scoot-capture-clipboard")
          pkgs.wob
          (slotScriptDrv hmIdleOff "scoot-osd")
          (slotScriptDrv hmIdleOff "scoot-volume")
          (slotScriptDrv hmIdleOff "scoot-brightness")
          (slotScriptDrv hmIdleOff "scoot-audio-sink")
          (slotScriptDrv hmIdleOff "scoot-displays")
          pkgs.wlsunset
          pkgs.polkit_gnome
          pkgs.libsecret
          pkgs.foot
          pkgs.xdg-utils
          pkgs.networkmanager
          fakeLaunchScoot
          (slotScriptDrv hmIdleOff "scoot-network-pick")
          pkgs.bluez
          fakeLaunchScoot
          (slotScriptDrv hmIdleOff "scoot-bluetooth-pick")
          defaultUdiskie
          pkgs.brightnessctl
          pkgs.wireplumber
          pkgs.playerctl
          # ...and the default look's theme nine (cursor, icon, all
          # three faces, qt6ct and its Adwaita style).
          mocuTheme
          pkgs.adwaita-icon-theme
          pkgs.inter
          pkgs.inter
          pkgs.jetbrains-mono
          pkgs.liberation_ttf
          pkgs.gyre-fonts
          pkgs.qt6Packages.qt6ct
          pkgs.adwaita-qt6
        ];
      true
    )
    # The lock off: the policy stays (dim and screens-off), the locker
    # leaves (no config, no package, four policy tools plus the
    # notification daemon, the
    # clipboard slot's three, its picker script, the launcher package
    # and its script, the capture slot's four, the audio slot's OSD
    # and its four scripts, the displays watcher, the terminal and its
    # `xdg-open` plumbing, both pickers' tools and their scripts, the
    # automounter, the night light's tool, the agent and
    # the secrets client, and the keymap's three
    # left).
    (
      assert allAssertionsHold hmLockOff.config;
      true
    )
    (
      assert hmLockOff.config.systemd.user.services ? scoot-idle;
      true
    )
    (
      assert !(hmLockOff.config.xdg.configFile ? "swaylock/config");
      true
    )
    # 39 slot packages plus the default look's theme nine (the two metric-compatible families included).
    (
      assert builtins.length hmLockOff.config.home.packages == 48;
      true
    )
    # The inhibitor off: the policy without the audio hold (four
    # policy tools plus the notification daemon, the clipboard slot's three, its picker
    # script, the launcher package and its script, the capture slot's
    # four, the audio slot's OSD and its four scripts, the displays
    # watcher, the terminal and its `xdg-open` plumbing, both pickers'
    # tools and their scripts, the automounter, the night
    # light's tool, the agent and the secrets client, and the
    # keymap's three).
    (
      assert allAssertionsHold hmInhibitOff.config;
      true
    )
    (
      assert !(hmInhibitOff.config.systemd.user.services ? scoot-audio-inhibit);
      true
    )
    # 39 slot packages plus the default look's theme nine, and the
    # locker script beside the locker.
    (
      assert builtins.length hmInhibitOff.config.home.packages == 49;
      true
    )
    # Retimed, zeroed, rebound and recolored: every assertion still
    # holds (the content checks below prove the values land).
    (
      assert allAssertionsHold hmIdleTimeouts.config;
      true
    )
    (
      assert allAssertionsHold hmIdleZero.config;
      true
    )
    (
      assert allAssertionsHold hmLockCmd.config;
      true
    )
    (
      assert allAssertionsHold hmLockSettings.config;
      assert allAssertionsHold hmLockOwnImage.config;
      true
    )
    (
      assert allAssertionsHold hmThemeTargetOff.config;
      true
    )
    # Standalone (no profile): the policy runs, unthemed and unlocked
    # (the locker's opt-in stays off with it).
    (
      assert allAssertionsHold hmIdleStandalone.config;
      true
    )
    (
      assert hmIdleStandalone.config.systemd.user.services ? scoot-idle;
      true
    )
    (
      assert !(hmIdleStandalone.config.xdg.configFile ? "swaylock/config");
      true
    )
    # Refusals: the lock without the policy...
    (
      assert builtins.length (failing hmLockNoIdle.config) == 1;
      true
    )
    (
      assert lib.hasInfix "idle.lock.enable needs" (builtins.head (failing hmLockNoIdle.config));
      true
    )
    # ...the inhibitor without it...
    (
      assert builtins.length (failing hmInhibitNoIdle.config) == 1;
      true
    )
    (
      assert lib.hasInfix "idle.mediaInhibit.enable needs" (
        builtins.head (failing hmInhibitNoIdle.config)
      );
      true
    )
    # ...the policy with no swayidle to run it...
    (
      assert builtins.length (failing hmIdleNoPkg.config) == 1;
      true
    )
    (
      assert lib.hasInfix "idle.package is null" (builtins.head (failing hmIdleNoPkg.config));
      true
    )
    # ...a dim level outside 1..100, and a negative timeout.
    (
      assert builtins.length (failing hmIdleBadLevel.config) == 1;
      true
    )
    (
      assert lib.hasInfix "dimLevel" (builtins.head (failing hmIdleBadLevel.config));
      true
    )
    (
      assert builtins.length (failing hmIdleNeg.config) == 1;
      true
    )
    # ...an out-of-range dim level with the dim step off (the level is
    # unread then, so the range does not fire)...
    (
      assert allAssertionsHold hmIdleZeroBadLevel.config;
      true
    )
    # ...an empty lock action, and a quote-carrying one (each refused
    # naming the command)...
    (
      assert builtins.length (failing hmLockCmdEmpty.config) == 1;
      true
    )
    (
      assert lib.hasInfix "idle.lock.command" (builtins.head (failing hmLockCmdEmpty.config));
      true
    )
    (
      assert builtins.length (failing hmLockCmdQuote.config) == 1;
      true
    )
    (
      assert lib.hasInfix "idle.lock.command" (builtins.head (failing hmLockCmdQuote.config));
      true
    )
    # ...a newline at its end dropped, any other refused by name...
    (
      assert allAssertionsHold hmLockCmdTrailing.config;
      assert hmLockCmdTrailing.config.programs.scoot.desktop.idle.lock.command == "loginctl lock-session";
      true
    )
    (
      assert lib.all refusesNewline hmLockCmdNewlines;
      true
    )

    # NixOS: the profile installs the five policy tools, the
    # notification daemon, the
    # launcher, the clipboard slot's three, the capture slot's five,
    # the agent, the daemon and the secrets client, and the keymap's
    # three
    # beside scoot and scootbg, locks docked lids, and names the
    # locker's PAM service -- staying additive (no default session,
    # ever)...
    (
      assert allAssertionsHold osIdle.config;
      true
    )
    (
      assert
        sorted (withoutCatalog osIdle.config.environment.systemPackages) == sorted [
          fakePkg
          fakeBg
          pkgs.swayidle
          pkgs.brightnessctl
          pkgs.wlopm
          fakeLockScoot
          pkgs.sway-audio-idle-inhibit
          fakeNotifyScoot
          fakeLaunchScoot
          leanClip
          pkgs.wl-clipboard
          fakeLaunchScoot
          pkgs.xdg-desktop-portal-wlr
          pkgs.xdg-desktop-portal-gtk
          pkgs.grim
          pkgs.slurp
          fakeLaunchScoot
          pkgs.wob
          pkgs.pipewire
          pkgs.wlsunset
          pkgs.polkit_gnome
          pkgs.gnome-keyring
          pkgs.libsecret
          pkgs.foot
          pkgs.networkmanager
          fakeLaunchScoot
          pkgs.bluez
          fakeLaunchScoot
          defaultUdiskie
          pkgs.brightnessctl
          pkgs.wireplumber
          pkgs.playerctl
        ];
      true
    )
    (
      assert osIdle.config.services.logind.settings.Login.HandleLidSwitchDocked == "lock";
      true
    )
    (
      assert osIdle.config.security.pam.services ? swaylock;
      true
    )
    # ...scoot on with the desktop profile off at NixOS level: the
    # PAM service is still there (the home-manager side can enable
    # the lock on its own) -- and with scoot off: no service.
    (
      assert osPamHomeLock.config.security.pam.services ? swaylock;
      true
    )
    (
      assert !(osPamOff.config.security.pam.services ? swaylock);
      true
    )
    (
      assert osIdle.config.services.displayManager.defaultSession == null;
      true
    )
    # ...the policy off: the rule untouched (logind's own default
    # applies), the PAM service staying (the home side can lock on its
    # own) -- but the daemon stays (its switch is its
    # own), the clipboard slot stays too (its switch is its own as
    # well), the launcher stays too and the keymap stays too (the
    # other child), so the notification daemon, the launcher, the
    # clipboard tools and the
    # keymap's three stay...
    (
      assert allAssertionsHold osIdleOff.config;
      true
    )
    (
      assert osIdleOff.config.services.logind.settings.Login == { };
      true
    )
    (
      assert osIdleOff.config.security.pam.services ? swaylock;
      true
    )
    (
      assert
        sorted (withoutCatalog osIdleOff.config.environment.systemPackages) == sorted [
          fakePkg
          fakeBg
          fakeNotifyScoot
          fakeLaunchScoot
          leanClip
          pkgs.wl-clipboard
          fakeLaunchScoot
          pkgs.xdg-desktop-portal-wlr
          pkgs.xdg-desktop-portal-gtk
          pkgs.grim
          pkgs.slurp
          fakeLaunchScoot
          pkgs.wob
          pkgs.pipewire
          pkgs.wlsunset
          pkgs.polkit_gnome
          pkgs.gnome-keyring
          pkgs.libsecret
          pkgs.foot
          pkgs.networkmanager
          fakeLaunchScoot
          pkgs.bluez
          fakeLaunchScoot
          defaultUdiskie
          pkgs.brightnessctl
          pkgs.wireplumber
          pkgs.playerctl
        ];
      true
    )
    # ...the lock off: the PAM service staying (the home side can
    # lock on its own) and no locker, the lid rule still
    # locking (dim and screens-off still run from the home-manager
    # side, the launcher, the clipboard tools and the keymap's tools
    # beside them)...
    (
      assert allAssertionsHold osLockOff.config;
      true
    )
    (
      assert osLockOff.config.security.pam.services ? swaylock;
      true
    )
    (
      assert
        sorted (withoutCatalog osLockOff.config.environment.systemPackages) == sorted [
          fakePkg
          fakeBg
          pkgs.swayidle
          pkgs.brightnessctl
          pkgs.wlopm
          pkgs.sway-audio-idle-inhibit
          fakeNotifyScoot
          fakeLaunchScoot
          leanClip
          pkgs.wl-clipboard
          fakeLaunchScoot
          pkgs.xdg-desktop-portal-wlr
          pkgs.xdg-desktop-portal-gtk
          pkgs.grim
          pkgs.slurp
          fakeLaunchScoot
          pkgs.wob
          pkgs.pipewire
          pkgs.wlsunset
          pkgs.polkit_gnome
          pkgs.gnome-keyring
          pkgs.libsecret
          pkgs.foot
          pkgs.networkmanager
          fakeLaunchScoot
          pkgs.bluez
          fakeLaunchScoot
          defaultUdiskie
          pkgs.brightnessctl
          pkgs.wireplumber
          pkgs.playerctl
        ];
      true
    )
    (
      assert osLockOff.config.services.logind.settings.Login.HandleLidSwitchDocked == "lock";
      true
    )
    # ...an explicit lid rule winning over the profile's default...
    (
      assert allAssertionsHold osIdleLidOverride.config;
      true
    )
    (
      assert osIdleLidOverride.config.services.logind.settings.Login.HandleLidSwitchDocked == "ignore";
      true
    )
    # ...and the refusals naming the policy on this side as well.
    (
      assert builtins.length (failing osLockNoIdle.config) == 1;
      true
    )
    (
      assert lib.hasInfix "idle.lock.enable needs" (builtins.head (failing osLockNoIdle.config));
      true
    )
    (
      assert builtins.length (failing osIdleNoPkg.config) == 1;
      true
    )
    (
      assert lib.hasInfix "idle.package is null" (builtins.head (failing osIdleNoPkg.config));
      true
    )
    # ...and an empty lock action, and a quote-carrying one (each
    # refused naming the command on this side as well).
    (
      assert builtins.length (failing osLockCmdEmpty.config) == 1;
      true
    )
    (
      assert lib.hasInfix "idle.lock.command" (builtins.head (failing osLockCmdEmpty.config));
      true
    )
    (
      assert builtins.length (failing osLockCmdQuote.config) == 1;
      true
    )
    (
      assert lib.hasInfix "idle.lock.command" (builtins.head (failing osLockCmdQuote.config));
      true
    )
    (
      assert allAssertionsHold osLockCmdTrailing.config;
      assert osLockCmdTrailing.config.programs.scoot.desktop.idle.lock.command == "loginctl lock-session";
      true
    )
    (
      assert lib.all refusesNewline osLockCmdNewlines;
      true
    )
  ];

  # --- notification daemon structural pins (fail `nix flake check` at eval) ---
  # Linux only, like the policy above: every evaluation here runs the
  # daemon, whose package refuses evaluation on Darwin (the null
  # degradation itself is pinned in `_darwinNotifPins`).
  _notifPins = lib.optionals isLinux [
    # Home-manager: the whole slot on under the default daemon...
    (
      assert allAssertionsHold hmNotif.config;
      true
    )
    (
      assert hmNotif.config.programs.scoot.desktop.notifications.enable;
      true
    )
    (
      assert hmNotif.config.programs.scoot.desktop.notifications.daemon == "scootnotify";
      true
    )
    # ...running the test set's scootnotify stand-in (the pinned nixpkgs
    # carries none: the default is the very derivation the test set
    # layers, so a revert to no stand-in refuses loudly here)...
    (
      assert
        hmNotif.config.programs.scoot.desktop.notifications.package.drvPath == fakeNotifyScoot.drvPath;
      true
    )
    # ...and the NixOS side defaults to the same derivation (either
    # side alone names the same daemon)...
    (
      assert
        osNotif.config.programs.scoot.desktop.notifications.package.drvPath == fakeNotifyScoot.drvPath;
      true
    )
    # ...with no mako half left (no unit, no feed script, no mako
    # config: the profile default runs scootnotify, and the module
    # assertion forbids enabling both daemons at once)...
    (
      assert !(hmNotif.config.systemd.user.services ? mako);
      true
    )
    (
      assert !(hmNotif.config.systemd.user.services ? scoot-notify-sync);
      true
    )
    (
      assert !(hmNotif.config.xdg.configFile ? "mako/config");
      true
    )
    # ...and the default daemon actually running: the profile imports
    # the scootnotify module, auto-enabling it at `mkDefault`, with its
    # unit wanted by the session scope, its ExecStart on the package,
    # and its D-Bus activation file published...
    (
      assert hmNotif.config.programs.scootnotify.enable;
      true
    )
    (
      assert hmNotif.config.systemd.user.services ? scootnotify;
      true
    )
    (
      assert
        hmNotif.config.systemd.user.services.scootnotify.Install.WantedBy == [ "scoot-session.target" ];
      true
    )
    (
      assert lib.hasInfix "/bin/scootnotify daemon"
        hmNotif.config.systemd.user.services.scootnotify.Service.ExecStart;
      true
    )
    (
      assert hmNotif.config.xdg.dataFile ? "dbus-1/services/org.freedesktop.Notifications.service";
      true
    )
    # ...and the three binds on `scootnotify msg` (dismiss, DND toggle,
    # restore: absolute path, the module beside it enabling the daemon)...
    (
      assert
        hmNotif.config.programs.scoot.settings.binds."super+n"
        == "spawn ${fakeNotifyScoot}/bin/scootnotify msg dismiss --all";
      true
    )
    (
      assert
        hmNotif.config.programs.scoot.settings.binds."super+shift+n"
        == "spawn ${fakeNotifyScoot}/bin/scootnotify msg dnd toggle";
      true
    )
    (
      assert
        hmNotif.config.programs.scoot.settings.binds."super+ctrl+n"
        == "spawn ${fakeNotifyScoot}/bin/scootnotify msg restore";
      true
    )
    # ...and every `scootnotify` bind the profile renders is a command the
    # CLI accepts. The grammar mirrors `parse_args` in
    # `crates/scootnotify/src/cli.rs`: `msg dismiss` takes `--all` or a
    # `u32` id other than 0 (leading zeros and a `+` parse), `msg dnd` takes
    # nothing (reads) or on|off|toggle|status, `msg restore` takes nothing.
    # It is a mirror, not the parser: this check evaluates against the
    # `fakeNotifyScoot` stand-in, and building the real binary into an
    # eval-only check would cost a Rust build for a string test. The
    # grammar's own accepts and rejects are pinned below, so a drift on
    # either side shows as a failure here. The same strings run through the
    # real parser in `the_msg_grammar_matches_the_nix_bind_guard`
    # (`crates/scootnotify/src/cli/tests.rs`): update both together.
    (
      let
        # The id: digits, value 1..4294967295 (`u32::MAX`), zeros allowed
        # in front as `u32::from_str` allows.
        idOk =
          w:
          let
            m = builtins.match "\\+?0*([1-9][0-9]*)" w;
          in
          m != null
          && builtins.stringLength (builtins.head m) <= 10
          && lib.toInt (builtins.head m) <= 4294967295;
        # A bind's command string: a plain string, or the table form's
        # `action`; anything else is not a bind this guard can read.
        actionOf = b: if builtins.isAttrs b then b.action or null else b;
        accepted =
          b:
          let
            a = actionOf b;
            m = builtins.match "spawn [^ ]+/bin/scootnotify msg (dismiss|dnd|restore)( (.*))?" a;
            cmd = builtins.elemAt m 0;
            arg = builtins.elemAt m 2;
          in
          builtins.isString a
          && m != null
          && (
            if cmd == "dismiss" then
              arg != null && (arg == "--all" || idOk arg)
            else if cmd == "dnd" then
              arg == null
              || builtins.elem arg [
                "on"
                "off"
                "toggle"
                "status"
              ]
            else
              arg == null
          );
        ok = c: accepted "spawn /nix/store/x-scootnotify/bin/scootnotify msg ${c}";
        binds = hmNotif.config.programs.scoot.settings.binds;
        scootnotifyBinds = lib.filter (b: lib.hasInfix "/bin/scootnotify " (toString (actionOf b))) (
          lib.attrValues binds
        );
      in
      # the guard agrees with the CLI, accepting...
      assert ok "dismiss --all";
      assert ok "dismiss 1";
      assert ok "dismiss 4294967295";
      assert ok "dismiss 007";
      assert ok "dismiss +5";
      assert ok "dnd";
      assert ok "dnd status";
      assert ok "dnd on" && ok "dnd off" && ok "dnd toggle";
      assert ok "restore";
      # ...and refusing what the CLI refuses
      assert !ok "dismiss";
      assert !ok "dismiss 0";
      assert !ok "dismiss 000";
      assert !ok "dismiss 4294967296";
      assert !ok "dismiss 99999999999999999999";
      assert !ok "dismiss -1";
      assert !ok "dismiss 1 2";
      assert !ok "dismiss 5 --all";
      assert !ok "dnd maybe";
      assert !ok "dnd on off";
      assert !ok "restore now";
      # the table form is read through its `action`, not skipped
      assert accepted { action = "spawn /x/bin/scootnotify msg dismiss --all"; };
      assert !accepted { action = "spawn /x/bin/scootnotify msg dismiss 0"; };
      assert !accepted { };
      # every profile bind is a string or a table with a string action
      assert lib.all (
        b: builtins.isString b || (builtins.isAttrs b && builtins.isString (b.action or null))
      ) (lib.attrValues binds);
      assert scootnotifyBinds != [ ];
      assert lib.all accepted scootnotifyBinds;
      true
    )
    # ...spelled out (`desktop.notifications.daemon = "scootnotify"`,
    # nothing else): the profile default renders byte-identical to the
    # explicit switch -- same daemon, same derivation, same binds, same
    # units.
    (
      assert allAssertionsHold hmNotifScoot.config;
      true
    )
    (
      assert hmNotifScoot.config.programs.scoot.desktop.notifications.daemon == "scootnotify";
      true
    )
    (
      assert
        hmNotifScoot.config.programs.scoot.desktop.notifications.package.drvPath == fakeNotifyScoot.drvPath;
      true
    )
    (
      assert
        hmNotifScoot.config.programs.scoot.desktop.notifications.package.drvPath
        == hmNotif.config.programs.scoot.desktop.notifications.package.drvPath;
      true
    )
    (
      assert
        hmNotifScoot.config.programs.scoot.settings.binds == hmNotif.config.programs.scoot.settings.binds;
      true
    )
    (
      assert !(hmNotifScoot.config.systemd.user.services ? mako);
      true
    )
    (
      assert !(hmNotifScoot.config.systemd.user.services ? scoot-notify-sync);
      true
    )
    (
      assert !(hmNotifScoot.config.xdg.configFile ? "mako/config");
      true
    )
    (
      assert hmNotifScoot.config.programs.scootnotify.enable;
      true
    )
    (
      assert hmNotifScoot.config.systemd.user.services ? scootnotify;
      true
    )
    (
      assert
        hmNotifScoot.config.systemd.user.services.scootnotify.Service.ExecStart
        == hmNotif.config.systemd.user.services.scootnotify.Service.ExecStart;
      true
    )
    # The escape hatch (`desktop.notifications.daemon = "mako"`,
    # nothing else): the lean mako (no GTK stack), not stock nixpkgs
    # mako -- the pre-flip default, byte-identical (the content checks
    # below read the mako-shape files from here)...
    (
      assert allAssertionsHold hmNotifMako.config;
      true
    )
    (
      assert hmNotifMako.config.programs.scoot.desktop.notifications.daemon == "mako";
      true
    )
    (
      assert hmNotifMako.config.programs.scoot.desktop.notifications.package.drvPath == leanMako.drvPath;
      true
    )
    (
      assert hmNotifMako.config.programs.scoot.desktop.notifications.package.outPath != pkgs.mako.outPath;
      true
    )
    # ...the daemon bound to scoot's own session scope (started by the
    # launcher past the display import -- never the shared
    # `graphical-session.target`, which every other desktop reaches
    # too), retried rather than conditioned...
    (
      assert hmNotifMako.config.systemd.user.services.mako.Install.WantedBy == [ "scoot-session.target" ];
      true
    )
    (
      assert hmNotifMako.config.systemd.user.services.mako.Unit.PartOf == [ "scoot-session.target" ];
      true
    )
    (
      assert hmNotifMako.config.systemd.user.services.mako.Unit.After == [ "scoot-session.target" ];
      true
    )
    # ...activatable over D-Bus (a `Notify` with the daemon down
    # starts the unit through mako's activation file), running this
    # package's binary, reloaded through its `makoctl`...
    (
      assert hmNotifMako.config.systemd.user.services.mako.Service.Type == "dbus";
      true
    )
    (
      assert
        hmNotifMako.config.systemd.user.services.mako.Service.BusName == "org.freedesktop.Notifications";
      true
    )
    (
      assert lib.hasInfix "/bin/mako" hmNotifMako.config.systemd.user.services.mako.Service.ExecStart;
      true
    )
    (
      assert lib.hasInfix "/bin/makoctl reload"
        hmNotifMako.config.systemd.user.services.mako.Service.ExecReload;
      true
    )
    # ...gated on the display (an activation before the session
    # reaches the graphical target skips cleanly instead of spinning
    # restarts)...
    (
      assert lib.hasInfix "WAYLAND_DISPLAY"
        hmNotifMako.config.systemd.user.services.mako.Service.ExecCondition;
      true
    )
    # ...and the feed ordered after it, wanted by (and stopped with)
    # the same scope.
    (
      assert
        hmNotifMako.config.systemd.user.services.scoot-notify-sync.Install.WantedBy
        == [ "scoot-session.target" ];
      true
    )
    (
      assert
        hmNotifMako.config.systemd.user.services.scoot-notify-sync.Unit.PartOf
        == [ "scoot-session.target" ];
      true
    )
    # ...retrying unendingly with the burst key in `[Unit]` on both
    # escape-hatch units (the `_startLimitPins` sweep above reads the
    # default daemon's units; these two run only beside `daemon =
    # "mako"`, so their placement is pinned here).
    (
      assert hmNotifMako.config.systemd.user.services.mako.Unit.StartLimitIntervalSec == 0;
      true
    )
    (
      assert hmNotifMako.config.systemd.user.services.scoot-notify-sync.Unit.StartLimitIntervalSec == 0;
      true
    )
    (
      assert
        hmNotifMako.config.systemd.user.services.scoot-notify-sync.Unit.After == [
          "scoot-session.target"
          "mako.service"
        ];
      true
    )
    (
      assert lib.hasInfix "scoot-notify-sync --watch"
        hmNotifMako.config.systemd.user.services.scoot-notify-sync.Service.ExecStart;
      true
    )
    # ...and no scootnotify half beside the escape hatch (no unit, no
    # activation file, auto-enable off): the hatch runs mako only...
    (
      assert !(hmNotifMako.config.programs.scootnotify.enable or false);
      true
    )
    (
      assert !(hmNotifMako.config.systemd.user.services ? scootnotify);
      true
    )
    (
      assert !(hmNotifMako.config.xdg.dataFile ? "dbus-1/services/org.freedesktop.Notifications.service");
      true
    )
    # Without a look the mako escape hatch runs unthemed (the units
    # and the file are still there; mako keeps its own colors --
    # pinned by content below).
    (
      assert allAssertionsHold hmNotifNoLook.config;
      true
    )
    (
      assert hmNotifNoLook.config.systemd.user.services ? mako;
      true
    )
    (
      assert hmNotifNoLook.config.systemd.user.services ? scoot-notify-sync;
      true
    )
    (
      assert hmNotifNoLook.config.xdg.configFile ? "mako/config";
      true
    )
    # The daemon off: no units, no file beyond the profile's own, no
    # tool (the idle policy stays: this switch is its own).
    (
      assert allAssertionsHold hmNotifOff.config;
      true
    )
    (
      assert !(hmNotifOff.config.systemd.user.services ? mako);
      true
    )
    (
      assert !(hmNotifOff.config.systemd.user.services ? scoot-notify-sync);
      true
    )
    (
      assert !(hmNotifOff.config.xdg.configFile ? "mako/config");
      true
    )
    (
      assert hmNotifOff.config.systemd.user.services ? scoot-idle;
      true
    )
    # Standalone (no profile): the slot on under the default daemon
    # (no units from this file alone: the daemon's own unit comes from
    # `programs.scootnotify` beside this).
    (
      assert allAssertionsHold hmNotifStandalone.config;
      true
    )
    (
      assert !(hmNotifStandalone.config.systemd.user.services ? mako);
      true
    )
    (
      assert !(hmNotifStandalone.config.systemd.user.services ? scoot-notify-sync);
      true
    )
    (
      assert !(hmNotifStandalone.config.xdg.configFile ? "mako/config");
      true
    )
    # Rethemed, rebound and recolored: every assertion still holds
    # (the content checks below prove the values land).
    (
      assert allAssertionsHold hmNotifSettings.config;
      true
    )
    (
      assert allAssertionsHold hmNotifTargetOff.config;
      true
    )
    # Refusals: the daemon with no scootnotify to run it...
    (
      assert builtins.length (failing hmNotifNoPkg.config) == 1;
      true
    )
    (
      assert lib.hasInfix "notifications.package is null" (builtins.head (failing hmNotifNoPkg.config));
      true
    )
    # ...and an unknown daemon, an enum type error (verified by hand
    # to name the two valid values).
    (
      assert !hmNotifDaemonBogus.success;
      true
    )

    # With the package spelled out beside the default daemon...
    (
      assert hmNotifScootPkg.config.programs.scoot.desktop.notifications.daemon == "scootnotify";
      true
    )
    (
      assert allAssertionsHold hmNotifScootPkg.config;
      true
    )
    # ...with no mako half left (no unit, no feed script, no mako
    # config: the assertion above forbids both daemons at once)...
    (
      assert !(hmNotifScootPkg.config.systemd.user.services ? mako);
      true
    )
    (
      assert !(hmNotifScootPkg.config.systemd.user.services ? scoot-notify-sync);
      true
    )
    (
      assert !(hmNotifScootPkg.config.xdg.configFile ? "mako/config");
      true
    )
    # ...the profile already running the daemon unit (no extra import
    # needed) with its activation file...
    (
      assert hmNotifScootPkg.config.programs.scootnotify.enable;
      true
    )
    (
      assert hmNotifScootPkg.config.systemd.user.services ? scootnotify;
      true
    )
    (
      assert
        hmNotifScootPkg.config.xdg.dataFile ? "dbus-1/services/org.freedesktop.Notifications.service";
      true
    )
    # ...the three binds on `scootnotify msg` (dismiss, DND toggle,
    # restore: absolute path, the profile now carrying the module)...
    (
      assert
        hmNotifScootPkg.config.programs.scoot.settings.binds."super+n"
        == "spawn ${fakeNotifyScoot}/bin/scootnotify msg dismiss --all";
      true
    )
    (
      assert
        hmNotifScootPkg.config.programs.scoot.settings.binds."super+shift+n"
        == "spawn ${fakeNotifyScoot}/bin/scootnotify msg dnd toggle";
      true
    )
    (
      assert
        hmNotifScootPkg.config.programs.scoot.settings.binds."super+ctrl+n"
        == "spawn ${fakeNotifyScoot}/bin/scootnotify msg restore";
      true
    )
    # ...the duplicate module import enabling the daemon at `mkDefault`,
    # naming it by absolute path in the binds, and running its own
    # unit while mako's half stays down (same file twice merges)...
    (
      assert hmNotifScootFull.config.programs.scootnotify.enable;
      true
    )
    (
      assert allAssertionsHold hmNotifScootFull.config;
      true
    )
    (
      assert
        hmNotifScootFull.config.programs.scoot.settings.binds."super+n"
        == "spawn ${fakeNotifyScoot}/bin/scootnotify msg dismiss --all";
      true
    )
    (
      assert
        hmNotifScootFull.config.programs.scoot.settings.binds."super+shift+n"
        == "spawn ${fakeNotifyScoot}/bin/scootnotify msg dnd toggle";
      true
    )
    (
      assert
        hmNotifScootFull.config.programs.scoot.settings.binds."super+ctrl+n"
        == "spawn ${fakeNotifyScoot}/bin/scootnotify msg restore";
      true
    )
    (
      assert hmNotifScootFull.config.systemd.user.services ? scootnotify;
      true
    )
    (
      assert !(hmNotifScootFull.config.systemd.user.services ? mako);
      true
    )
    (
      assert !(hmNotifScootFull.config.systemd.user.services ? scoot-notify-sync);
      true
    )
    # ...the look layer on by default (the file carries no `look` key),
    # and `theme.targets.notifications.enable = false` writing
    # `look = false` with or without a look declared...
    (
      assert hmNotifScootFull.config.programs.scootnotify.settings == { };
      true
    )
    (
      assert hmNotifScootLookOff.config.programs.scootnotify.settings == { look = false; };
      true
    )
    (
      assert hmNotifScootLookOffNoLook.config.programs.scootnotify.settings == { look = false; };
      true
    )
    (
      assert
        hmNotifScootOverrides.config.programs.scootnotify.settings == {
          effects = {
            shadow = "soft";
            motion = "spring";
          };
          card.mark = "stripe";
        };
      true
    )
    (
      assert
        hmNotifScootOverrides.config.programs.scootlaunch.settings == {
          effects = {
            shadow = "soft";
            motion = "spring";
          };
        };
      true
    )
    # ...and enabling scootnotify explicitly beside daemon = "mako"
    # is refused (one bus name, one owner)...
    (
      assert builtins.length (failing hmNotifBoth.config) == 1;
      true
    )
    (
      assert lib.any (m: lib.hasInfix "only one daemon can own" m) (failing hmNotifBoth.config);
      true
    )
    # Without the overlay (raw nixpkgs, no scootnotify of its own)
    # the default daemon resolves to nothing: the package is null and
    # the slot refuses loudly naming the fix (apply the overlay, the
    # flake wrapper, or point at a daemon).
    (
      assert hmNotifNoOverlay.config.programs.scoot.desktop.notifications.daemon == "scootnotify";
      true
    )
    (
      assert hmNotifNoOverlay.config.programs.scoot.desktop.notifications.package == null;
      true
    )
    (
      assert lib.any (m: lib.hasInfix "notifications.package is null" m) (
        failing hmNotifNoOverlay.config
      );
      true
    )
    # ...and the same for the default locker: scootlock resolves to
    # nothing without the overlay, so the lock refuses loudly naming
    # the fix rather than locking with no locker.
    (
      assert hmNotifNoOverlay.config.programs.scoot.desktop.idle.lock.daemon == "scootlock";
      true
    )
    (
      assert hmNotifNoOverlay.config.programs.scoot.desktop.idle.lock.package == null;
      true
    )
    (
      assert lib.any (m: lib.hasInfix "idle.lock.package is null" m) (failing hmNotifNoOverlay.config);
      true
    )

    # NixOS: the profile installs the notification daemon beside
    # scoot and scootbg -- staying additive (no default session, ever)...
    (
      assert allAssertionsHold osNotif.config;
      true
    )
    (
      assert lib.any (p: p.drvPath == fakeNotifyScoot.drvPath) osNotif.config.environment.systemPackages;
      true
    )
    (
      assert !(lib.any (p: p.drvPath == leanMako.drvPath) osNotif.config.environment.systemPackages);
      true
    )
    (
      assert osNotif.config.services.displayManager.defaultSession == null;
      true
    )
    # ...and the default daemon actually runs: the profile imports the
    # scootnotify module, with its unit wanted by the session scope,
    # its ExecStart on the package, and its D-Bus activation published...
    (
      assert osNotif.config.programs.scootnotify.enable;
      true
    )
    (
      assert osNotif.config.systemd.user.services ? scootnotify;
      true
    )
    (
      assert osNotif.config.systemd.user.services.scootnotify.wantedBy == [ "scoot-session.target" ];
      true
    )
    (
      assert lib.hasInfix "/bin/scootnotify daemon"
        osNotif.config.systemd.user.services.scootnotify.serviceConfig.ExecStart;
      true
    )
    (
      assert osNotif.config.services.dbus.packages != [ ];
      true
    )
    # ...on the mako escape hatch the scootnotify unit stays down...
    (
      assert allAssertionsHold osNotifMako.config;
      true
    )
    (
      assert !(osNotifMako.config.systemd.user.services ? scootnotify);
      true
    )
    (
      assert !(osNotifMako.config.programs.scootnotify.enable or false);
      true
    )
    # ...the daemon off: the profile's own packages only...
    (
      assert allAssertionsHold osNotifOff.config;
      true
    )
    (
      assert
        !(lib.any (p: p.drvPath == fakeNotifyScoot.drvPath) osNotifOff.config.environment.systemPackages);
      true
    )
    # ...and the refusal naming the daemon on this side as well.
    (
      assert builtins.length (failing osNotifNoPkg.config) == 1;
      true
    )
    (
      assert lib.hasInfix "notifications.package is null" (builtins.head (failing osNotifNoPkg.config));
      true
    )
    # With the daemon spelled out on this side too: the package follows
    # the daemon (no second copy: the same derivation the home-manager
    # side installs)...
    (
      assert
        osNotifScoot.config.programs.scoot.desktop.notifications.package.drvPath == fakeNotifyScoot.drvPath;
      true
    )
    (
      assert lib.any (
        p: p.drvPath == fakeNotifyScoot.drvPath
      ) osNotifScoot.config.environment.systemPackages;
      true
    )
    (
      assert allAssertionsHold osNotifScoot.config;
      true
    )
    # ...and spelled out with the package explicit, the same derivation
    # (the default resolves the same stand-in the test set layers).
    (
      assert
        osNotifScootPkg.config.programs.scoot.desktop.notifications.package.drvPath
        == osNotifScoot.config.programs.scoot.desktop.notifications.package.drvPath;
      true
    )
    (
      assert lib.any (
        p: p.drvPath == fakeNotifyScoot.drvPath
      ) osNotifScootPkg.config.environment.systemPackages;
      true
    )
    (
      assert allAssertionsHold osNotifScootPkg.config;
      true
    )

    # With the bar module: the default daemon defines the feed's
    # `bell` module, and nothing of the push module. The bell's own
    # defaults are the center click and the DND right click, so the
    # table is empty and no click is pinned...
    (
      assert allAssertionsHold hmDeskBarNotif.config;
      true
    )
    (
      assert hmDeskBarNotif.config.programs.scootbar.settings.bell.notifications == { };
      true
    )
    (
      assert
        !(hmDeskBarNotif.config.programs.scootbar.settings.bell.notifications ? on-click)
        && !(hmDeskBarNotif.config.programs.scootbar.settings.bell.notifications ? on-right-click);
      true
    )
    (
      assert (hmDeskBarNotif.config.programs.scootbar.settings.push or { }) == { };
      true
    )
    # ...on the mako escape hatch the push module is defined with the
    # DND toggle through `makoctl` by absolute path, and no bell (mako
    # has no center to open)...
    (
      assert allAssertionsHold hmDeskBarNotifMako.config;
      true
    )
    (
      assert
        hmDeskBarNotifMako.config.programs.scootbar.settings.push.notifications.on-click.exec == [
          "${leanMako}/bin/makoctl"
          "mode"
          "-t"
          "do-not-disturb"
        ];
      true
    )
    (
      assert (hmDeskBarNotifMako.config.programs.scootbar.settings.bell or { }) == { };
      true
    )
    # ...and with the scootnotify module beside it the bell is the same
    # (no path is pinned: the default names the daemon on PATH).
    (
      assert allAssertionsHold hmDeskBarNotifScoot.config;
      true
    )
    (
      assert hmDeskBarNotifScoot.config.programs.scootbar.settings.bell.notifications == { };
      true
    )
    (
      assert (hmDeskBarNotifScoot.config.programs.scootbar.settings.push or { }) == { };
      true
    )
    # ...and with the daemon spelled out it renders byte-identical to
    # the profile default.
    (
      assert allAssertionsHold hmDeskBarNotifScootBare.config;
      true
    )
    (
      assert hmDeskBarNotifScootBare.config.programs.scootbar.settings.bell.notifications == { };
      true
    )
    (
      assert
        hmDeskBarNotifScootBare.config.programs.scootbar.configFile
        == hmDeskBarNotif.config.programs.scootbar.configFile;
      true
    )
    # ...a user's own bell binding winning per leaf (pinned
    # structurally: the table is defined empty, the user merges onto
    # it)...
    (
      assert
        (evalHomeDesktopWith [ ]
          {
            enable = true;
            package = fakePkg;
            wallpaper.package = fakeBg;
            desktop.enable = true;
            look = "linen";
          }
          {
            package = fakeBar;
            settings.bell.notifications.on-click.exec = [ "true" ];
          }
        ).config.programs.scootbar.settings.bell.notifications.on-click.exec == [ "true" ];
      true
    )
    # ...while a leftover push table under scootnotify collides with
    # the profile's bell (both claim the module id `notifications`):
    # refused at eval, naming the collision and the way out, not left
    # to refuse at bar startup.
    (
      assert
        builtins.length (
          failing
            (evalHomeDesktopWith [ ]
              {
                enable = true;
                package = fakePkg;
                wallpaper.package = fakeBg;
                desktop.enable = true;
                look = "linen";
              }
              {
                package = fakeBar;
                settings.push.notifications.on-click.exec = [ "true" ];
              }
            ).config
        ) == 1;
      true
    )
    (
      assert lib.any (m: lib.hasInfix "collides" m) (
        failing
          (evalHomeDesktopWith [ ]
            {
              enable = true;
              package = fakePkg;
              wallpaper.package = fakeBg;
              desktop.enable = true;
              look = "linen";
            }
            {
              package = fakeBar;
              settings.push.notifications.on-click.exec = [ "true" ];
            }
          ).config
      );
      true
    )
    # ...and the mirror: a bell table left behind after switching to
    # mako collides with the profile's push module, refused the same
    # way.
    (
      assert
        builtins.length (
          failing
            (evalHomeDesktopWith [ ]
              {
                enable = true;
                package = fakePkg;
                wallpaper.package = fakeBg;
                desktop.enable = true;
                look = "linen";
                desktop.notifications.daemon = "mako";
              }
              {
                package = fakeBar;
                settings.bell.notifications.on-click.exec = [ "true" ];
              }
            ).config
        ) == 1;
      true
    )
    (
      assert lib.any (m: lib.hasInfix "collides" m) (
        failing
          (evalHomeDesktopWith [ ]
            {
              enable = true;
              package = fakePkg;
              wallpaper.package = fakeBg;
              desktop.enable = true;
              look = "linen";
              desktop.notifications.daemon = "mako";
            }
            {
              package = fakeBar;
              settings.bell.notifications.on-click.exec = [ "true" ];
            }
          ).config
      );
      true
    )
    # ...and on NixOS too, in that side's look.
    (
      assert allAssertionsHold osDeskBar.config;
      true
    )
    (
      assert osDeskBar.config.programs.scootbar.settings.bell.notifications == { };
      true
    )
    (
      assert (osDeskBar.config.programs.scootbar.settings.push or { }) == { };
      true
    )
    # The state icons default to DejaVu Sans glyphs (hollow circle for
    # idle, solid dot for unread, crescent moon for DND)...
    (
      assert
        hmNotif.config.programs.scoot.desktop.notifications.bar.icons == {
          idle = "○";
          unread = "●";
          dnd = "☾";
        };
      true
    )
    # ...the mako push module's static icon is the idle one (the bell
    # draws its own, so scootnotify's table carries none)...
    (
      assert hmDeskBarNotifMako.config.programs.scootbar.settings.push.notifications.icon == "○";
      true
    )
    (
      assert !(hmDeskBarNotif.config.programs.scootbar.settings.bell.notifications ? icon);
      true
    )
    # ...each key overridable (custom idle reaches the push module,
    # empty DND reaches the option the feed reads)...
    (
      assert hmDeskBarNotifIcons.config.programs.scootbar.settings.push.notifications.icon == "✉";
      true
    )
    (
      assert hmDeskBarNotifIcons.config.programs.scoot.desktop.notifications.bar.icons.unread == "!";
      true
    )
    (
      assert hmDeskBarNotifIcons.config.programs.scoot.desktop.notifications.bar.icons.dnd == "";
      true
    )
    # ...an empty idle sets no static icon at all on the mako push
    # module (a quiet desktop shows nothing)...
    (
      assert
        !(
          (evalHomeDesktopWith [ ] {
            enable = true;
            package = fakePkg;
            wallpaper.package = fakeBg;
            desktop.enable = true;
            look = "linen";
            desktop.notifications.daemon = "mako";
            desktop.notifications.bar.icons.idle = "";
          } { package = fakeBar; }).config.programs.scootbar.settings.push.notifications
            ? icon
        );
      true
    )
    # ...and a two-glyph icon is refused at eval on the mako path,
    # naming the option (the bar refuses it per update at runtime)...
    (
      assert
        builtins.length (
          failing
            (evalHome {
              enable = true;
              desktop.notifications.enable = true;
              desktop.notifications.daemon = "mako";
              desktop.notifications.bar.icons.dnd = "ab";
            }).config
        ) == 1;
      true
    )
    (
      assert lib.any (m: lib.hasInfix "bar.icons" m) (
        failing
          (evalHome {
            enable = true;
            desktop.notifications.enable = true;
            desktop.notifications.daemon = "mako";
            desktop.notifications.bar.icons.dnd = "ab";
          }).config
      );
      true
    )
    # ...while under scootnotify the bell ignores the option, so the
    # same value is not refused for a setting that does nothing there.
    (
      assert
        builtins.length (
          failing
            (evalHome {
              enable = true;
              desktop.notifications.enable = true;
              desktop.notifications.bar.icons.dnd = "ab";
            }).config
        ) == 0;
      true
    )
    # With the daemon off, or the bar unmanaged, both tables stay
    # absent (the bar is entirely the user's then: no feed, no
    # toggle).
    (
      assert
        (hmDeskBarNoNotif.config.programs.scootbar.settings.bell or { }) == { }
        && (hmDeskBarNoNotif.config.programs.scootbar.settings.push or { }) == { };
      true
    )
    (
      assert
        (hmDeskBarOff.config.programs.scootbar.settings.bell or { }) == { }
        && (hmDeskBarOff.config.programs.scootbar.settings.push or { }) == { };
      true
    )
    (
      assert
        (osDeskBarOff.config.programs.scootbar.settings.bell or { }) == { }
        && (osDeskBarOff.config.programs.scootbar.settings.push or { }) == { };
      true
    )
    # With a bar built without the push feature: no eval failure; the
    # table and layout entry are left out (the file would refuse the table
    # at start), and one warning names the missing feature.
    (
      assert builtins.length (failing hmDeskBarNoPush.config) == 0;
      true
    )
    (
      assert lib.any (w: lib.hasInfix "needs the push" w) hmDeskBarNoPush.config.warnings;
      true
    )
    (
      assert
        (hmDeskBarNoPush.config.programs.scootbar.settings.bell or { }) == { }
        && !(builtins.elem "notifications" hmDeskBarNoPush.config.programs.scootbar.settings.right);
      true
    )
  ];

  # --- clipboard slot structural pins (fail `nix flake check` at eval) ---
  # Linux only, like the daemon above: every evaluation here runs the
  # slot, whose tools refuse evaluation on Darwin (the null degradation
  # itself is pinned in `_darwinClipPins`).
  _clipPins = lib.optionals isLinux [
    # Home-manager: the whole slot on (two watcher units, three tools
    # beside the profile's own)...
    (
      assert allAssertionsHold hmClip.config;
      true
    )
    (
      assert hmClip.config.programs.scoot.desktop.clipboard.enable;
      true
    )
    (
      assert hmClip.config.programs.scoot.desktop.clipboard.maxItems == 100;
      true
    )
    (
      assert hmClip.config.programs.scoot.desktop.clipboard.dbPath == null;
      true
    )
    # ...running the lean cliphist (no contrib pickers), not stock
    # nixpkgs cliphist: the default is the very derivation `leanClip`
    # names (same `drvPath`, so a revert to `pkgs.cliphist` fails
    # here), hence a different store path than stock...
    (
      assert hmClip.config.programs.scoot.desktop.clipboard.managerPackage.drvPath == leanClip.drvPath;
      true
    )
    (
      assert
        hmClip.config.programs.scoot.desktop.clipboard.managerPackage.outPath != pkgs.cliphist.outPath;
      true
    )
    # ...and the other two tools stock from nixpkgs...
    (
      assert
        hmClip.config.programs.scoot.desktop.clipboard.wlClipboardPackage.drvPath
        == pkgs.wl-clipboard.drvPath;
      true
    )
    (
      assert
        hmClip.config.programs.scoot.desktop.clipboard.menuPackage.drvPath == fakeLaunchScoot.drvPath;
      true
    )
    # ...and the NixOS side defaults to the same three derivations
    # (either side alone names the same tools)...
    (
      assert osClip.config.programs.scoot.desktop.clipboard.managerPackage.drvPath == leanClip.drvPath;
      true
    )
    (
      assert
        osClip.config.programs.scoot.desktop.clipboard.wlClipboardPackage.drvPath
        == pkgs.wl-clipboard.drvPath;
      true
    )
    (
      assert
        osClip.config.programs.scoot.desktop.clipboard.menuPackage.drvPath == fakeLaunchScoot.drvPath;
      true
    )
    (
      assert hmClip.config.systemd.user.services ? scoot-clipboard-store;
      true
    )
    (
      assert hmClip.config.systemd.user.services ? scoot-clipboard-primary-store;
      true
    )
    # ...both watchers bound to scoot's own session scope (started by
    # the launcher past the display import -- never the shared
    # `graphical-session.target`, which every other desktop reaches
    # too), retried rather than conditioned...
    (
      assert
        hmClip.config.systemd.user.services.scoot-clipboard-store.Install.WantedBy
        == [ "scoot-session.target" ];
      true
    )
    (
      assert
        hmClip.config.systemd.user.services.scoot-clipboard-store.Unit.PartOf == [ "scoot-session.target" ];
      true
    )
    (
      assert
        hmClip.config.systemd.user.services.scoot-clipboard-store.Unit.After == [ "scoot-session.target" ];
      true
    )
    (
      assert
        hmClip.config.systemd.user.services.scoot-clipboard-primary-store.Install.WantedBy
        == [ "scoot-session.target" ];
      true
    )
    (
      assert
        hmClip.config.systemd.user.services.scoot-clipboard-primary-store.Unit.PartOf
        == [ "scoot-session.target" ];
      true
    )
    (
      assert
        hmClip.config.systemd.user.services.scoot-clipboard-primary-store.Unit.After
        == [ "scoot-session.target" ];
      true
    )
    # ...watching through `wl-paste` (this package's binary, absolute so
    # it works off PATH), the primary watcher with `--primary`, each
    # running the store entry...
    (
      assert contains "${pkgs.wl-clipboard}/bin/wl-paste --watch"
        hmClip.config.systemd.user.services.scoot-clipboard-store.Service.ExecStart;
      true
    )
    (
      assert contains "${pkgs.wl-clipboard}/bin/wl-paste --primary --watch"
        hmClip.config.systemd.user.services.scoot-clipboard-primary-store.Service.ExecStart;
      true
    )
    (
      assert lib.hasSuffix "/bin/scoot-clipboard-store-entry" (
        clipEntryOf hmClip "scoot-clipboard-store"
      );
      true
    )
    # ...gated on the display (a start before the session reaches the
    # graphical target skips cleanly instead of spinning restarts)...
    (
      assert lib.hasInfix "WAYLAND_DISPLAY"
        hmClip.config.systemd.user.services.scoot-clipboard-store.Service.ExecCondition;
      true
    )
    # Without a look the slot runs unthemed (the units and the tools are
    # still there; the picker keeps its own style -- pinned by
    # content below).
    (
      assert allAssertionsHold hmClipNoLook.config;
      true
    )
    (
      assert hmClipNoLook.config.systemd.user.services ? scoot-clipboard-store;
      true
    )
    (
      assert hmClipNoLook.config.systemd.user.services ? scoot-clipboard-primary-store;
      true
    )
    # The slot off: no units, no tools beyond the profile's own (the
    # idle policy stays: this switch is its own).
    (
      assert allAssertionsHold hmClipOff.config;
      true
    )
    (
      assert !(hmClipOff.config.systemd.user.services ? scoot-clipboard-store);
      true
    )
    (
      assert !(hmClipOff.config.systemd.user.services ? scoot-clipboard-primary-store);
      true
    )
    (
      assert !(lib.any (p: (p.pname or "") == "cliphist") hmClipOff.config.home.packages);
      true
    )
    # ...`wl-clipboard` stays: the capture slot (on with the profile)
    # runs its clipboard bind from the same derivation -- and with
    # both slots off it leaves entirely...
    (
      assert lib.any (p: (p.pname or "") == "wl-clipboard") hmClipOff.config.home.packages;
      true
    )
    (
      assert !(lib.any (p: (p.pname or "") == "wl-clipboard") hmClipCaptureOff.config.home.packages);
      true
    )
    # ...scootlaunch stays: the launcher slot (on with the profile)
    # runs the same derivation.
    (
      assert lib.any (p: (p.pname or "") == "scootlaunch") hmClipOff.config.home.packages;
      true
    )
    (
      assert hmClipOff.config.systemd.user.services ? scoot-idle;
      true
    )
    # Standalone (no profile): the slot runs, unthemed.
    (
      assert allAssertionsHold hmClipStandalone.config;
      true
    )
    (
      assert hmClipStandalone.config.systemd.user.services ? scoot-clipboard-store;
      true
    )
    (
      assert hmClipStandalone.config.systemd.user.services ? scoot-clipboard-primary-store;
      true
    )
    # Rebounded, relocated and re-looked: every assertion still holds
    # (the content checks below prove the values land in the entry
    # script and the picker).
    (
      assert allAssertionsHold hmClipBounds.config;
      true
    )
    (
      assert allAssertionsHold hmClipTargetOff.config;
      true
    )
    (
      assert allAssertionsHold hmClipLookBurst.config;
      true
    )
    # Refusals: the slot with each tool missing...
    (
      assert builtins.length (failing hmClipNoManager.config) == 1;
      true
    )
    (
      assert lib.hasInfix "clipboard.managerPackage is null" (
        builtins.head (failing hmClipNoManager.config)
      );
      true
    )
    (
      assert builtins.length (failing hmClipNoTools.config) == 1;
      true
    )
    (
      assert lib.hasInfix "clipboard.wlClipboardPackage is null" (
        builtins.head (failing hmClipNoTools.config)
      );
      true
    )
    (
      assert builtins.length (failing hmClipNoMenu.config) == 1;
      true
    )
    (
      assert lib.hasInfix "clipboard.menuPackage is null" (builtins.head (failing hmClipNoMenu.config));
      true
    )
    # ...a history of nothing, and a db path in each refused shape
    # (`~`, relative, space, quote, `$`, backtick, `;`, empty -- each
    # naming a file the three render sites would disagree on)...
    (
      assert builtins.length (failing hmClipBadMax.config) == 1;
      true
    )
    (
      assert lib.hasInfix "maxItems" (builtins.head (failing hmClipBadMax.config));
      true
    )
    (
      assert builtins.length (failing hmClipBadDbTilde.config) == 1;
      true
    )
    (
      assert lib.hasInfix "clipboard.dbPath" (builtins.head (failing hmClipBadDbTilde.config));
      true
    )
    (
      assert builtins.length (failing hmClipBadDbRelative.config) == 1;
      true
    )
    (
      assert lib.hasInfix "clipboard.dbPath" (builtins.head (failing hmClipBadDbRelative.config));
      true
    )
    (
      assert builtins.length (failing hmClipBadDbSpace.config) == 1;
      true
    )
    (
      assert lib.hasInfix "clipboard.dbPath" (builtins.head (failing hmClipBadDbSpace.config));
      true
    )
    (
      assert builtins.length (failing hmClipBadDbQuote.config) == 1;
      true
    )
    (
      assert lib.hasInfix "clipboard.dbPath" (builtins.head (failing hmClipBadDbQuote.config));
      true
    )
    (
      assert builtins.length (failing hmClipBadDbNewline.config) == 1;
      true
    )
    (
      assert lib.hasInfix "clipboard.dbPath" (builtins.head (failing hmClipBadDbNewline.config));
      true
    )
    (
      assert builtins.length (failing hmClipBadDbDollar.config) == 1;
      true
    )
    (
      assert lib.hasInfix "clipboard.dbPath" (builtins.head (failing hmClipBadDbDollar.config));
      true
    )
    (
      assert builtins.length (failing hmClipBadDbBacktick.config) == 1;
      true
    )
    (
      assert lib.hasInfix "clipboard.dbPath" (builtins.head (failing hmClipBadDbBacktick.config));
      true
    )
    (
      assert builtins.length (failing hmClipBadDbSemi.config) == 1;
      true
    )
    (
      assert builtins.length (failing hmClipBadDbGlob.config) == 1;
      true
    )
    (
      assert builtins.length (failing hmClipBadDbPipe.config) == 1;
      true
    )
    (
      assert lib.hasInfix "clipboard.dbPath" (builtins.head (failing hmClipBadDbSemi.config));
      true
    )
    (
      assert builtins.length (failing hmClipBadDbEmpty.config) == 1;
      true
    )
    (
      assert lib.hasInfix "clipboard.dbPath" (builtins.head (failing hmClipBadDbEmpty.config));
      true
    )

    # NixOS: the profile installs the three tools beside scoot and
    # scootbg -- staying additive (no default session, ever)...
    (
      assert allAssertionsHold osClip.config;
      true
    )
    (
      assert lib.any (p: (p.pname or "") == "cliphist") osClip.config.environment.systemPackages;
      true
    )
    (
      assert lib.any (p: (p.pname or "") == "wl-clipboard") osClip.config.environment.systemPackages;
      true
    )
    (
      assert lib.any (p: (p.pname or "") == "scootlaunch") osClip.config.environment.systemPackages;
      true
    )
    (
      assert osClip.config.services.displayManager.defaultSession == null;
      true
    )
    # ...the slot off: the profile's own packages only...
    (
      assert allAssertionsHold osClipOff.config;
      true
    )
    (
      assert !(lib.any (p: (p.pname or "") == "cliphist") osClipOff.config.environment.systemPackages);
      true
    )
    (
      assert
        !(lib.any (p: (p.pname or "") == "wl-clipboard") osClipOff.config.environment.systemPackages);
      true
    )
    # ...scootlaunch stays: the launcher slot (on with the profile)
    # runs the same derivation.
    (
      assert lib.any (p: (p.pname or "") == "scootlaunch") osClipOff.config.environment.systemPackages;
      true
    )
    # ...and each refusal naming its tool on this side as well.
    (
      assert builtins.length (failing osClipNoManager.config) == 1;
      true
    )
    (
      assert lib.hasInfix "clipboard.managerPackage is null" (
        builtins.head (failing osClipNoManager.config)
      );
      true
    )
    (
      assert builtins.length (failing osClipNoTools.config) == 1;
      true
    )
    (
      assert lib.hasInfix "clipboard.wlClipboardPackage is null" (
        builtins.head (failing osClipNoTools.config)
      );
      true
    )
    (
      assert builtins.length (failing osClipNoMenu.config) == 1;
      true
    )
    (
      assert lib.hasInfix "clipboard.menuPackage is null" (builtins.head (failing osClipNoMenu.config));
      true
    )
  ];

  # --- apps structural pins (fail `nix flake check` at eval) ---
  # Linux only, like the slots above: the packages refuse evaluation
  # on Darwin (the null degradation itself is pinned in
  # `_darwinAppsPins`).
  _appsPins = lib.optionals isLinux [
    # Home-manager: the profile turns the terminal, both pickers and
    # the automounter on (assertions hold), the file manager staying
    # optional...
    (
      assert allAssertionsHold hmApps.config;
      true
    )
    (
      assert hmApps.config.programs.scoot.desktop.apps.terminal.enable;
      true
    )
    (
      assert !hmApps.config.programs.scoot.desktop.apps.fileManager.enable;
      true
    )
    (
      assert hmApps.config.programs.scoot.desktop.apps.network.enable;
      true
    )
    (
      assert hmApps.config.programs.scoot.desktop.apps.bluetooth.enable;
      true
    )
    (
      assert hmApps.config.programs.scoot.desktop.automount.enable;
      true
    )
    # ...foot from nixpkgs (the bind names it), `TERMINAL` set for
    # everything that asks, and `BROWSER` answering through the
    # scheme handler (no browser slot: a URL opens through
    # `xdg-open`, not a hardcoded browser)...
    (
      assert hmApps.config.programs.scoot.desktop.apps.terminal.package.drvPath == pkgs.foot.drvPath;
      true
    )
    (
      assert hmApps.config.systemd.user.sessionVariables.TERMINAL == "foot";
      true
    )
    (
      assert hmApps.config.systemd.user.sessionVariables.BROWSER == "xdg-open";
      true
    )
    # ...the user dirs created (Downloads, Pictures -- where the
    # capture slot writes -- and the rest)...
    (
      assert hmApps.config.xdg.userDirs.enable;
      true
    )
    (
      assert hmApps.config.xdg.userDirs.createDirectories;
      true
    )
    # ...no directory association without the manager (a dangling
    # entry would wedge `xdg-open` on a file that is not installed:
    # without it `xdg-open` fails loud instead)...
    (
      assert !hmApps.config.xdg.mimeApps.enable;
      true
    )
    # ...the pickers' tools stock from nixpkgs, each menu the one
    # scootlaunch the launcher already runs (same derivation, no second
    # copy)...
    (
      assert
        hmApps.config.programs.scoot.desktop.apps.network.cliPackage.drvPath == pkgs.networkmanager.drvPath;
      true
    )
    (
      assert
        hmApps.config.programs.scoot.desktop.apps.network.menuPackage.drvPath == fakeLaunchScoot.drvPath;
      true
    )
    (
      assert hmApps.config.programs.scoot.desktop.apps.bluetooth.cliPackage.drvPath == pkgs.bluez.drvPath;
      true
    )
    (
      assert
        hmApps.config.programs.scoot.desktop.apps.bluetooth.menuPackage.drvPath == fakeLaunchScoot.drvPath;
      true
    )
    # ...the automounter stock too (the shared default, keyring tests
    # off), trayless behind its unit (wanted
    # by the session scope, never the shared graphical target, so no
    # other desktop starts it; retried like the bar's unit)...
    (
      assert hmApps.config.programs.scoot.desktop.automount.package.drvPath == defaultUdiskie.drvPath;
      true
    )
    (
      assert
        hmApps.config.systemd.user.services.scoot-automount.Install.WantedBy == [ "scoot-session.target" ];
      true
    )
    (
      assert
        hmApps.config.systemd.user.services.scoot-automount.Unit.PartOf == [ "scoot-session.target" ];
      true
    )
    # (on udiskie's stock device rules: no `-c`, so the matcher run in
    # the content checks below judges what the unit runs, and a user's
    # own `config.yml` still applies)...
    (
      assert
        hmApps.config.systemd.user.services.scoot-automount.Service.ExecStart
        == "${lib.getExe' defaultUdiskie "udiskie"} -a -n -T";
      true
    )
    (
      assert lib.hasInfix "org.freedesktop.UDisks2"
        hmApps.config.systemd.user.services.scoot-automount.Service.ExecCondition;
      true
    )
    # ...yielding foot to home-manager's own `programs.foot` (its
    # package wins; two foot builds would collide in the profile)...
    (
      assert lib.any (p: (p.pname or "") == "foot") hmThemeUpstream.config.home.packages;
      true
    )
    (
      assert !(lib.any (p: (p.pname or "") == "foot") hmThemeUpstreamOn.config.home.packages);
      true
    )
    # ...and the NixOS side defaults to the same derivations (either
    # side alone names the same tools)...
    (
      assert osApps.config.programs.scoot.desktop.apps.terminal.package.drvPath == pkgs.foot.drvPath;
      true
    )
    (
      assert
        osApps.config.programs.scoot.desktop.apps.network.cliPackage.drvPath == pkgs.networkmanager.drvPath;
      true
    )
    (
      assert osApps.config.programs.scoot.desktop.apps.bluetooth.cliPackage.drvPath == pkgs.bluez.drvPath;
      true
    )
    (
      assert osApps.config.programs.scoot.desktop.automount.package.drvPath == defaultUdiskie.drvPath;
      true
    )
    # ...without a look: the slots run unthemed (fuzzel's own colors --
    # pinned by content below)...
    (
      assert allAssertionsHold hmAppsNoLook.config;
      true
    )
    # ...the file manager on: pcmanfm on PATH and the directory
    # association answering through its entry (overridable beside
    # the package, so a `thunar` names `thunar.desktop`)...
    (
      assert allAssertionsHold hmAppsFiles.config;
      true
    )
    (
      assert
        hmAppsFiles.config.programs.scoot.desktop.apps.fileManager.package.drvPath == pkgs.pcmanfm.drvPath;
      true
    )
    (
      assert hmAppsFiles.config.programs.scoot.desktop.apps.fileManager.desktopEntry == "pcmanfm.desktop";
      true
    )
    (
      assert hmAppsFiles.config.xdg.mimeApps.enable;
      true
    )
    (
      assert
        hmAppsFiles.config.xdg.mimeApps.defaultApplications."inode/directory" == [ "pcmanfm.desktop" ];
      true
    )
    (
      assert
        hmAppsFiles.config.xdg.mimeApps.defaultApplications."inode/mount-point" == [ "pcmanfm.desktop" ];
      true
    )
    # ...a user's own `xdg.userDirs`/`xdg.mimeApps` values winning
    # outright over the profile's (each leaf at `mkDefault`: plain
    # priority would be an evaluation conflict for the switches and a
    # concatenated list, in definition order, for the associations)...
    (
      assert allAssertionsHold hmAppsUserXdg.config;
      true
    )
    (
      assert !hmAppsUserXdg.config.xdg.userDirs.enable;
      true
    )
    (
      assert !hmAppsUserXdg.config.xdg.userDirs.createDirectories;
      true
    )
    (
      assert !hmAppsUserXdg.config.xdg.mimeApps.enable;
      true
    )
    (
      assert
        hmAppsUserXdg.config.xdg.mimeApps.defaultApplications."inode/directory" == [ "thunar.desktop" ];
      true
    )
    (
      assert
        hmAppsUserXdg.config.xdg.mimeApps.defaultApplications."inode/mount-point" == [
          "thunar.desktop"
          "pcmanfm.desktop"
        ];
      true
    )
    # ...the default editor unset: nothing installed, nothing set, no
    # text association (the file manager off too, so `mimeApps` stays
    # out entirely)...
    (
      assert hmApps.config.programs.scoot.desktop.apps.editor.default == null;
      true
    )
    (
      assert !(lib.any (p: (p.pname or "") == "neovim") hmApps.config.home.packages);
      true
    )
    (
      assert !(lib.any (p: (p.pname or "") == "helix") hmApps.config.home.packages);
      true
    )
    (
      assert !(hmApps.config.home.sessionVariables ? EDITOR);
      true
    )
    (
      assert !(hmApps.config.home.sessionVariables ? VISUAL);
      true
    )
    (
      assert !(hmApps.config.xdg.dataFile ? "applications/scoot-editor.desktop");
      true
    )
    # ...the default editor on (Neovim: installed, `EDITOR`/`VISUAL`
    # set, plain text answering through the terminal entry)...
    (
      assert allAssertionsHold hmAppsEditorNvim.config;
      true
    )
    (
      assert
        hmAppsEditorNvim.config.programs.scoot.desktop.apps.editor.package.drvPath == pkgs.neovim.drvPath;
      true
    )
    (
      assert lib.any (p: (p.pname or "") == "neovim") hmAppsEditorNvim.config.home.packages;
      true
    )
    (
      assert hmAppsEditorNvim.config.home.sessionVariables.EDITOR == "nvim";
      true
    )
    (
      assert hmAppsEditorNvim.config.home.sessionVariables.VISUAL == "nvim";
      true
    )
    (
      assert hmAppsEditorNvim.config.xdg.mimeApps.enable;
      true
    )
    (
      assert
        hmAppsEditorNvim.config.xdg.mimeApps.defaultApplications."text/plain" == [ "scoot-editor.desktop" ];
      true
    )
    (
      assert
        hmAppsEditorNvim.config.xdg.mimeApps.defaultApplications."text/*" == [ "scoot-editor.desktop" ];
      true
    )
    (
      assert lib.hasInfix "MimeType=text/plain;"
        hmAppsEditorNvim.config.xdg.dataFile."applications/scoot-editor.desktop".text;
      true
    )
    (
      assert lib.hasInfix "-e"
        hmAppsEditorNvim.config.xdg.dataFile."applications/scoot-editor.desktop".text;
      true
    )
    (
      assert lib.hasInfix "%F"
        hmAppsEditorNvim.config.xdg.dataFile."applications/scoot-editor.desktop".text;
      true
    )
    # ...the default editor as Helix (`hx` on `EDITOR`, the helix
    # package installed)...
    (
      assert allAssertionsHold hmAppsEditorHelix.config;
      true
    )
    (
      assert
        hmAppsEditorHelix.config.programs.scoot.desktop.apps.editor.package.drvPath == pkgs.helix.drvPath;
      true
    )
    (
      assert hmAppsEditorHelix.config.home.sessionVariables.EDITOR == "hx";
      true
    )
    (
      assert hmAppsEditorHelix.config.home.sessionVariables.VISUAL == "hx";
      true
    )
    # ...a user's own `EDITOR`/`VISUAL` and text association winning
    # outright over the profile's default...
    (
      assert allAssertionsHold hmAppsEditorUser.config;
      true
    )
    (
      assert hmAppsEditorUser.config.home.sessionVariables.EDITOR == "user-ed";
      true
    )
    (
      assert hmAppsEditorUser.config.home.sessionVariables.VISUAL == "user-vis";
      true
    )
    (
      assert
        hmAppsEditorUser.config.xdg.mimeApps.defaultApplications."text/plain" == [ "user-ed.desktop" ];
      true
    )
    # ...the default set with no package refusing (pinned by message
    # here, beside the other tool-missing refusals)...
    (
      assert builtins.length (failing hmAppsEditorNoPkg.config) == 1;
      true
    )
    (
      assert lib.hasInfix "apps.editor.package is null" (
        builtins.head (failing hmAppsEditorNoPkg.config)
      );
      true
    )
    # ...and the NixOS side defaulting to nothing from the slot
    # (nixpkgs' own `nano` default standing: null changes nothing),
    # while the editor default installs system-wide and sets it over
    # that default...
    (
      assert osApps.config.programs.scoot.desktop.apps.editor.default == null;
      true
    )
    (
      assert osApps.config.environment.variables.EDITOR == "nano";
      true
    )
    (
      assert !(osApps.config.environment.variables ? VISUAL);
      true
    )
    (
      assert !(lib.any (p: (p.pname or "") == "neovim") osApps.config.environment.systemPackages);
      true
    )
    (
      assert allAssertionsHold osAppsEditor.config;
      true
    )
    (
      assert lib.any (p: (p.pname or "") == "neovim") osAppsEditor.config.environment.systemPackages;
      true
    )
    (
      assert osAppsEditor.config.environment.variables.EDITOR == "nvim";
      true
    )
    (
      assert osAppsEditor.config.environment.variables.VISUAL == "nvim";
      true
    )
    # ...a user's own `EDITOR`/`VISUAL` winning outright over the
    # slot's `mkOverride 900` (plain beats 900)...
    (
      assert allAssertionsHold osAppsEditorUser.config;
      true
    )
    (
      assert osAppsEditorUser.config.environment.variables.EDITOR == "user-ed";
      true
    )
    (
      assert osAppsEditorUser.config.environment.variables.VISUAL == "user-vis";
      true
    )
    # ...`programs.neovim.defaultEditor` together with the slot's
    # default: both name `nvim`, so the pair evaluates...
    (
      assert allAssertionsHold osAppsEditorNeovim.config;
      true
    )
    (
      assert osAppsEditorNeovim.config.environment.variables.EDITOR == "nvim";
      true
    )
    (
      assert osAppsEditorNeovim.config.environment.sessionVariables.EDITOR == "nvim";
      true
    )
    # ...home-manager's own `services.udiskie` winning: one automounter
    # (two would race every insert and both ask for a passphrase), so
    # no unit of ours -- but udiskie stays on PATH, since home-manager's
    # module adds no package and `udiskie-umount` is the documented safe
    # removal...
    (
      assert allAssertionsHold hmAppsUdiskieOwned.config;
      true
    )
    (
      assert !(hmAppsUdiskieOwned.config.systemd.user.services ? scoot-automount);
      true
    )
    (
      assert lib.any (p: (p.pname or "") == "udiskie") hmAppsUdiskieOwned.config.home.packages;
      true
    )
    # ...the terminal off: no foot, no `TERMINAL`, no user dirs (the
    # manager stays off too, so nothing opens files -- while the
    # automounter keeps `xdg-open` and `BROWSER` for its Browse
    # action)...
    (
      assert allAssertionsHold hmAppsTermOff.config;
      true
    )
    (
      assert !(lib.any (p: (p.pname or "") == "foot") hmAppsTermOff.config.home.packages);
      true
    )
    (
      assert !(hmAppsTermOff.config.systemd.user.sessionVariables ? TERMINAL);
      true
    )
    (
      assert !hmAppsTermOff.config.xdg.userDirs.enable;
      true
    )
    (
      assert hmAppsTermOff.config.systemd.user.sessionVariables.BROWSER == "xdg-open";
      true
    )
    # ...the pickers off: no tools, no scripts, their binds unbound
    # (the keymap's own exact match in `_keysPins` pins the on
    # shape)...
    (
      assert allAssertionsHold hmAppsPickersOff.config;
      true
    )
    (
      assert !(hmAppsPickersOff.config.programs.scoot.settings.binds ? "super+w");
      true
    )
    (
      assert !(hmAppsPickersOff.config.programs.scoot.settings.binds ? "super+b");
      true
    )
    (
      assert !(lib.any (p: (p.name or "") == "scoot-network-pick") hmAppsPickersOff.config.home.packages);
      true
    )
    (
      assert
        !(lib.any (p: (p.name or "") == "scoot-bluetooth-pick") hmAppsPickersOff.config.home.packages);
      true
    )
    # ...the automounter off: no daemon, no unit (the profile's other
    # packages only)...
    (
      assert allAssertionsHold hmAppsAutomountOff.config;
      true
    )
    (
      assert !(hmAppsAutomountOff.config.systemd.user.services ? scoot-automount);
      true
    )
    (
      assert !(lib.any (p: (p.pname or "") == "udiskie") hmAppsAutomountOff.config.home.packages);
      true
    )
    # ...a user-set automounter package winning outright over the shared
    # default (vanilla udiskie here, with its keyring tests on)...
    (
      assert
        hmAppsUdiskieCustom.config.programs.scoot.desktop.automount.package.drvPath == pkgs.udiskie.drvPath;
      true
    )
    (
      assert
        hmAppsUdiskieCustom.config.systemd.user.services.scoot-automount.Service.ExecStart
        == "${lib.getExe' pkgs.udiskie "udiskie"} -a -n -T";
      true
    )
    # ...standalone (no profile): every slot runs, the unit scoped,
    # the session scope present for it...
    (
      assert allAssertionsHold hmAppsStandalone.config;
      true
    )
    (
      assert
        hmAppsStandalone.config.systemd.user.services.scoot-automount.Unit.PartOf
        == [ "scoot-session.target" ];
      true
    )
    (
      assert hmAppsStandalone.config.xdg.configFile ? "systemd/user/scoot-session.target";
      true
    )
    # ...opted out of picker theming (the look leaves fuzzel alone --
    # pinned by content below)...
    (
      assert !hmAppsTargetOff.config.programs.scoot.desktop.theme.targets.network.enable;
      true
    )
    (
      assert !hmAppsTargetOff.config.programs.scoot.desktop.theme.targets.bluetooth.enable;
      true
    )
    # ...and each refusal naming its tool (pinned by message here,
    # counted in `_darwinAppsPins` off Linux)...
    (
      assert builtins.length (failing hmAppsNoTerm.config) == 1;
      true
    )
    (
      assert lib.hasInfix "apps.terminal.package is null" (builtins.head (failing hmAppsNoTerm.config));
      true
    )
    (
      assert builtins.length (failing hmAppsNoFiles.config) == 1;
      true
    )
    (
      assert lib.hasInfix "apps.fileManager.package is null" (
        builtins.head (failing hmAppsNoFiles.config)
      );
      true
    )
    (
      assert builtins.length (failing hmAppsNoFilesEntry.config) == 1;
      true
    )
    (
      assert lib.hasInfix "fileManager.desktopEntry is" (
        builtins.head (failing hmAppsNoFilesEntry.config)
      );
      true
    )
    (
      assert builtins.length (failing hmAppsNoNetCli.config) == 1;
      true
    )
    (
      assert lib.hasInfix "apps.network.cliPackage is null" (
        builtins.head (failing hmAppsNoNetCli.config)
      );
      true
    )
    (
      assert builtins.length (failing hmAppsNoNetMenu.config) == 1;
      true
    )
    (
      assert lib.hasInfix "apps.network.menuPackage is null" (
        builtins.head (failing hmAppsNoNetMenu.config)
      );
      true
    )
    (
      assert builtins.length (failing hmAppsNoBlueCli.config) == 1;
      true
    )
    (
      assert lib.hasInfix "apps.bluetooth.cliPackage is null" (
        builtins.head (failing hmAppsNoBlueCli.config)
      );
      true
    )
    (
      assert builtins.length (failing hmAppsNoBlueMenu.config) == 1;
      true
    )
    (
      assert lib.hasInfix "apps.bluetooth.menuPackage is null" (
        builtins.head (failing hmAppsNoBlueMenu.config)
      );
      true
    )
    (
      assert builtins.length (failing hmAppsNoAutomountPkg.config) == 1;
      true
    )
    (
      assert lib.hasInfix "automount.package is null" (
        builtins.head (failing hmAppsNoAutomountPkg.config)
      );
      true
    )
    # ...the profile on the NixOS side: the terminal, both pickers
    # and the automounter on, the manager staying optional...
    (
      assert allAssertionsHold osApps.config;
      true
    )
    (
      assert osApps.config.programs.scoot.desktop.apps.terminal.enable;
      true
    )
    (
      assert !osApps.config.programs.scoot.desktop.apps.fileManager.enable;
      true
    )
    (
      assert osApps.config.programs.scoot.desktop.apps.network.enable;
      true
    )
    (
      assert osApps.config.programs.scoot.desktop.apps.bluetooth.enable;
      true
    )
    (
      assert osApps.config.programs.scoot.desktop.automount.enable;
      true
    )
    # ...their tools on PATH (foot for the bind, the CLIs for the
    # pickers and hand runs, udiskie for the unit and `udiskie-umount`)...
    (
      assert lib.any (p: (p.pname or "") == "foot") osApps.config.environment.systemPackages;
      true
    )
    (
      assert lib.any (p: (p.pname or "") == "networkmanager") osApps.config.environment.systemPackages;
      true
    )
    (
      assert lib.any (p: (p.pname or "") == "bluez") osApps.config.environment.systemPackages;
      true
    )
    (
      assert lib.any (p: (p.pname or "") == "udiskie") osApps.config.environment.systemPackages;
      true
    )
    # ...the udisks2 daemon running for the automounter (plain
    # `mkDefault`, so an explicit value still wins)...
    (
      assert osApps.config.services.udisks2.enable;
      true
    )
    # ...with `/etc/nvme` present, so udisksd's watch on it is an
    # inotify watch instead of GLib's 4-second retry on a missing
    # path...
    (
      assert osApps.config.environment.etc."nvme/.keep".text == "";
      true
    )
    # ...through `environment.etc`, never tmpfiles (which an immutable
    # `/etc` overlay refuses)...
    (
      assert osApps.config.systemd.tmpfiles.rules == [ ];
      true
    )
    # ...while neither NetworkManager nor the Bluetooth hardware is
    # touched (no takeover: the pickers only call the CLIs)...
    (
      assert !osApps.config.networking.networkmanager.enable;
      true
    )
    (
      assert !osApps.config.hardware.bluetooth.enable;
      true
    )
    # ...the file manager on: pcmanfm system-wide...
    (
      assert lib.any (p: (p.pname or "") == "pcmanfm") osAppsFiles.config.environment.systemPackages;
      true
    )
    # ...the terminal off: no foot system-wide...
    (
      assert !(lib.any (p: (p.pname or "") == "foot") osAppsTermOff.config.environment.systemPackages);
      true
    )
    # ...the pickers off: no CLIs system-wide...
    (
      assert
        !(lib.any (
          p: (p.pname or "") == "networkmanager"
        ) osAppsPickersOff.config.environment.systemPackages);
      true
    )
    (
      assert
        !(lib.any (p: (p.pname or "") == "bluez") osAppsPickersOff.config.environment.systemPackages);
      true
    )
    # ...the automounter off: no udisks2, no udiskie...
    (
      assert !osAppsAutomountOff.config.services.udisks2.enable;
      true
    )
    (
      assert !(osAppsAutomountOff.config.environment.etc ? "nvme/.keep");
      true
    )
    (
      assert
        !(lib.any (p: (p.pname or "") == "udiskie") osAppsAutomountOff.config.environment.systemPackages);
      true
    )
    # ...a user-set automounter package winning outright over the shared
    # default (vanilla udiskie here, with its keyring tests on)...
    (
      assert
        osAppsUdiskieCustom.config.programs.scoot.desktop.automount.package.drvPath == pkgs.udiskie.drvPath;
      true
    )
    # ...and each refusal naming its tool on this side as well.
    (
      assert builtins.length (failing osAppsNoTerm.config) == 1;
      true
    )
    (
      assert lib.hasInfix "apps.terminal.package is null" (builtins.head (failing osAppsNoTerm.config));
      true
    )
    (
      assert builtins.length (failing osAppsNoFiles.config) == 1;
      true
    )
    (
      assert lib.hasInfix "apps.fileManager.package is null" (
        builtins.head (failing osAppsNoFiles.config)
      );
      true
    )
    (
      assert builtins.length (failing osAppsNoNetCli.config) == 1;
      true
    )
    (
      assert lib.hasInfix "apps.network.cliPackage is null" (
        builtins.head (failing osAppsNoNetCli.config)
      );
      true
    )
    (
      assert builtins.length (failing osAppsNoNetMenu.config) == 1;
      true
    )
    (
      assert lib.hasInfix "apps.network.menuPackage is null" (
        builtins.head (failing osAppsNoNetMenu.config)
      );
      true
    )
    (
      assert builtins.length (failing osAppsNoBlueCli.config) == 1;
      true
    )
    (
      assert lib.hasInfix "apps.bluetooth.cliPackage is null" (
        builtins.head (failing osAppsNoBlueCli.config)
      );
      true
    )
    (
      assert builtins.length (failing osAppsNoBlueMenu.config) == 1;
      true
    )
    (
      assert lib.hasInfix "apps.bluetooth.menuPackage is null" (
        builtins.head (failing osAppsNoBlueMenu.config)
      );
      true
    )
    (
      assert builtins.length (failing osAppsNoAutomountPkg.config) == 1;
      true
    )
    (
      assert lib.hasInfix "automount.package is null" (
        builtins.head (failing osAppsNoAutomountPkg.config)
      );
      true
    )
    # The bar half: with the bar module beside the profile, a click on
    # either module opens the picker the keyboard binds open (the same
    # script, by absolute path), fed the bar's own list...
    (
      assert allAssertionsHold hmDeskBar.config;
      true
    )
    (
      assert
        hmDeskBar.config.programs.scootbar.settings.network.menu-command == [
          (slotScriptBin hmDeskBar "scoot-network-pick")
          "menu"
        ];
      true
    )
    (
      assert
        hmDeskBar.config.programs.scootbar.settings.network.connect-command == [
          (slotScriptBin hmDeskBar "scoot-network-pick")
          "connect"
        ];
      true
    )
    (
      assert
        hmDeskBar.config.programs.scootbar.settings.bluetooth.menu-command == [
          (slotScriptBin hmDeskBar "scoot-bluetooth-pick")
          "menu"
        ];
      true
    )
    # ...the bluetooth module's click opening the whole picker, not
    # toggling the adapter's power (one stray click would drop a
    # Bluetooth keyboard)...
    (
      assert
        hmDeskBar.config.programs.scootbar.settings.bluetooth.on-click == {
          exec = [
            (slotScriptBin hmDeskBar "scoot-bluetooth-pick")
            "pick"
          ];
        };
      true
    )
    # ...a click the user binds winning whole, in any of its shapes
    # (an action name, or a command of their own, never merged with
    # ours)...
    (
      assert
        let
          click =
            value:
            (evalHomeDesktop
              {
                enable = true;
                package = fakePkg;
                wallpaper.package = fakeBg;
                desktop.enable = true;
                look = "linen";
              }
              {
                package = fakeBar;
                settings.bluetooth.on-click = value;
              }
            ).config.programs.scootbar.settings.bluetooth.on-click;
        in
        click "toggle" == "toggle"
        && click { exec = [ "mine" ]; } == { exec = [ "mine" ]; }
        && click { scoot = "quit"; } == { scoot = "quit"; };
      true
    )
    # ...a command the user sets winning per key (the other stays
    # wired)...
    (
      assert
        let
          bar =
            (evalHomeDesktop
              {
                enable = true;
                package = fakePkg;
                wallpaper.package = fakeBg;
                desktop.enable = true;
                look = "linen";
              }
              {
                package = fakeBar;
                settings.network.menu-command = [ "mine" ];
              }
            ).config.programs.scootbar.settings;
        in
        bar.network.menu-command == [ "mine" ] && lib.last bar.network.connect-command == "connect";
      true
    )
    # ...nothing wired with the pickers off, with the bar left to the
    # user, or on the NixOS side (only the home-manager side builds
    # the scripts)...
    (
      assert !(hmDeskBarPickersOff.config.programs.scootbar.settings ? network);
      true
    )
    (
      assert !(hmDeskBarPickersOff.config.programs.scootbar.settings ? bluetooth);
      true
    )
    (
      assert !(hmDeskBarOff.config.programs.scootbar.settings ? network);
      true
    )
    (
      assert !(hmDeskBarOff.config.programs.scootbar.settings ? bluetooth);
      true
    )
    (
      assert !(osDeskBar.config.programs.scootbar.settings ? network);
      true
    )
    (
      assert !(osDeskBar.config.programs.scootbar.settings ? bluetooth);
      true
    )
    # ...and only for a module the bar has built in.
    (
      assert !(hmDeskBarNoNetModule.config.programs.scootbar.settings ? network);
      true
    )
    (
      assert
        hmDeskBarNoNetModule.config.programs.scootbar.settings.bluetooth.menu-command == [
          (slotScriptBin hmDeskBarNoNetModule "scoot-bluetooth-pick")
          "menu"
        ];
      true
    )
  ];

  # --- launcher structural pins (fail `nix flake check` at eval) ---
  # Linux only, like the slots above: the package refuses evaluation
  # on Darwin (the null degradation itself is pinned in
  # `_darwinLaunchPins`).
  _launchPins = lib.optionals isLinux [
    # Home-manager: the whole slot on (the package beside the
    # profile's own, the wrapper script beside the keymap's binds)...
    (
      assert allAssertionsHold hmLaunch.config;
      true
    )
    (
      assert hmLaunch.config.programs.scoot.desktop.launcher.enable;
      true
    )
    (
      assert hmLaunch.config.programs.scoot.desktop.launcher.daemon == "scootlaunch";
      true
    )
    # ...running the launcher default (the same derivation the
    # clipboard picker runs: one menu, no second copy -- the same
    # `drvPath` on both sides, so a divergent package fails here)...
    (
      assert hmLaunch.config.programs.scoot.desktop.launcher.package.drvPath == fakeLaunchScoot.drvPath;
      true
    )
    (
      assert
        hmLaunch.config.programs.scoot.desktop.launcher.package.drvPath
        == hmLaunch.config.programs.scoot.desktop.clipboard.menuPackage.drvPath;
      true
    )
    (
      assert osLaunch.config.programs.scoot.desktop.launcher.package.drvPath == fakeLaunchScoot.drvPath;
      true
    )
    # ...installed beside the profile's own (NixOS: system-wide)...
    (
      assert lib.any (p: (p.pname or "") == "scootlaunch") hmLaunch.config.home.packages;
      true
    )
    (
      assert lib.any (p: (p.name or "") == "scoot-launcher") hmLaunch.config.home.packages;
      true
    )
    (
      assert lib.any (p: (p.pname or "") == "scootlaunch") osLaunch.config.environment.systemPackages;
      true
    )
    # ...both binds through the wrapper script (drun by default, PATH
    # executables on the run bind)...
    (
      assert
        hmLaunch.config.programs.scoot.settings.binds."super+d"
        == "spawn ${slotScriptBin hmLaunch "scoot-launcher"}";
      true
    )
    (
      assert
        hmLaunch.config.programs.scoot.settings.binds."ctrl+alt+space"
        == "spawn ${slotScriptBin hmLaunch "scoot-launcher"} --list-executables-in-path";
      true
    )
    # Without a look the slot runs unthemed (the binary and the binds
    # are still there; the launcher keeps its own style --
    # pinned by content below).
    (
      assert allAssertionsHold hmLaunchNoLook.config;
      true
    )
    (
      assert hmLaunchNoLook.config.programs.scoot.settings.binds ? "super+d";
      true
    )
    (
      assert hmLaunchNoLook.config.programs.scoot.settings.binds ? "ctrl+alt+space";
      true
    )
    # The slot off: no package, no binds, no script beyond the
    # profile's own (the idle policy stays: this switch is its own).
    (
      assert allAssertionsHold hmLaunchOff.config;
      true
    )
    (
      assert !(hmLaunchOff.config.programs.scoot.settings.binds ? "super+d");
      true
    )
    (
      assert !(hmLaunchOff.config.programs.scoot.settings.binds ? "ctrl+alt+space");
      true
    )
    # ...scootlaunch stays: the clipboard picker (on with the profile)
    # runs the same derivation -- but the launcher script leaves with
    # the slot.
    (
      assert lib.any (p: (p.pname or "") == "scootlaunch") hmLaunchOff.config.home.packages;
      true
    )
    (
      assert !(lib.any (p: (p.name or "") == "scoot-launcher") hmLaunchOff.config.home.packages);
      true
    )
    (
      assert hmLaunchOff.config.systemd.user.services ? scoot-idle;
      true
    )
    (
      assert allAssertionsHold osLaunchOff.config;
      true
    )
    # ...scootlaunch stays system-wide too: the clipboard slot (on with
    # the profile) installs the same derivation.
    (
      assert lib.any (p: (p.pname or "") == "scootlaunch") osLaunchOff.config.environment.systemPackages;
      true
    )
    # Standalone (no profile): the binary on PATH, unthemed, no binds
    # (those need the keymap).
    (
      assert allAssertionsHold hmLaunchStandalone.config;
      true
    )
    (
      assert lib.any (p: (p.pname or "") == "scootlaunch") hmLaunchStandalone.config.home.packages;
      true
    )
    (
      assert !(hmLaunchStandalone.config.programs.scoot.settings ? binds);
      true
    )
    # Re-looked and opted out: every assertion still holds (the
    # content checks below prove the flags land in the script).
    (
      assert allAssertionsHold hmLaunchTargetOff.config;
      true
    )
    (
      assert allAssertionsHold hmLaunchLookBurst.config;
      true
    )
    # Refusals: the slot with no launcher to run it...
    (
      assert builtins.length (failing hmLaunchNoPkg.config) == 1;
      true
    )
    (
      assert lib.hasInfix "launcher.package is null" (builtins.head (failing hmLaunchNoPkg.config));
      true
    )
    (
      assert builtins.length (failing osLaunchNoPkg.config) == 1;
      true
    )
    (
      assert lib.hasInfix "launcher.package is null" (builtins.head (failing osLaunchNoPkg.config));
      true
    )
    # ...and an unknown daemon, which is an option type error (the
    # `enum`'s own message names the valid value), caught here by
    # `tryEval`.
    (
      assert !hmLaunchDaemonBogus.success;
      true
    )
    # The explicit switch (`desktop.launcher.daemon = "scootlaunch"`,
    # the default spelled out): the slot runs, every assertion holds,
    # and the same derivation sits behind the launcher and every menu
    # (launcher, clipboard, both pickers, the capture chooser) -- one
    # menu, no second copy.
    (
      assert allAssertionsHold hmLaunchScoot.config;
      true
    )
    (
      assert hmLaunchScoot.config.programs.scoot.desktop.launcher.daemon == "scootlaunch";
      true
    )
    (
      assert
        hmLaunchScoot.config.programs.scoot.desktop.launcher.package.drvPath == fakeLaunchScoot.drvPath;
      true
    )
    (
      assert
        hmLaunchScoot.config.programs.scoot.desktop.clipboard.menuPackage.drvPath
        == hmLaunchScoot.config.programs.scoot.desktop.launcher.package.drvPath;
      true
    )
    (
      assert
        hmLaunchScoot.config.programs.scoot.desktop.apps.network.menuPackage.drvPath
        == hmLaunchScoot.config.programs.scoot.desktop.launcher.package.drvPath;
      true
    )
    (
      assert
        hmLaunchScoot.config.programs.scoot.desktop.apps.bluetooth.menuPackage.drvPath
        == hmLaunchScoot.config.programs.scoot.desktop.launcher.package.drvPath;
      true
    )
    (
      assert
        hmLaunchScoot.config.programs.scoot.desktop.capture.menuPackage.drvPath
        == hmLaunchScoot.config.programs.scoot.desktop.launcher.package.drvPath;
      true
    )
    # ...installed beside the profile's own, and the binds unchanged
    # (drun by default, PATH executables on the run bind -- scootlaunch
    # keeps `--list-executables-in-path` as an alias for `--run`).
    (
      assert lib.any (p: (p.name or "") == "scoot-launcher") hmLaunchScoot.config.home.packages;
      true
    )
    (
      assert
        hmLaunchScoot.config.programs.scoot.settings.binds."super+d"
        == "spawn ${slotScriptBin hmLaunchScoot "scoot-launcher"}";
      true
    )
    (
      assert
        hmLaunchScoot.config.programs.scoot.settings.binds."ctrl+alt+space"
        == "spawn ${slotScriptBin hmLaunchScoot "scoot-launcher"} --list-executables-in-path";
      true
    )
    # The escape hatch (`desktop.launcher.daemon = "fuzzel"`, nothing
    # else): stock nixpkgs fuzzel behind the slot and every menu, every
    # assertion holding -- the pre-flip default, byte-identical (the
    # content checks below read the fuzzel-shape scripts from here).
    (
      assert allAssertionsHold hmLaunchFuzzel.config;
      true
    )
    (
      assert hmLaunchFuzzel.config.programs.scoot.desktop.launcher.daemon == "fuzzel";
      true
    )
    (
      assert hmLaunchFuzzel.config.programs.scoot.desktop.launcher.package.drvPath == pkgs.fuzzel.drvPath;
      true
    )
    (
      assert
        hmLaunchFuzzel.config.programs.scoot.desktop.clipboard.menuPackage.drvPath == pkgs.fuzzel.drvPath;
      true
    )
    (
      assert
        hmLaunchFuzzel.config.programs.scoot.desktop.apps.network.menuPackage.drvPath
        == pkgs.fuzzel.drvPath;
      true
    )
    (
      assert
        hmLaunchFuzzel.config.programs.scoot.desktop.apps.bluetooth.menuPackage.drvPath
        == pkgs.fuzzel.drvPath;
      true
    )
    (
      assert
        hmLaunchFuzzel.config.programs.scoot.desktop.capture.menuPackage.drvPath == pkgs.fuzzel.drvPath;
      true
    )
    (
      assert lib.any (p: (p.pname or "") == "fuzzel") hmLaunchFuzzel.config.home.packages;
      true
    )
    # Without the overlay (raw nixpkgs, no scootlaunch of its own) the
    # launcher default resolves to nothing: the package and every menu
    # following it are null, and the slots refuse loudly naming the fix
    # (apply the overlay, the flake wrapper, or point at a menu).
    (
      assert hmLaunchNoOverlay.config.programs.scoot.desktop.launcher.daemon == "scootlaunch";
      true
    )
    (
      assert hmLaunchNoOverlay.config.programs.scoot.desktop.launcher.package == null;
      true
    )
    (
      assert hmLaunchNoOverlay.config.programs.scoot.desktop.clipboard.menuPackage == null;
      true
    )
    (
      assert hmLaunchNoOverlay.config.programs.scoot.desktop.apps.network.menuPackage == null;
      true
    )
    (
      assert hmLaunchNoOverlay.config.programs.scoot.desktop.apps.bluetooth.menuPackage == null;
      true
    )
    (
      assert hmLaunchNoOverlay.config.programs.scoot.desktop.capture.menuPackage == null;
      true
    )
    (
      assert lib.any (m: lib.hasInfix "launcher.package is null" m) (failing hmLaunchNoOverlay.config);
      true
    )
    (
      assert lib.any (m: lib.hasInfix "clipboard.menuPackage is null" m) (
        failing hmLaunchNoOverlay.config
      );
      true
    )
  ];

  # --- launcher off Linux (fail `nix flake check` at eval) ---
  #
  # fuzzel is Linux-only: off Linux its package defaults to null,
  # which the slot's own assertion refuses loudly instead of
  # installing nothing silently. Empty off Linux (the Linux check
  # above is where the slot is pinned).
  _darwinLaunchPins = lib.optionals (!isLinux) [
    # Home-manager: null, and the slot's assertion refusing loudly
    # (the idle policy's five plus the daemon's one plus the
    # launcher's one plus the clipboard slot's three plus the capture
    # slot's four plus the audio slot's two plus the night light's
    # one plus the theme's seven plus the agent's one plus the keyring's
    # two plus the apps slots' six (the terminal's one, each picker's two, the automounter's one):
    # the profile is on in this evaluation, so its slot is open).
    (
      assert hmLaunch.config.programs.scoot.desktop.launcher.package == null;
      true
    )
    (
      assert builtins.length (failing hmLaunch.config) == 33;
      true
    )
    (
      assert lib.any (m: lib.hasInfix "launcher.package is null" m) (failing hmLaunch.config);
      true
    )
    # NixOS: the same null (no launcher installed)...
    (
      assert osLaunch.config.programs.scoot.desktop.launcher.package == null;
      true
    )
    # ...refused loudly there too.
    (
      assert builtins.length (failing osLaunch.config) == 27;
      true
    )
  ];

  # --- capture slot (fail `nix flake check` at eval) ---
  #
  # Linux only: the actions name absolute store paths here (the bare
  # fallbacks are pinned in `_darwinCapturePins`). The profile turns
  # the slot on; the portal backends, PipeWire and the tools arrive
  # with it.
  _capturePins = lib.optionals isLinux [
    # Home-manager: the whole slot on (the tools beside the
    # profile's own, the per-desktop chooser file xdpw reads first)...
    (
      assert allAssertionsHold hmCapture.config;
      true
    )
    (
      assert hmCapture.config.programs.scoot.desktop.capture.enable;
      true
    )
    (
      assert hmCapture.config.programs.scoot.desktop.capture.chooser == "fuzzel";
      true
    )
    (
      assert hmCapture.config.programs.scoot.desktop.capture.maxFps == 30;
      true
    )
    (
      assert hmCapture.config.programs.scoot.desktop.capture.outputName == null;
      true
    )
    (
      assert hmCapture.config.programs.scoot.desktop.theme.targets.capture.enable;
      true
    )
    # ...running stock nixpkgs tools (the same derivations both sides
    # install, so a divergent package fails here)...
    (
      assert hmCapture.config.programs.scoot.desktop.capture.grimPackage.drvPath == pkgs.grim.drvPath;
      true
    )
    (
      assert hmCapture.config.programs.scoot.desktop.capture.slurpPackage.drvPath == pkgs.slurp.drvPath;
      true
    )
    (
      assert
        hmCapture.config.programs.scoot.desktop.capture.menuPackage.drvPath == fakeLaunchScoot.drvPath;
      true
    )
    (
      assert
        hmCapture.config.programs.scoot.desktop.capture.menuPackage.drvPath
        == hmCapture.config.programs.scoot.desktop.clipboard.menuPackage.drvPath;
      true
    )
    (
      assert
        hmCapture.config.programs.scoot.desktop.capture.wlClipboardPackage.drvPath
        == pkgs.wl-clipboard.drvPath;
      true
    )
    # ...installed beside the profile's own, and the chooser file
    # written...
    (
      assert lib.any (p: (p.pname or "") == "grim") hmCapture.config.home.packages;
      true
    )
    (
      assert lib.any (p: (p.pname or "") == "slurp") hmCapture.config.home.packages;
      true
    )
    (
      assert hmCapture.config.xdg.configFile ? "xdg-desktop-portal-wlr/scoot";
      true
    )
    # ...the slot off: no tools of its own (grim, slurp), no chooser
    # file, and no capture binds (fuzzel and wl-clipboard stay: the
    # launcher and clipboard slots are still on)...
    (
      assert allAssertionsHold hmCaptureOff.config;
      true
    )
    (
      assert !(hmCaptureOff.config.xdg.configFile ? "xdg-desktop-portal-wlr/scoot");
      true
    )
    (
      assert !(lib.any (p: (p.pname or "") == "grim") hmCaptureOff.config.home.packages);
      true
    )
    (
      assert !(lib.any (p: (p.pname or "") == "slurp") hmCaptureOff.config.home.packages);
      true
    )
    (
      assert !(hmCaptureOff.config.programs.scoot.settings.binds ? "print");
      true
    )
    (
      assert !(hmCaptureOff.config.programs.scoot.settings.binds ? "shift+print");
      true
    )
    (
      assert !(hmCaptureOff.config.programs.scoot.settings.binds ? "ctrl+print");
      true
    )
    # ...standalone (no profile): the tools and the file, unthemed...
    (
      assert allAssertionsHold hmCaptureStandalone.config;
      true
    )
    (
      assert hmCaptureStandalone.config.xdg.configFile ? "xdg-desktop-portal-wlr/scoot";
      true
    )
    # ...the other choosers selected...
    (
      assert hmCaptureSlurp.config.programs.scoot.desktop.capture.chooser == "slurp";
      true
    )
    (
      assert allAssertionsHold hmCaptureSlurp.config;
      true
    )
    (
      assert hmCaptureNoneNamed.config.programs.scoot.desktop.capture.outputName == "DP-1";
      true
    )
    (
      assert allAssertionsHold hmCaptureNoneNamed.config;
      true
    )
    (
      assert allAssertionsHold hmCaptureNoneAny.config;
      true
    )
    (
      assert allAssertionsHold hmCaptureTargetOff.config;
      true
    )
    # ...and the refusals naming each tool (a null beside `enable`)...
    (
      assert builtins.length (failing hmCaptureNoGrim.config) == 1;
      true
    )
    (
      assert lib.any (m: lib.hasInfix "capture.grimPackage is null" m) (failing hmCaptureNoGrim.config);
      true
    )
    (
      assert builtins.length (failing hmCaptureNoSlurp.config) == 1;
      true
    )
    (
      assert lib.any (m: lib.hasInfix "capture.slurpPackage is null" m) (failing hmCaptureNoSlurp.config);
      true
    )
    (
      assert builtins.length (failing hmCaptureNoMenu.config) == 1;
      true
    )
    (
      assert lib.any (m: lib.hasInfix "capture.menuPackage is null" m) (failing hmCaptureNoMenu.config);
      true
    )
    (
      assert builtins.length (failing hmCaptureNoCopy.config) == 1;
      true
    )
    (
      assert lib.any (m: lib.hasInfix "capture.wlClipboardPackage is null" m) (
        failing hmCaptureNoCopy.config
      );
      true
    )
    # ...a too-old grim (1.4.0 speaks only the wlr screencopy protocol
    # scoot omits on purpose)...
    (
      assert builtins.length (failing hmCaptureOldGrim.config) == 1;
      true
    )
    (
      assert lib.any (m: lib.hasInfix "too old" m) (failing hmCaptureOldGrim.config);
      true
    )
    # ...a negative frame cap, and an empty fixed output...
    (
      assert builtins.length (failing hmCaptureNegFps.config) == 1;
      true
    )
    (
      assert builtins.length (failing hmCaptureEmptyOutput.config) == 1;
      true
    )
    # ...and an unknown chooser, which is an option type error (the
    # `enum`'s own message names the valid values), caught here by
    # `tryEval`.
    (
      assert !hmCaptureChooserBogus.success;
      true
    )
    # NixOS: the profile turns the slot on (the portal service with
    # both backends, the `scoot` backend selection, PipeWire, the
    # tools on PATH, the fallback chooser config)...
    (
      assert allAssertionsHold osCapture.config;
      true
    )
    (
      assert osCapture.config.programs.scoot.desktop.capture.enable;
      true
    )
    (
      assert osCapture.config.xdg.portal.enable;
      true
    )
    (
      assert
        drvs osCapture.config.xdg.portal.extraPortals == drvs [
          pkgs.xdg-desktop-portal-wlr
          pkgs.xdg-desktop-portal-gtk
        ];
      true
    )
    (
      assert
        osCapture.config.xdg.portal.config.scoot == {
          default = [ "gtk" ];
          "org.freedesktop.impl.portal.Screenshot" = [ "wlr" ];
          "org.freedesktop.impl.portal.ScreenCast" = [ "wlr" ];
        };
      true
    )
    (
      assert osCapture.config.services.pipewire.enable;
      true
    )
    (
      assert lib.any (
        p: (p.pname or "") == "xdg-desktop-portal-wlr"
      ) osCapture.config.environment.systemPackages;
      true
    )
    (
      assert lib.any (
        p: (p.pname or "") == "xdg-desktop-portal-gtk"
      ) osCapture.config.environment.systemPackages;
      true
    )
    (
      assert lib.any (p: (p.pname or "") == "grim") osCapture.config.environment.systemPackages;
      true
    )
    (
      assert lib.any (p: (p.pname or "") == "slurp") osCapture.config.environment.systemPackages;
      true
    )
    (
      assert osCapture.config.environment.etc ? "xdg/xdg-desktop-portal-wlr/config";
      true
    )
    # ...the system fallback chooser behind it (unthemed: the look is
    # per-user, so the themed flags live only in the per-desktop
    # file above -- and a bare store path, for the same inih line
    # limit)...
    (
      assert lib.hasInfix "chooser_cmd="
        osCapture.config.environment.etc."xdg/xdg-desktop-portal-wlr/config".text;
      true
    )
    (
      assert lib.hasInfix "scoot-screencast-chooser"
        osCapture.config.environment.etc."xdg/xdg-desktop-portal-wlr/config".text;
      true
    )
    (
      assert lib.hasInfix "chooser_type=dmenu"
        osCapture.config.environment.etc."xdg/xdg-desktop-portal-wlr/config".text;
      true
    )
    (
      assert lib.hasInfix "max_fps=30"
        osCapture.config.environment.etc."xdg/xdg-desktop-portal-wlr/config".text;
      true
    )
    # ...the slot off: no portal service and no backends on PATH --
    # but PipeWire stays: the audio slot (on with the profile too)
    # defaults the same switch, which merges rather than conflicts...
    (
      assert allAssertionsHold osCaptureOff.config;
      true
    )
    (
      assert !osCaptureOff.config.xdg.portal.enable;
      true
    )
    (
      assert osCaptureOff.config.services.pipewire.enable;
      true
    )
    # ...and with the audio slot off too, PipeWire stops (the switch
    # follows its last user)...
    (
      assert allAssertionsHold osCaptureAudioOff.config;
      true
    )
    (
      assert !osCaptureAudioOff.config.services.pipewire.enable;
      true
    )
    (
      assert
        !(lib.any (
          p: (p.pname or "") == "xdg-desktop-portal-wlr"
        ) osCaptureOff.config.environment.systemPackages);
      true
    )
    # ...standalone (no profile): the portal service without the
    # session entry...
    (
      assert allAssertionsHold osCaptureStandalone.config;
      true
    )
    (
      assert osCaptureStandalone.config.xdg.portal.enable;
      true
    )
    # ...and each refusal naming its tool on this side as well...
    (
      assert builtins.length (failing osCaptureNoWlr.config) == 1;
      true
    )
    (
      assert lib.any (m: lib.hasInfix "capture.portalWlrPackage is null" m) (
        failing osCaptureNoWlr.config
      );
      true
    )
    (
      assert builtins.length (failing osCaptureNoGtk.config) == 1;
      true
    )
    (
      assert lib.any (m: lib.hasInfix "capture.portalGtkPackage is null" m) (
        failing osCaptureNoGtk.config
      );
      true
    )
    (
      assert builtins.length (failing osCaptureNoGrim.config) == 1;
      true
    )
    (
      assert lib.any (m: lib.hasInfix "capture.grimPackage is null" m) (failing osCaptureNoGrim.config);
      true
    )
    (
      assert builtins.length (failing osCaptureNoSlurp.config) == 1;
      true
    )
    (
      assert lib.any (m: lib.hasInfix "capture.slurpPackage is null" m) (failing osCaptureNoSlurp.config);
      true
    )
    (
      assert builtins.length (failing osCaptureNoMenu.config) == 1;
      true
    )
    (
      assert lib.any (m: lib.hasInfix "capture.menuPackage is null" m) (failing osCaptureNoMenu.config);
      true
    )
    # ...a 0.8.3 backend (stalls recordings) and a too-old grim...
    (
      assert builtins.length (failing osCaptureOldWlr.config) == 1;
      true
    )
    (
      assert lib.any (m: lib.hasInfix "too old" m) (failing osCaptureOldWlr.config);
      true
    )
    (
      assert builtins.length (failing osCaptureOldGrim.config) == 1;
      true
    )
    (
      assert lib.any (m: lib.hasInfix "too old" m) (failing osCaptureOldGrim.config);
      true
    )
  ];

  # --- audio slot (fail `nix flake check` at eval) ---
  #
  # Linux only: the actions name absolute store paths here (the bare
  # fallbacks are pinned in `_darwinAudioPins`). The profile turns the
  # slot on; PipeWire and the OSD arrive with it.
  _audioPins = lib.optionals isLinux [
    # Home-manager: the whole slot on (the OSD and its unit, the
    # control scripts, the sink helper), the OSD themed by the look.
    (
      assert allAssertionsHold hmAudio.config;
      true
    )
    (
      assert hmAudio.config.programs.scoot.desktop.audio.enable;
      true
    )
    (
      assert hmAudio.config.programs.scoot.desktop.audio.daemon == "wob";
      true
    )
    (
      assert hmAudio.config.programs.scoot.desktop.audio.osd.timeoutMs == 1500;
      true
    )
    (
      assert hmAudio.config.programs.scoot.desktop.theme.targets.osd.enable;
      true
    )
    (
      assert hmAudio.config.programs.scoot.desktop.theme.enable;
      true
    )
    (
      assert hmAudio.config.xdg.configFile ? "wob/wob.ini";
      true
    )
    # ...the OSD unit in the session scope (never the shared target),
    # running the OSD script's daemon...
    (
      assert hmAudio.config.systemd.user.services.scoot-osd.Unit.PartOf == [ "scoot-session.target" ];
      true
    )
    (
      assert hmAudio.config.systemd.user.services.scoot-osd.Unit.After == [ "scoot-session.target" ];
      true
    )
    (
      assert
        hmAudio.config.systemd.user.services.scoot-osd.Install.WantedBy == [ "scoot-session.target" ];
      true
    )
    (
      assert lib.hasSuffix "/bin/scoot-osd daemon"
        hmAudio.config.systemd.user.services.scoot-osd.Service.ExecStart;
      true
    )
    # ...the volume, brightness and mic-mute binds through the scripts
    # (control plus OSD -- the keymap's own exact match in `_keysPins`
    # pins every routed action; here the off shape)...
    (
      assert allAssertionsHold hmAudioOff.config;
      true
    )
    (
      assert
        hmAudioOff.config.programs.scoot.settings.binds."XF86AudioRaiseVolume" == {
          action = "spawn ${lib.getExe' pkgs.wireplumber "wpctl"} set-volume @DEFAULT_AUDIO_SINK@ 5%+";
          repeat = true;
          allow_when_locked = true;
        };
      true
    )
    (
      assert
        hmAudioOff.config.programs.scoot.settings.binds."XF86MonBrightnessUp" == {
          action = "spawn ${lib.getExe pkgs.brightnessctl} -e set +5%";
          repeat = true;
          allow_when_locked = true;
        };
      true
    )
    # ...with the slot off: no unit, no config, no scripts...
    (
      assert !(hmAudioOff.config.systemd.user.services ? scoot-osd);
      true
    )
    (
      assert !(hmAudioOff.config.xdg.configFile ? "wob/wob.ini");
      true
    )
    # ...without a look: the slot runs unthemed (wob's own colors,
    # the muted style still defined -- pinned by content below)...
    (
      assert allAssertionsHold hmAudioNoLook.config;
      true
    )
    # ...standalone (no profile): the slot runs, the unit scoped...
    (
      assert allAssertionsHold hmAudioStandalone.config;
      true
    )
    (
      assert
        hmAudioStandalone.config.systemd.user.services.scoot-osd.Unit.PartOf == [ "scoot-session.target" ];
      true
    )
    # ...retimed and opted out...
    (
      assert hmAudioTimeout.config.programs.scoot.desktop.audio.osd.timeoutMs == 2500;
      true
    )
    (
      assert !hmAudioTargetOff.config.programs.scoot.desktop.theme.targets.osd.enable;
      true
    )
    # Refusals: the slot with no OSD to run it...
    (
      assert builtins.length (failing hmAudioNoPkg.config) == 1;
      true
    )
    (
      assert lib.hasInfix "audio.osd.package is null" (builtins.head (failing hmAudioNoPkg.config));
      true
    )
    # ...with no dump tool for the sink helper...
    (
      assert builtins.length (failing hmAudioNoDump.config) == 1;
      true
    )
    (
      assert lib.hasInfix "audio.dumpPackage is null" (builtins.head (failing hmAudioNoDump.config));
      true
    )
    # ...with a negative hide timeout...
    (
      assert builtins.length (failing hmAudioNegTimeout.config) == 1;
      true
    )
    (
      assert lib.hasInfix "audio.osd.timeoutMs" (builtins.head (failing hmAudioNegTimeout.config));
      true
    )
    # ...and an unknown daemon, which is an option type error (the
    # `enum`'s own message names the valid value).
    (
      assert !hmAudioDaemonBogus.success;
      true
    )
    # NixOS: the profile turns the slot on (PipeWire running, the OSD
    # installed)...
    (
      assert allAssertionsHold osAudio.config;
      true
    )
    (
      assert osAudio.config.programs.scoot.desktop.audio.enable;
      true
    )
    (
      assert osAudio.config.services.pipewire.enable;
      true
    )
    (
      assert lib.any (p: (p.pname or "") == "wob") osAudio.config.environment.systemPackages;
      true
    )
    (
      assert lib.any (p: (p.pname or "") == "pipewire") osAudio.config.environment.systemPackages;
      true
    )
    # ...the slot off: neither installed...
    (
      assert allAssertionsHold osAudioOff.config;
      true
    )
    (
      assert !(lib.any (p: (p.pname or "") == "wob") osAudioOff.config.environment.systemPackages);
      true
    )
    # ...standalone (no profile): the slot runs...
    (
      assert allAssertionsHold osAudioStandalone.config;
      true
    )
    # ...and the shared `osd.timeoutMs` exists on the NixOS side too (the
    # nested `osd` is merged, not replaced by the package option)...
    (
      assert allAssertionsHold osAudioTimeout.config;
      assert osAudioTimeout.config.programs.scoot.desktop.audio.osd.timeoutMs == 3000;
      true
    )
    # Refusals: the slot with no OSD or dump tool to install (each
    # pinned by message)...
    (
      assert builtins.length (failing osAudioNoPkg.config) == 1;
      true
    )
    (
      assert lib.hasInfix "audio.osd.package is null" (builtins.head (failing osAudioNoPkg.config));
      true
    )
    (
      assert builtins.length (failing osAudioNoDump.config) == 1;
      true
    )
    (
      assert lib.hasInfix "audio.dumpPackage is null" (builtins.head (failing osAudioNoDump.config));
      true
    )
  ];

  # --- privilege prompt + keyring (`desktop-auth-secrets` child) ---
  _authPins = lib.optionals isLinux [
    # Home-manager: both slots on with the profile (the default agent
    # beside the profile's own, its unit; the secrets client on PATH
    # while the daemon stays a D-Bus activation)...
    (
      assert allAssertionsHold hmAuth.config;
      true
    )
    (
      assert hmAuth.config.programs.scoot.desktop.auth.enable;
      true
    )
    (
      assert hmAuth.config.programs.scoot.desktop.auth.daemon == "gnome";
      true
    )
    # ...running stock nixpkgs polkit-gnome (the same derivation both
    # sides install, so a divergent package fails here)...
    (
      assert hmAuth.config.programs.scoot.desktop.auth.package.drvPath == pkgs.polkit_gnome.drvPath;
      true
    )
    (
      assert osAuth.config.programs.scoot.desktop.auth.package.drvPath == pkgs.polkit_gnome.drvPath;
      true
    )
    # ...installed beside the profile's own -- and deliberately NOT
    # as a user unit: a polkit agent registers against its own logind
    # session, and a user unit never joins one (proven live: the
    # unit's agent stays connected but unregistered). The agent runs
    # as a child of the session leader instead, named through the
    # session entry's `SCOOT_POLKIT_AGENT` (pinned by content below) --
    # so no unit here, on any side...
    (
      assert lib.any (p: (p.pname or "") == "polkit-gnome") hmAuth.config.home.packages;
      true
    )
    (
      assert !(hmAuth.config.systemd.user.services ? scoot-polkit-agent);
      true
    )
    # ...while the launcher carries the spawn contract (env-gated, so
    # bare sessions behave exactly as before; supervised, so a dead
    # agent restarts; scrubbed, so it can only register against its
    # own scope -- the harness `scripts/scoot-session-test.sh`
    # T16-T18 drives the behavior, these pin the identifiers it
    # depends on)...
    (
      assert lib.hasInfix "SCOOT_POLKIT_AGENT" launcherScript;
      true
    )
    (
      assert lib.hasInfix "env -u XDG_SESSION_ID" launcherScript;
      true
    )
    (
      assert lib.hasInfix "agent_watch" launcherScript;
      true
    )
    # ...the keyring behind its only daemon (its package beside the
    # profile's own, its client on PATH, no unit: D-Bus activated)...
    (
      assert hmAuth.config.programs.scoot.desktop.secrets.enable;
      true
    )
    (
      assert hmAuth.config.programs.scoot.desktop.secrets.daemon == "gnome-keyring";
      true
    )
    (
      assert hmAuth.config.programs.scoot.desktop.secrets.package.drvPath == pkgs.gnome-keyring.drvPath;
      true
    )
    (
      assert hmAuth.config.programs.scoot.desktop.secrets.clientPackage.drvPath == pkgs.libsecret.drvPath;
      true
    )
    (
      assert lib.any (p: (p.pname or "") == "libsecret") hmAuth.config.home.packages;
      true
    )
    (
      assert !(lib.any (p: (p.pname or "") == "gnome-keyring") hmAuth.config.home.packages);
      true
    )
    (
      assert !(hmAuth.config.systemd.user.services ? scoot-keyring);
      true
    )
    # ...one per remaining agent (its derivation, its command)...
    (
      assert allAssertionsHold hmAuthLxqt.config;
      true
    )
    (
      assert
        hmAuthLxqt.config.programs.scoot.desktop.auth.package.drvPath == pkgs.lxqt.lxqt-policykit.drvPath;
      true
    )
    # ...each remaining agent's command rendering into the entry
    # (pinned by content below: the home-manager side carries no
    # command, only the package)...
    (
      assert !(hmAuthLxqt.config.systemd.user.services ? scoot-polkit-agent);
      true
    )
    (
      assert allAssertionsHold hmAuthHypr.config;
      true
    )
    (
      assert
        hmAuthHypr.config.programs.scoot.desktop.auth.package.drvPath == pkgs.hyprpolkitagent.drvPath;
      true
    )
    (
      assert !(hmAuthHypr.config.systemd.user.services ? scoot-polkit-agent);
      true
    )
    # The slots off: no agent, no unit, no client beyond the
    # profile's own...
    (
      assert allAssertionsHold hmAuthOff.config;
      true
    )
    (
      assert !(hmAuthOff.config.systemd.user.services ? scoot-polkit-agent);
      true
    )
    (
      assert !(lib.any (p: (p.pname or "") == "polkit-gnome") hmAuthOff.config.home.packages);
      true
    )
    (
      assert !(lib.any (p: (p.pname or "") == "libsecret") hmAuthOff.config.home.packages);
      true
    )
    # ...standalone (no profile): the agent and its unit run, the
    # client installs, and the session scope is installed for them...
    (
      assert allAssertionsHold hmAuthStandalone.config;
      true
    )
    (
      assert !(hmAuthStandalone.config.systemd.user.services ? scoot-polkit-agent);
      true
    )
    (
      assert !(hmAuthStandalone.config.xdg.configFile ? "systemd/user/scoot-session.target");
      true
    )
    (
      assert lib.any (p: (p.pname or "") == "libsecret") hmAuthStandalone.config.home.packages;
      true
    )
    # ...and each refusal naming its package on this side as well...
    (
      assert builtins.length (failing hmAuthNoPkg.config) == 1;
      true
    )
    (
      assert lib.any (m: lib.hasInfix "auth.package is null" m) (failing hmAuthNoPkg.config);
      true
    )
    (
      assert builtins.length (failing hmSecretsNoPkg.config) == 1;
      true
    )
    (
      assert lib.any (m: lib.hasInfix "secrets.package is null" m) (failing hmSecretsNoPkg.config);
      true
    )
    (
      assert builtins.length (failing hmSecretsNoClient.config) == 1;
      true
    )
    (
      assert lib.any (m: lib.hasInfix "secrets.clientPackage is null" m) (
        failing hmSecretsNoClient.config
      );
      true
    )
    # ...and an unknown daemon, which is an option type error (the
    # `enum`'s own message names the valid values).
    (
      assert !hmAuthDaemonBogus.success;
      true
    )
    # NixOS: both slots on with the profile (the authority running,
    # the agent on PATH; the daemon and its client on PATH, its
    # D-Bus files published, its wrapper beside them)...
    (
      assert allAssertionsHold osAuth.config;
      true
    )
    (
      assert osAuth.config.security.polkit.enable;
      true
    )
    (
      assert lib.any (p: (p.pname or "") == "polkit-gnome") osAuth.config.environment.systemPackages;
      true
    )
    (
      assert lib.any (p: (p.pname or "") == "gnome-keyring") osAuth.config.environment.systemPackages;
      true
    )
    (
      assert lib.any (p: (p.pname or "") == "libsecret") osAuth.config.environment.systemPackages;
      true
    )
    (
      assert lib.any (
        p: p == osAuth.config.programs.scoot.desktop.secrets.package
      ) osAuth.config.services.dbus.packages;
      true
    )
    (
      assert osAuth.config.security.wrappers.gnome-keyring-daemon.capabilities == "cap_ipc_lock=ep";
      true
    )
    # ...the slots off: no authority default, no files, no wrapper...
    (
      assert allAssertionsHold osAuthOff.config;
      true
    )
    (
      assert !osAuthOff.config.security.polkit.enable;
      true
    )
    (
      # Notifications stay on with the profile (its own switch), so its
      # activation file remains while auth/secrets go quiet.
      assert builtins.length osAuthOff.config.services.dbus.packages == 1;
      true
    )
    (
      assert osAuthOff.config.security.wrappers == { };
      true
    )
    (
      assert
        !(lib.any (p: (p.pname or "") == "polkit-gnome") osAuthOff.config.environment.systemPackages);
      true
    )
    # ...standalone (no profile): the authority and the tools without
    # the session entry...
    (
      assert allAssertionsHold osAuthStandalone.config;
      true
    )
    (
      assert osAuthStandalone.config.security.polkit.enable;
      true
    )
    (
      assert osAuthStandalone.config.services.dbus.packages != [ ];
      true
    )
    # ...and each refusal naming its package on this side as well...
    (
      assert builtins.length (failing osAuthNoPkg.config) == 1;
      true
    )
    (
      assert lib.any (m: lib.hasInfix "auth.package is null" m) (failing osAuthNoPkg.config);
      true
    )
    (
      assert builtins.length (failing osSecretsNoPkg.config) == 1;
      true
    )
    (
      assert lib.any (m: lib.hasInfix "secrets.package is null" m) (failing osSecretsNoPkg.config);
      true
    )
    (
      assert builtins.length (failing osSecretsNoClient.config) == 1;
      true
    )
    (
      assert lib.any (m: lib.hasInfix "secrets.clientPackage is null" m) (
        failing osSecretsNoClient.config
      );
      true
    )
  ];
  _themePins = lib.optionals isLinux [
    # Home-manager: the whole theme on (files, packages, session
    # variables, cursor in the compositor config).
    (
      assert allAssertionsHold hmTheme.config;
      true
    )
    (
      assert hmTheme.config.programs.scoot.desktop.theme.enable;
      true
    )
    (
      assert hmTheme.config.xdg.configFile ? "gtk-3.0/settings.ini";
      true
    )
    (
      assert hmTheme.config.xdg.configFile ? "gtk-4.0/settings.ini";
      true
    )
    (
      assert hmTheme.config.xdg.configFile ? "qt6ct/qt6ct.conf";
      true
    )
    # ...the look's named colors beside the settings (both GTK
    # versions) and its Qt color scheme beside the qt6ct config...
    (
      assert hmTheme.config.xdg.configFile ? "gtk-3.0/gtk.css";
      true
    )
    (
      assert hmTheme.config.xdg.configFile ? "gtk-4.0/gtk.css";
      true
    )
    (
      assert hmTheme.config.xdg.configFile ? "qt6ct/colors/scoot-look.conf";
      true
    )
    # ...the dark and burst looks render their own files too...
    (
      assert hmThemeDark.config.xdg.configFile ? "gtk-4.0/gtk.css";
      true
    )
    (
      assert hmThemeDark.config.xdg.configFile ? "qt6ct/colors/scoot-look.conf";
      true
    )
    (
      assert hmThemeBurst.config.xdg.configFile ? "gtk-4.0/gtk.css";
      true
    )
    (
      assert hmThemeBurst.config.xdg.configFile ? "qt6ct/colors/scoot-look.conf";
      true
    )
    (
      assert allAssertionsHold hmThemeBurst.config;
      true
    )
    # ...the dark-mode signal libadwaita follows is no longer written
    # here at all: `scoot look sync` writes it from the active look's
    # polarity after `dconfSettings`, so no `color-scheme` of ours
    # reaches the merged set — and the claims file beside the declared
    # default is empty where nothing else claims an interface key...
    (
      assert
        ((hmTheme.config.dconf.settings."org/gnome/desktop/interface" or { }).color-scheme or null) == null;
      true
    )
    (
      assert
        ((hmThemeDark.config.dconf.settings."org/gnome/desktop/interface" or { }).color-scheme or null)
        == null;
      true
    )
    (
      assert hmTheme.config.xdg.configFile."scoot/look-nix-claims".text == "";
      true
    )
    # ...opted out of GTK, and without a look, no signal is written...
    (
      assert
        ((hmThemeGtkOff.config.dconf.settings."org/gnome/desktop/interface" or { }).color-scheme or null)
        == null;
      true
    )
    (
      assert
        ((hmThemeNoLook.config.dconf.settings."org/gnome/desktop/interface" or { }).color-scheme or null)
        == null;
      true
    )
    (
      assert hmTheme.config.xdg.configFile ? "fontconfig/conf.d/10-scoot-look.conf";
      true
    )
    # ...and fontconfig sees the installed faces (the profile turns
    # home-manager's own fontconfig module on with the fonts target, so
    # `fc-match` resolves the look's families instead of refusing)...
    (
      assert hmTheme.config.fonts.fontconfig.enable;
      true
    )
    # ...and the home half installs the metric-compatible families too.
    (
      assert lib.all (
        p: builtins.elem p hmTheme.config.home.packages
      ) hmTheme.config.programs.scoot.desktop.theme.fonts.compatPackages;
      assert builtins.length hmTheme.config.programs.scoot.desktop.theme.fonts.compatPackages == 2;
      true
    )
    (
      assert hmTheme.config.xdg.configFile ? "foot/foot.ini";
      true
    )
    (
      assert hmTheme.config.xdg.configFile ? "starship.toml";
      true
    )
    (
      assert hmTheme.config.xdg.configFile ? "helix/config.toml";
      true
    )
    (
      assert hmTheme.config.xdg.configFile ? "helix/themes/scoot-linen.toml";
      true
    )
    (
      assert hmTheme.config.xdg.configFile ? "btop/btop.conf";
      true
    )
    # ...and linen's btop theme beside it, under the name the config's
    # `color_theme` names...
    (
      assert
        builtins.filter (n: lib.hasPrefix "btop/themes/" n) (
          builtins.attrNames hmTheme.config.xdg.configFile
        ) == [ "btop/themes/linen.theme" ];
      true
    )
    # ...the look's Neovim colorscheme linked under its fixed name
    # (loaded on demand, selected by nothing by default)...
    (
      assert hmTheme.config.xdg.configFile ? "nvim/colors/scoot-look.lua";
      true
    )
    (
      assert !(hmTheme.config.xdg.configFile ? "nvim/plugin/scoot-look.lua");
      true
    )
    # ...selecting it (off by default): the plugin file running
    # `colorscheme scoot-look` at startup...
    (
      assert allAssertionsHold hmThemeNvimSelect.config;
      true
    )
    (
      assert hmThemeNvimSelect.config.xdg.configFile ? "nvim/colors/scoot-look.lua";
      true
    )
    (
      assert hmThemeNvimSelect.config.xdg.configFile ? "nvim/plugin/scoot-look.lua";
      true
    )
    (
      assert lib.hasInfix "colorscheme scoot-look"
        hmThemeNvimSelect.config.xdg.configFile."nvim/plugin/scoot-look.lua".text;
      true
    )
    # ...home-manager's own `programs.neovim` owning the config: the
    # colorscheme still links (your init is never touched), but the
    # selection stays out (select the scheme in your own init)...
    (
      assert allAssertionsHold hmThemeNvimUpstream.config;
      true
    )
    (
      assert hmThemeNvimUpstream.config.xdg.configFile ? "nvim/colors/scoot-look.lua";
      true
    )
    (
      assert !(hmThemeNvimUpstream.config.xdg.configFile ? "nvim/plugin/scoot-look.lua");
      true
    )
    # ...no `GTK_THEME` force anywhere (it would make libadwaita
    # skip its own providers, leaving rendering the `gtk.css` cannot
    # reach -- `settings.ini` names the theme instead)...
    (
      assert !(hmTheme.config.systemd.user.sessionVariables ? GTK_THEME);
      true
    )
    (
      assert !(hmThemeDark.config.systemd.user.sessionVariables ? GTK_THEME);
      true
    )
    (
      assert hmTheme.config.systemd.user.sessionVariables.QT_QPA_PLATFORMTHEME == "qt6ct";
      true
    )
    (
      assert lib.hasInfix "qt-6/plugins" hmTheme.config.systemd.user.sessionVariables.QT_PLUGIN_PATH;
      true
    )
    (
      assert hmTheme.config.systemd.user.sessionVariables.XCURSOR_THEME == "Mocu";
      true
    )
    (
      assert hmTheme.config.systemd.user.sessionVariables.XCURSOR_SIZE == "24";
      true
    )
    # ...while the compositor config carries no cursor keys either: the
    # look's cursor arrives as a runtime layer (the theme target still
    # installs the package and names it for GTK/X11 beside this)...
    (
      assert !((hmTheme.config.programs.scoot.settings.appearance or { }) ? cursor_theme);
      true
    )
    (
      assert !((hmTheme.config.programs.scoot.settings.appearance or { }) ? cursor_size);
      true
    )
    # ...a dark look sets the dark Qt style (the GTK side needs no
    # theme force: `settings.ini` names it)...
    (
      assert allAssertionsHold hmThemeDark.config;
      true
    )
    # ...afterglow carries every app file (shell, editor, monitor),
    # like each shipped look...
    (
      assert allAssertionsHold hmThemeBurst.config;
      true
    )
    (
      assert hmThemeBurst.config.xdg.configFile ? "foot/foot.ini";
      true
    )
    (
      assert hmThemeBurst.config.xdg.configFile ? "starship.toml";
      true
    )
    (
      assert hmThemeBurst.config.xdg.configFile ? "helix/config.toml";
      true
    )
    (
      assert hmThemeBurst.config.xdg.configFile ? "nvim/colors/scoot-look.lua";
      true
    )
    (
      assert hmThemeBurst.config.xdg.configFile ? "btop/btop.conf";
      true
    )
    # ...without a look, and with the slot off, the theme is inert
    # (no files, no cursor keys -- the session variables left are the
    # apps slot's `TERMINAL`/`BROWSER`, not the theme's)...
    (
      assert allAssertionsHold hmThemeNoLook.config;
      true
    )
    (
      assert !(hmThemeNoLook.config.xdg.configFile ? "gtk-3.0/settings.ini");
      true
    )
    (
      assert !(hmThemeNoLook.config.xdg.configFile ? "qt6ct/qt6ct.conf");
      true
    )
    (
      assert !(hmThemeNoLook.config.xdg.configFile ? "gtk-4.0/gtk.css");
      true
    )
    (
      assert !(hmThemeNoLook.config.xdg.configFile ? "qt6ct/colors/scoot-look.conf");
      true
    )
    (
      assert !(hmThemeNoLook.config.xdg.configFile ? "fontconfig/conf.d/10-scoot-look.conf");
      true
    )
    (
      assert !(hmThemeNoLook.config.xdg.configFile ? "foot/foot.ini");
      true
    )
    (
      assert
        hmThemeNoLook.config.systemd.user.sessionVariables == {
          TERMINAL = "foot";
          BROWSER = "xdg-open";
        };
      true
    )
    (
      assert !((hmThemeNoLook.config.programs.scoot.settings.appearance or { }) ? cursor_theme);
      true
    )
    (
      assert allAssertionsHold hmThemeOff.config;
      true
    )
    (
      assert !(hmThemeOff.config.xdg.configFile ? "gtk-3.0/settings.ini");
      true
    )
    (
      assert
        hmThemeOff.config.systemd.user.sessionVariables == {
          TERMINAL = "foot";
          BROWSER = "xdg-open";
        };
      true
    )
    # ...Stylix with an explicit look: the look carries everything
    # (the theme reads the shipped look, never Stylix slots), the
    # compositor settings stay the user's alone...
    (
      assert allAssertionsHold hmThemeStylix.config;
      true
    )
    (
      assert builtins.removeAttrs hmThemeStylix.config.programs.scoot.settings [ "binds" ] == { };
      true
    )
    (
      assert hmThemeStylix.config.programs.scoot.look == "linen";
      true
    )
    (
      assert hmThemeStylix.config.xdg.configFile ? "gtk-3.0/settings.ini";
      true
    )
    # ...while with no explicit look the theme reads the synthesized
    # `stylix` look: dark, over the afterglow base's static leaves.
    (
      assert allAssertionsHold hmThemeStylixLook.config;
      true
    )
    (
      assert hmThemeStylixLook.config.programs.scoot.look == "stylix";
      true
    )
    (
      assert
        (import ./lib/look-shipped.nix { inherit lib; }).lookFor hmThemeStylixLook.config.programs.scoot
        == hmThemeStylixLook.config.programs.scoot.stylix.theme;
      true
    )
    (
      assert hmThemeStylixLook.config.programs.scoot.stylix.theme.isDark;
      true
    )
    # ...a user value wins per key over the look (compositor cursor,
    # one GTK key over the generated theme name -- pinned by content
    # below)...
    (
      assert hmThemeStylixUser.config.programs.scoot.settings.appearance.cursor_theme == "Adwaita";
      true
    )
    # ...each target off drops just its piece...
    (
      assert !(hmThemeGtkOff.config.xdg.configFile ? "gtk-3.0/settings.ini");
      true
    )
    (
      assert !(hmThemeGtkOff.config.xdg.configFile ? "gtk-4.0/settings.ini");
      true
    )
    (
      assert !(hmThemeGtkOff.config.xdg.configFile ? "gtk-3.0/gtk.css");
      true
    )
    (
      assert !(hmThemeGtkOff.config.xdg.configFile ? "gtk-4.0/gtk.css");
      true
    )
    (
      assert hmThemeGtkOff.config.xdg.configFile ? "qt6ct/qt6ct.conf";
      true
    )
    (
      assert !(hmThemeQtOff.config.xdg.configFile ? "qt6ct/qt6ct.conf");
      true
    )
    (
      assert !(hmThemeQtOff.config.xdg.configFile ? "qt6ct/colors/scoot-look.conf");
      true
    )
    (
      assert !(hmThemeQtOff.config.systemd.user.sessionVariables ? QT_QPA_PLATFORMTHEME);
      true
    )
    # ...and each cursor/fonts opt-out is recorded for the managed
    # sync beside the declared default (the compositor and bar configs
    # carry no look values at all anymore, so "no `cursor_theme` in
    # `settings`" holds with the target on too and pins nothing about
    # the switch itself: the targets file below is the real pin)...
    (
      assert hmThemeCursorOff.config.xdg.configFile."scoot/look-nix-targets".text == "cursor";
      true
    )
    (
      assert !(hmThemeCursorOff.config.systemd.user.sessionVariables ? XCURSOR_THEME);
      true
    )
    (
      assert hmThemeFontsOff.config.xdg.configFile."scoot/look-nix-targets".text == "fonts";
      true
    )
    (
      assert !(hmThemeFontsOff.config.xdg.configFile ? "fontconfig/conf.d/10-scoot-look.conf");
      true
    )
    (
      assert !hmThemeFontsOff.config.fonts.fontconfig.enable;
      true
    )
    (
      assert !(hmThemeTerminalOff.config.xdg.configFile ? "foot/foot.ini");
      true
    )
    (
      assert hmThemeTerminalOff.config.xdg.configFile ? "starship.toml";
      true
    )
    # ...an upstream module owning the same path wins (its file
    # stands, ours stays out)...
    (
      assert allAssertionsHold hmThemeUpstream.config;
      true
    )
    (
      assert hmThemeUpstream.config.xdg.configFile ? "foot/foot.ini";
      true
    )
    (
      assert allAssertionsHold hmThemeUpstreamOn.config;
      true
    )
    (
      assert !(hmThemeUpstreamOn.config.xdg.configFile ? "foot/foot.ini");
      true
    )
    (
      assert !(hmThemeUpstreamOn.config.xdg.configFile ? "starship.toml");
      true
    )
    (
      assert !(hmThemeUpstreamOn.config.xdg.configFile ? "helix/config.toml");
      true
    )
    (
      assert !(hmThemeUpstreamOn.config.xdg.configFile ? "btop/btop.conf");
      true
    )
    # ...an upstream GTK module owns `settings.ini` (its text stands,
    # ours stays out) while the css and dconf it does not own stay
    # themed -- its own dconf leaf merging beside ours...
    (
      assert allAssertionsHold hmThemeGtk.config;
      true
    )
    (
      assert hmThemeGtk.config.xdg.configFile."gtk-3.0/settings.ini".source == null;
      true
    )
    (
      assert hmThemeGtk.config.xdg.configFile."gtk-4.0/settings.ini".source == null;
      true
    )
    (
      assert hmThemeGtk.config.xdg.configFile."gtk-3.0/settings.ini".text == "[Settings]\nuser-gtk=1\n";
      true
    )
    (
      assert hmThemeGtk.config.xdg.configFile ? "gtk-3.0/gtk.css";
      true
    )
    (
      assert hmThemeGtk.config.xdg.configFile ? "gtk-4.0/gtk.css";
      true
    )
    (
      assert
        hmThemeGtk.config.dconf.settings."org/gnome/desktop/interface" == {
          gtk-theme = "UserTheme";
        };
      true
    )
    # ...and the claims file carries that owned leaf, so `sync` leaves
    # it to home-manager...
    (
      assert
        hmThemeGtk.config.xdg.configFile."scoot/look-nix-claims".text
        == "/org/gnome/desktop/interface/gtk-theme";
      true
    )
    # ...its css owned too (both versions' files stay out together)...
    (
      assert allAssertionsHold hmThemeGtkCss.config;
      true
    )
    (
      assert hmThemeGtkCss.config.xdg.configFile."gtk-3.0/gtk.css".source == null;
      true
    )
    (
      assert hmThemeGtkCss.config.xdg.configFile."gtk-3.0/gtk.css".text == "/* user css */";
      true
    )
    (
      assert !(hmThemeGtkCss.config.xdg.configFile ? "gtk-4.0/gtk.css");
      true
    )
    # ...its `color-scheme` leaf owned (its value wins, ours stays out)...
    (
      assert allAssertionsHold hmThemeGtkScheme.config;
      true
    )
    (
      assert
        hmThemeGtkScheme.config.dconf.settings."org/gnome/desktop/interface" == {
          color-scheme = "prefer-dark";
        };
      true
    )
    # ...and the claims file beside the declared default carries that
    # owned leaf (full dconf path), so `sync` leaves it to
    # home-manager however the live value reads...
    (
      assert
        hmThemeGtkScheme.config.xdg.configFile."scoot/look-nix-claims".text
        == "/org/gnome/desktop/interface/color-scheme";
      true
    )
    # ...an upstream Qt module owns `qt6ct.conf` (its source stands,
    # ours stays out, while the scheme beside it stays theme-owned)...
    (
      assert allAssertionsHold hmThemeQt.config;
      true
    )
    (
      assert lib.hasSuffix "user-qt6ct.conf" (
        toString hmThemeQt.config.xdg.configFile."qt6ct/qt6ct.conf".source
      );
      true
    )
    (
      assert hmThemeQt.config.xdg.configFile ? "qt6ct/colors/scoot-look.conf";
      true
    )
    # ...Qt enabled without settings (nothing owned: our config stays)...
    (
      assert allAssertionsHold hmThemeQtBare.config;
      true
    )
    (
      assert hmThemeQtBare.config.xdg.configFile ? "qt6ct/qt6ct.conf";
      true
    )
    # ...a user's own `QT_PLUGIN_PATH` beside the theme: the shell
    # search list still carries both theme plugin dirs (home-manager
    # prepends them before `$QT_PLUGIN_PATH` at login), and the
    # manager default stands...
    (
      assert allAssertionsHold hmThemeUserPluginPath.config;
      true
    )
    (
      assert builtins.length hmThemeUserPluginPath.config.home.sessionSearchVariables.QT_PLUGIN_PATH == 2;
      true
    )
    (
      assert lib.all (
        d: lib.hasSuffix "/lib/qt-6/plugins" d
      ) hmThemeUserPluginPath.config.home.sessionSearchVariables.QT_PLUGIN_PATH;
      true
    )
    (
      assert lib.hasInfix "qt-6/plugins"
        hmThemeUserPluginPath.config.systemd.user.sessionVariables.QT_PLUGIN_PATH;
      true
    )
    (
      assert hmThemeUserPluginPath.config.home.sessionVariables.QT_PLUGIN_PATH == "/user/fcitx-plugins";
      true
    )
    # ...and a manager-level value wins there (the single-string join
    # has no composition: same replacement home-manager's own qt
    # module uses), while the shell search list still carries the
    # theme's dirs...
    (
      assert allAssertionsHold hmThemeUserManagerPluginPath.config;
      true
    )
    (
      assert
        hmThemeUserManagerPluginPath.config.systemd.user.sessionVariables.QT_PLUGIN_PATH
        == "/user/fcitx-plugins";
      true
    )
    (
      assert
        builtins.length hmThemeUserManagerPluginPath.config.home.sessionSearchVariables.QT_PLUGIN_PATH == 2;
      true
    )
    # ...with no user value at all, the search list is exactly the two
    # theme dirs...
    (
      assert
        hmTheme.config.home.sessionSearchVariables.QT_PLUGIN_PATH
        == hmThemeQtBare.config.home.sessionSearchVariables.QT_PLUGIN_PATH;
      true
    )
    (
      assert builtins.length hmTheme.config.home.sessionSearchVariables.QT_PLUGIN_PATH == 2;
      true
    )
    # ...beside the bar module the bar font is the plain default (the
    # look's own face arrives as a runtime layer now, never as an
    # eval-time `bar.font`)...
    (
      assert allAssertionsHold hmThemeBar.config;
      true
    )
    (
      assert
        hmThemeBar.config.programs.scootbar.settings.bar.font
        == "${pkgs.dejavu_fonts.minimal}/share/fonts/truetype/DejaVuSans.ttf";
      true
    )
    # ...a user `uiPackage` override reaches the catalog render instead:
    # the override changes the render derivation's closure (a different
    # font input), pinned by output path — computable at evaluation,
    # without building...
    (
      assert allAssertionsHold hmThemeBarUiPkg.config;
      true
    )
    (
      assert
        hmThemeBarUiPkg.config.xdg.dataFile."scoot/rendered/linen".source.outPath
        != hmThemeBar.config.xdg.dataFile."scoot/rendered/linen".source.outPath;
      true
    )
    # ...opted out of fonts, the DejaVu default stands...
    (
      assert
        hmThemeBarFontsOff.config.programs.scootbar.settings.bar.font
        == "${pkgs.dejavu_fonts.minimal}/share/fonts/truetype/DejaVuSans.ttf";
      true
    )
    # Refusals: each null tool beside its target...
    (
      assert builtins.length (failing hmThemeNoCursorPkg.config) == 1;
      true
    )
    (
      assert lib.hasInfix "theme.cursor.package is null" (
        builtins.head (failing hmThemeNoCursorPkg.config)
      );
      true
    )
    (
      assert builtins.length (failing hmThemeNoIconPkg.config) == 1;
      true
    )
    (
      assert lib.hasInfix "theme.icon.package is null" (builtins.head (failing hmThemeNoIconPkg.config));
      true
    )
    (
      assert builtins.length (failing hmThemeNoUiPkg.config) == 1;
      true
    )
    (
      assert lib.hasInfix "theme.fonts.uiPackage is null" (builtins.head (failing hmThemeNoUiPkg.config));
      true
    )
    (
      assert builtins.length (failing hmThemeNoSansPkg.config) == 1;
      true
    )
    (
      assert lib.hasInfix "theme.fonts.sansPackage is null" (
        builtins.head (failing hmThemeNoSansPkg.config)
      );
      true
    )
    (
      assert builtins.length (failing hmThemeNoMonoPkg.config) == 1;
      true
    )
    (
      assert lib.hasInfix "theme.fonts.monoPackage is null" (
        builtins.head (failing hmThemeNoMonoPkg.config)
      );
      true
    )
    (
      assert builtins.length (failing hmThemeNoQtPkg.config) == 1;
      true
    )
    (
      assert lib.hasInfix "theme.qt.package is null" (builtins.head (failing hmThemeNoQtPkg.config));
      true
    )
    (
      assert builtins.length (failing hmThemeNoQtStylePkg.config) == 1;
      true
    )
    (
      assert lib.hasInfix "theme.qt.stylePackage is null" (
        builtins.head (failing hmThemeNoQtStylePkg.config)
      );
      true
    )
    # NixOS: the greeter behind the profile with a look (backdrop
    # pairing, the dark setting, the look's CSS and font)...
    (
      assert allAssertionsHold osThemeGreeterDark.config;
      true
    )
    (
      assert osThemeGreeterDark.config.services.displayManager.regreet.enable;
      true
    )
    (
      assert
        osThemeGreeterDark.config.services.displayManager.regreet.settings.GTK.application_prefer_dark_theme;
      true
    )
    (
      assert lib.hasSuffix "regreet.css" (
        toString osThemeGreeterDark.config.services.displayManager.regreet.extraCss
      );
      true
    )
    (
      assert osThemeGreeterDark.config.services.displayManager.regreet.font.name == "Inter";
      true
    )
    (
      assert osThemeGreeterDark.config.services.displayManager.regreet.font.size == 12;
      true
    )
    (
      assert greeterBackdropOf "afterglow" osThemeGreeterDark;
      true
    )
    (
      assert builtins.elem osThemeGreeterDark.config.programs.scoot.desktop.theme.fonts.sansPackage
        osThemeGreeterDark.config.fonts.packages;
      true
    )
    # ...linen: its own photo behind a light login card...
    (
      assert allAssertionsHold osThemeGreeterLight.config;
      true
    )
    (
      assert osThemeGreeterLight.config.services.displayManager.regreet.enable;
      true
    )
    (
      assert
        osThemeGreeterLight.config.services.displayManager.regreet.settings.GTK.application_prefer_dark_theme
        == false;
      true
    )
    (
      assert lib.hasSuffix "regreet.css" (
        toString osThemeGreeterLight.config.services.displayManager.regreet.extraCss
      );
      true
    )
    (
      assert osThemeGreeterLight.config.services.displayManager.regreet.font.name == "Inter";
      true
    )
    (
      assert greeterBackdropOf "linen" osThemeGreeterLight;
      true
    )
    # ...opted out, and without a look, the greeter stands unthemed
    # (no look CSS, no look backdrop, no forced dark setting)...
    (
      assert allAssertionsHold osThemeGreeterOff.config;
      true
    )
    (
      assert osThemeGreeterOff.config.services.displayManager.regreet.extraCss == "";
      true
    )
    (
      assert osThemeGreeterOff.config.programs.scoot.greeter.background == null;
      true
    )
    (
      assert
        ((osThemeGreeterOff.config.services.displayManager.regreet.settings.GTK or { })
          .application_prefer_dark_theme or null
        ) == null;
      true
    )
    (
      assert allAssertionsHold osThemeGreeterNoLook.config;
      true
    )
    (
      assert osThemeGreeterNoLook.config.services.displayManager.regreet.extraCss == "";
      true
    )
    (
      assert osThemeGreeterNoLook.config.programs.scoot.greeter.background == null;
      true
    )
    # ...the greeter's look defaults to the declared look...
    (
      assert osThemeGreeterDark.config.programs.scoot.greeter.look == "afterglow";
      true
    )
    # ...an explicit greeter look pins the login screen while the
    # session default stays elsewhere: linen's sheet and backdrop, not
    # afterglow's (read the sheet: linen's cloud white, never
    # afterglow's violet night)...
    (
      assert allAssertionsHold osThemeGreeterExplicit.config;
      true
    )
    (
      assert osThemeGreeterExplicit.config.programs.scoot.greeter.look == "linen";
      true
    )
    (
      assert lib.hasInfix "#f5f1f4" (
        builtins.readFile osThemeGreeterExplicit.config.services.displayManager.regreet.extraCss
      );
      true
    )
    (
      assert
        !(lib.hasInfix "#15131a" (
          builtins.readFile osThemeGreeterExplicit.config.services.displayManager.regreet.extraCss
        ));
      true
    )
    (
      assert greeterBackdropOf "linen" osThemeGreeterExplicit;
      true
    )
    (
      assert !(greeterBackdropOf "afterglow" osThemeGreeterExplicit);
      true
    )
    # ...and the session default never leaks into it: the explicit
    # login screen equals the linen-default one, file for file. A live
    # swap repoints only the session's own state, so this equality is
    # what keeps it from ever reaching the greeter.
    (
      assert
        osThemeGreeterExplicit.config.services.displayManager.regreet.extraCss
        == osThemeGreeterLight.config.services.displayManager.regreet.extraCss;
      true
    )
    (
      assert
        osThemeGreeterExplicit.config.programs.scoot.greeter.background
        == osThemeGreeterLight.config.programs.scoot.greeter.background;
      true
    )
    # ...a custom catalog look themes from its manifest: light, its own
    # CSS leaf, no backdrop (a color wallpaper pairs nothing)...
    (
      assert allAssertionsHold osThemeGreeterCustom.config;
      true
    )
    (
      assert osThemeGreeterCustom.config.programs.scoot.greeter.look == "greeter-oak";
      true
    )
    (
      assert
        osThemeGreeterCustom.config.services.displayManager.regreet.settings.GTK.application_prefer_dark_theme
        == false;
      true
    )
    (
      assert osThemeGreeterCustom.config.services.displayManager.regreet.font.name == "Inter";
      true
    )
    (
      assert osThemeGreeterCustom.config.programs.scoot.greeter.background == null;
      true
    )
    (
      assert lib.hasSuffix "apps/regreet.css" (
        toString osThemeGreeterCustom.config.services.displayManager.regreet.extraCss
      );
      true
    )
    (
      assert lib.hasInfix "#B0722A" (
        builtins.readFile osThemeGreeterCustom.config.services.displayManager.regreet.extraCss
      );
      true
    )
    # ...a custom look with no CSS leaf of its own inherits its base's
    # sheet down the `extends` chain: oak's leaf (not pine's), oak's
    # bark accent in it, the very file the oak evaluation resolves —
    # with light through oak, Inter through afterglow, and no
    # backdrop from a color wallpaper...
    (
      assert allAssertionsHold osThemeGreeterChainCss.config;
      true
    )
    (
      assert osThemeGreeterChainCss.config.programs.scoot.greeter.look == "greeter-pine";
      true
    )
    (
      assert
        osThemeGreeterChainCss.config.services.displayManager.regreet.settings.GTK.application_prefer_dark_theme
        == false;
      true
    )
    (
      assert osThemeGreeterChainCss.config.services.displayManager.regreet.font.name == "Inter";
      true
    )
    (
      assert osThemeGreeterChainCss.config.programs.scoot.greeter.background == null;
      true
    )
    (
      assert lib.hasSuffix "greeter-oak/apps/regreet.css" (
        toString osThemeGreeterChainCss.config.services.displayManager.regreet.extraCss
      );
      true
    )
    (
      assert lib.hasInfix "#B0722A" (
        builtins.readFile osThemeGreeterChainCss.config.services.displayManager.regreet.extraCss
      );
      true
    )
    (
      assert
        osThemeGreeterChainCss.config.services.displayManager.regreet.extraCss
        == osThemeGreeterCustom.config.services.displayManager.regreet.extraCss;
      true
    )
    # ...an unknown greeter look fails, naming the catalog...
    (
      assert builtins.length (failing osThemeGreeterBadLook.config) == 1;
      true
    )
    (
      assert lib.hasInfix "programs.scoot.greeter.look is" (
        builtins.head (failing osThemeGreeterBadLook.config)
      );
      true
    )
    # ...and a greeter look without the profile fails too.
    (
      assert builtins.length (failing osThemeGreeterNoEnable.config) == 1;
      true
    )
    (
      assert lib.hasInfix "programs.scoot.greeter.look needs" (
        builtins.head (failing osThemeGreeterNoEnable.config)
      );
      true
    )
  ];

  # The shipped looks agree with their examples (`looks-examples-check.nix`):
  # each `looks/<name>/look.toml` against `docs/examples/<name>/`, over
  # the style tokens and the foot hues. The look directories are the
  # single source of truth -- the Nix side reads the same manifests at
  # evaluation -- so no registry counterpart is left to compare. Pure
  # evaluation, so it runs on every platform, not only where the
  # desktop profile can run.
  _lookShippedPins = import ./looks-examples-check.nix { inherit lib; };

  # --- the look catalog (`programs.scoot.looks`, `programs.scoot.look`) ---
  # The declared default, the catalog links, the claims file and the
  # sync step; the priority table (explicit beats profile beats the
  # null option default); custom paths, first-wins and the refusals.
  # The section 6.3 rule corners themselves run in `scootctl`'s sync
  # suite (same names, scripted peers); the rollback corner runs live
  # on the dev VM (a generation switch with a live choice).
  _lookCatalogPins = lib.optionals isLinux [
    # An explicit look beats the profile default; the declared default
    # names it...
    (
      assert allAssertionsHold hmLookExplicit.config;
      true
    )
    (
      assert hmLookExplicit.config.programs.scoot.look == "linen";
      true
    )
    (
      assert hmLookExplicit.config.xdg.configFile."scoot/look-default".text == "linen";
      true
    )
    # ...the profile alone resolves to afterglow...
    (
      assert allAssertionsHold hmLookDefault.config;
      true
    )
    (
      assert hmLookDefault.config.programs.scoot.look == "afterglow";
      true
    )
    (
      assert hmLookDefault.config.xdg.configFile."scoot/look-default".text == "afterglow";
      true
    )
    # ...the targets file rides beside the declared default: empty
    # with every target on, absent with no catalog at all, and one
    # opted-out name per line otherwise...
    (
      assert hmLookDefault.config.xdg.configFile."scoot/look-nix-targets".text == "";
      true
    )
    # ...Nix-declared user targets link as one directory symlink per
    # target (`scoot/look-targets/<name>` -> a store dir of regular files,
    # no catalog, no profile, no sync step involved)...
    (
      assert allAssertionsHold hmUserTargets.config;
      true
    )
    (
      # ...each target is a directory source, not per-file entries.
      assert hmUserTargets.config.xdg.configFile ? "scoot/look-targets/kitty-colors";
      true
    )
    (
      assert hmUserTargets.config.xdg.configFile."scoot/look-targets/kitty-colors".source != null;
      true
    )
    (
      assert !(hmUserTargets.config.xdg.configFile ? "scoot/look-targets/kitty-colors/target.toml");
      true
    )
    (
      assert !(hmUserTargets.config.xdg.configFile ? "scoot/look-targets/kitty-colors/template");
      true
    )
    (
      assert hmUserTargets.config.xdg.configFile ? "scoot/look-targets/ghostty-theme";
      true
    )
    (
      assert !(hmUserTargets.config.xdg.configFile ? "scoot/look-targets/ghostty-theme/target.toml");
      true
    )
    (
      assert !(hmUserTargets.config.xdg.configFile ? "scoot/look-targets/ghostty-theme/template");
      true
    )
    (
      assert hmUserTargets.config.xdg.configFile ? "scoot/look-targets/quoting";
      true
    )
    (
      assert !(hmUserTargets.config.xdg.configFile ? "scoot/look-targets/quoting/target.toml");
      true
    )
    (
      assert hmUserTargets.config.xdg.configFile ? "scoot/look-targets/tofile-theme";
      true
    )
    # ...and a bad output, a non-ASCII output, or a bad name fails the
    # evaluation (the throw names the entry; `tryEval` keeps only success
    # here, so the message is reviewed beside the option, not pinned).
    (
      assert !hmUserTargetsBadOutputRefused.success;
      true
    )
    (
      assert !hmUserTargetsBadUnicodeRefused.success;
      true
    )
    (
      assert !hmUserTargetsBadNameRefused.success;
      true
    )
    (
      assert !(hmLookNoPackage.config.xdg.configFile ? "scoot/look-nix-targets");
      true
    )
    (
      assert allAssertionsHold hmLookTargetsOff.config;
      true
    )
    (
      assert hmLookTargetsOff.config.xdg.configFile."scoot/look-nix-targets".text == "cursor\nfonts";
      true
    )
    # ...a custom look beside shipped ones: the manifest name is the
    # catalog name, each source and render installs, and the declared
    # default names it...
    (
      assert allAssertionsHold hmLookCustom.config;
      true
    )
    (
      assert hmLookCustom.config.programs.scoot.look == "my-green";
      true
    )
    (
      assert hmLookCustom.config.xdg.configFile."scoot/look-default".text == "my-green";
      true
    )
    (
      assert lib.hasSuffix "-my-green" (
        toString hmLookCustom.config.xdg.dataFile."scoot/looks/my-green".source
      );
      true
    )
    (
      assert
        hmLookCustom.config.xdg.dataFile."scoot/rendered/my-green".source.name
        == "scoot-look-my-green-rendered";
      true
    )
    # ...first wins: the path entry for linen beside the shipped
    # `"linen"` keeps the shipped source (catalog order, not store
    # basename)...
    (
      assert hmLookCustom.config.xdg.dataFile."scoot/looks/linen".source == "${../looks/linen}";
      true
    )
    (
      assert
        !(lib.hasInfix "test-looks" (toString hmLookCustom.config.xdg.dataFile."scoot/looks/linen".source));
      true
    )
    # ...no render binary means no catalog at all (still asserting
    # clean: files-only setups manage no looks)...
    (
      assert allAssertionsHold hmLookNoPackage.config;
      true
    )
    (
      assert !(hmLookNoPackage.config.xdg.dataFile ? "scoot/looks/linen");
      true
    )
    (
      assert !(hmLookNoPackage.config.xdg.dataFile ? "scoot/rendered/linen");
      true
    )
    (
      assert !(hmLookNoPackage.config.xdg.configFile ? "scoot/look-default");
      true
    )
    (
      assert !(hmLookNoPackage.config.home.activation ? scootLookSync);
      true
    )
    # ...no scoot binary still installs the catalog, with a PATH
    # lookup for the sync instead of a failed switch...
    (
      assert allAssertionsHold hmLookFilesOnly.config;
      true
    )
    (
      assert hmLookFilesOnly.config.xdg.configFile."scoot/look-default".text == "linen";
      true
    )
    (
      assert lib.hasInfix "command -v scoot" hmLookFilesOnly.config.home.activation.scootLookSync.data;
      true
    )
    # ...an unknown declared default fails, naming the catalog...
    (
      assert builtins.length (failing hmLookUnknown.config) == 1;
      true
    )
    (
      assert lib.hasInfix "nosuchlook" (builtins.head (failing hmLookUnknown.config));
      true
    )
    # ...and a look without the profile is refused.
    (
      assert builtins.length (failing hmLookNoEnable.config) == 1;
      true
    )
    (
      assert lib.hasInfix "programs.scoot.look needs" (builtins.head (failing hmLookNoEnable.config));
      true
    )
    # The NixOS-module-only catalog: the same entries as a system
    # package pair, the declared default in `/etc`, and no claims
    # (nothing merges `dconf.settings` from this side)...
    (
      assert allAssertionsHold osLookCatalog.config;
      true
    )
    (
      assert osLookCatalog.config.programs.scoot.look == "linen";
      true
    )
    (
      assert osLookCatalog.config.environment.etc."scoot/look-default".text == "linen";
      true
    )
    (
      assert osLookCatalog.config.environment.etc."scoot/look-nix-claims".text == "";
      true
    )
    # ...the system environment links the catalog into
    # `/run/current-system/sw`: only `pathsToLink` subpaths land
    # there, so without the entry the package installs yet the
    # runtime's `sw/share/scoot/{looks,rendered}` stays empty. The
    # derivation itself carrying that tree is proven by the build
    # below (10f).
    (
      assert builtins.elem "/share/scoot" osLookCatalog.config.environment.pathsToLink;
      true
    )
    (
      assert osLookCatalog.config.environment.etc."scoot/look-nix-targets".text == "";
      true
    )
    # ...and the look's families sit on the system fontconfig path (the
    # bar face, the sans and the terminal face — previously only the
    # greeter's sans installed, so `apply` refused the other two on
    # NixOS systems without the home-manager theme)...
    (
      assert builtins.elem osLookCatalog.config.programs.scoot.desktop.theme.fonts.uiPackage
        osLookCatalog.config.fonts.packages;
      true
    )
    (
      assert builtins.elem osLookCatalog.config.programs.scoot.desktop.theme.fonts.sansPackage
        osLookCatalog.config.fonts.packages;
      true
    )
    (
      assert builtins.elem osLookCatalog.config.programs.scoot.desktop.theme.fonts.monoPackage
        osLookCatalog.config.fonts.packages;
      true
    )
    # ...the metric-compatible families web pages name (Liberation for
    # Arial/Times New Roman/Courier New, Gyre for Helvetica/Times/Courier)
    # sit beside them, and clearing the option leaves only the look's three...
    (
      assert builtins.length osLookCatalog.config.programs.scoot.desktop.theme.fonts.compatPackages == 2;
      assert lib.all (
        p: builtins.elem p osLookCatalog.config.fonts.packages
      ) osLookCatalog.config.programs.scoot.desktop.theme.fonts.compatPackages;
      true
    )
    (
      assert
        osLookNoCompat.config.fonts.packages == [
          osLookCatalog.config.programs.scoot.desktop.theme.fonts.uiPackage
          osLookCatalog.config.programs.scoot.desktop.theme.fonts.sansPackage
          osLookCatalog.config.programs.scoot.desktop.theme.fonts.monoPackage
        ];
      true
    )
    # ...opting the fonts target out installs none of them...
    (
      assert osLookTargetsOff.config.fonts.packages == [ ];
      true
    )
    (
      assert allAssertionsHold osLookTargetsOff.config;
      true
    )
    (
      assert osLookTargetsOff.config.environment.etc."scoot/look-nix-targets".text == "cursor\nfonts";
      true
    )
    (
      assert lib.any (
        p: (p.name or "") == "scoot-looks-catalog"
      ) osLookCatalog.config.environment.systemPackages;
      true
    )
  ];

  _darwinAudioPins = lib.optionals (!isLinux) [
    # Home-manager: every tool null, nothing installed for the slot...
    (
      assert hmAudio.config.programs.scoot.desktop.audio.osd.package == null;
      true
    )
    (
      assert hmAudio.config.programs.scoot.desktop.audio.dumpPackage == null;
      true
    )
    # ...and the slot's own assertions refusing loudly, naming each
    # tool (this slot's two)...
    (
      assert lib.any (m: lib.hasInfix "audio.osd.package is null" m) (failing hmAudio.config);
      true
    )
    (
      assert lib.any (m: lib.hasInfix "audio.dumpPackage is null" m) (failing hmAudio.config);
      true
    )
    # Standalone (no profile): just the slot's own two.
    (
      assert builtins.length (failing hmAudioStandalone.config) == 2;
      true
    )
    # NixOS: the same nulls (no OSD installed for the slot)...
    (
      assert osAudio.config.programs.scoot.desktop.audio.osd.package == null;
      true
    )
    (
      assert osAudio.config.programs.scoot.desktop.audio.dumpPackage == null;
      true
    )
    # ...refused loudly there too.
    (
      assert builtins.length (failing osAudioStandalone.config) == 2;
      true
    )
  ];

  # --- auth/secrets slots off Linux (fail `nix flake check` at eval) ---
  #
  # --- theme off Linux (fail `nix flake check` at eval) ---
  #
  # The tools above are Linux-only: off Linux each package defaults to
  # null, which the slot's own assertions refuse loudly instead of
  # installing nothing silently. Empty off Linux (the Linux check
  # above is where the slot is pinned).
  _darwinAuthPins = lib.optionals (!isLinux) [
    # Home-manager: every tool null, nothing installed for the slot...
    (
      assert hmAuth.config.programs.scoot.desktop.auth.package == null;
      true
    )
    (
      assert hmAuth.config.programs.scoot.desktop.secrets.package == null;
      true
    )
    (
      assert hmAuth.config.programs.scoot.desktop.secrets.clientPackage == null;
      true
    )
    # ...and the slot's own assertions refusing loudly (the idle
    # policy's five plus the daemon's one plus the launcher's one
    # plus the clipboard slot's three plus the capture slot's four
    # plus the audio slot's two plus the night light's one plus
    # the agent's one plus the keyring's two plus the apps slots' six (the terminal's one, each picker's two, the automounter's one): the profile is on
    # in this evaluation)...
    (
      assert builtins.length (failing hmAuth.config) == 26;
      true
    )
    (
      assert lib.any (m: lib.hasInfix "auth.package is null" m) (failing hmAuth.config);
      true
    )
    (
      assert lib.any (m: lib.hasInfix "secrets.package is null" m) (failing hmAuth.config);
      true
    )
    (
      assert lib.any (m: lib.hasInfix "secrets.clientPackage is null" m) (failing hmAuth.config);
      true
    )
    # Standalone (no profile): just the slot's own three.
    (
      assert builtins.length (failing hmAuthStandalone.config) == 3;
      true
    )
    # NixOS: the same nulls (no agent or keyring installed for the
    # slot)...
    (
      assert osAuth.config.programs.scoot.desktop.auth.package == null;
      true
    )
    (
      assert osAuth.config.programs.scoot.desktop.secrets.package == null;
      true
    )
    (
      assert osAuth.config.programs.scoot.desktop.secrets.clientPackage == null;
      true
    )
    # ...refused loudly there too (the idle policy's five plus the
    # daemon's one plus the launcher's one plus the clipboard slot's
    # three plus the capture slot's five on this side plus the
    # audio slot's two plus the night light's one plus the
    # agent's one plus the keyring's two plus the apps slots' six (the terminal's one, each picker's two, the automounter's one)).
    (
      assert builtins.length (failing osAuth.config) == 27;
      true
    )
  ];
  _darwinThemePins = lib.optionals (!isLinux) [
    # Home-manager: every tool null...
    (
      assert hmTheme.config.programs.scoot.desktop.theme.cursor.package == null;
      true
    )
    (
      assert hmTheme.config.programs.scoot.desktop.theme.icon.package == null;
      true
    )
    (
      assert hmTheme.config.programs.scoot.desktop.theme.fonts.uiPackage == null;
      true
    )
    (
      assert hmTheme.config.programs.scoot.desktop.theme.fonts.monoPackage == null;
      true
    )
    (
      assert hmTheme.config.programs.scoot.desktop.theme.fonts.sansPackage == null;
      true
    )
    # ...and fontconfig stays off with the packages null (nothing to
    # point it at off Linux)...
    (
      assert !hmTheme.config.fonts.fontconfig.enable;
      true
    )
    (
      assert hmTheme.config.programs.scoot.desktop.theme.qt.package == null;
      true
    )
    (
      assert hmTheme.config.programs.scoot.desktop.theme.qt.stylePackage == null;
      true
    )
    # ...refused loudly, naming each tool (among the other slots'
    # own refusals beside them -- hence `any`, never a count)...
    (
      assert lib.any (m: lib.hasInfix "theme.cursor.package is null" m) (failing hmTheme.config);
      true
    )
    (
      assert lib.any (m: lib.hasInfix "theme.icon.package is null" m) (failing hmTheme.config);
      true
    )
    (
      assert lib.any (m: lib.hasInfix "theme.fonts.uiPackage is null" m) (failing hmTheme.config);
      true
    )
    (
      assert lib.any (m: lib.hasInfix "theme.fonts.sansPackage is null" m) (failing hmTheme.config);
      true
    )
    (
      assert lib.any (m: lib.hasInfix "theme.qt.package is null" m) (failing hmTheme.config);
      true
    )
  ];

  # --- capture slot off Linux (fail `nix flake check` at eval) ---
  #
  # The tools above are Linux-only: off Linux each package defaults to
  # null, which the slot's own assertions refuse loudly instead of
  # installing nothing silently. Empty off Linux (the Linux check
  # above is where the slot is pinned).
  _darwinCapturePins = lib.optionals (!isLinux) [
    # Home-manager: every tool null, nothing installed for the slot...
    (
      assert hmCapture.config.programs.scoot.desktop.capture.grimPackage == null;
      true
    )
    (
      assert hmCapture.config.programs.scoot.desktop.capture.slurpPackage == null;
      true
    )
    (
      assert hmCapture.config.programs.scoot.desktop.capture.menuPackage == null;
      true
    )
    (
      assert hmCapture.config.programs.scoot.desktop.capture.wlClipboardPackage == null;
      true
    )
    # ...and the slot's own assertions refusing loudly, naming each
    # tool (the idle policy's five plus the daemon's one plus the
    # launcher's one plus the clipboard slot's three plus this slot's
    # four plus the audio slot's two plus the night light's one plus
    # the theme's seven plus the agent's one plus the keyring's two plus the apps slots' six (the terminal's one, each picker's two, the automounter's one):
    # the profile is on in this evaluation).
    (
      assert builtins.length (failing hmCapture.config) == 33;
      true
    )
    (
      assert lib.any (m: lib.hasInfix "capture.grimPackage is null" m) (failing hmCapture.config);
      true
    )
    (
      assert lib.any (m: lib.hasInfix "capture.slurpPackage is null" m) (failing hmCapture.config);
      true
    )
    (
      assert lib.any (m: lib.hasInfix "capture.menuPackage is null" m) (failing hmCapture.config);
      true
    )
    (
      assert lib.any (m: lib.hasInfix "capture.wlClipboardPackage is null" m) (failing hmCapture.config);
      true
    )
    # Standalone (no profile): just the slot's own four.
    (
      assert builtins.length (failing hmCaptureStandalone.config) == 4;
      true
    )
    # NixOS: the same nulls (no backends installed for the slot)...
    (
      assert osCapture.config.programs.scoot.desktop.capture.portalWlrPackage == null;
      true
    )
    (
      assert osCapture.config.programs.scoot.desktop.capture.portalGtkPackage == null;
      true
    )
    # ...refused loudly there too (the idle policy's five plus the
    # daemon's one plus the launcher's one plus the clipboard slot's
    # three plus this slot's five -- gtk beside wlr -- plus the
    # audio slot's two plus the night light's one plus the agent's
    # one plus the keyring's two plus the apps slots' six (the terminal's one, each picker's two, the automounter's one)).
    (
      assert builtins.length (failing osCapture.config) == 27;
      true
    )
  ];

  # --- clipboard slot off Linux (fail `nix flake check` at eval) ---
  #
  # The tools above are Linux-only: off Linux each package defaults to
  # null, which the slot's own assertions refuse loudly instead of
  # installing nothing silently. Empty off Linux (the Linux check above
  # is where the slot is pinned).
  _darwinClipPins = lib.optionals (!isLinux) [
    # Home-manager: every tool null, nothing installed for the slot...
    (
      assert hmClip.config.programs.scoot.desktop.clipboard.managerPackage == null;
      true
    )
    (
      assert hmClip.config.programs.scoot.desktop.clipboard.wlClipboardPackage == null;
      true
    )
    (
      assert hmClip.config.programs.scoot.desktop.clipboard.menuPackage == null;
      true
    )
    # ...and the slot's own assertions refusing loudly, naming each
    # switch (the idle policy's five plus the daemon's one plus the
    # launcher's one plus the slot's three plus the capture slot's
    # four plus the audio slot's two plus the night light's one plus
    # the theme's seven plus the agent's one plus the keyring's two plus the apps slots' six (the terminal's one, each picker's two, the automounter's one):
    # the profile is on in this evaluation).
    (
      assert builtins.length (failing hmClip.config) == 33;
      true
    )
    (
      assert lib.any (m: lib.hasInfix "clipboard.managerPackage is null" m) (failing hmClip.config);
      true
    )
    (
      assert lib.any (m: lib.hasInfix "clipboard.wlClipboardPackage is null" m) (failing hmClip.config);
      true
    )
    (
      assert lib.any (m: lib.hasInfix "clipboard.menuPackage is null" m) (failing hmClip.config);
      true
    )
    # Standalone (no profile): just the slot's own three.
    (
      assert builtins.length (failing hmClipStandalone.config) == 3;
      true
    )
    # NixOS: the same nulls (no tools installed for the slot)...
    (
      assert osClip.config.programs.scoot.desktop.clipboard.managerPackage == null;
      true
    )
    # ...refused loudly there too (one more than before: the
    # launcher's null joins the count on this side as well -- plus
    # the audio slot's two plus the night light's one beside it,
    # plus the apps slots' six).
    (
      assert builtins.length (failing osClip.config) == 27;
      true
    )
  ];

  # --- desktop apps off Linux (fail `nix flake check` at eval) ---
  #
  # foot, pcmanfm, nmcli, bluetoothctl, fuzzel and udiskie are
  # Linux-only: off Linux their packages default to null, which each
  # slot's own assertion refuses loudly instead of installing nothing
  # silently. Empty off Linux (the Linux check above is where the
  # slots are pinned).
  _darwinAppsPins = lib.optionals (!isLinux) [
    # Home-manager: every tool null, nothing installed for the slots...
    (
      assert hmApps.config.programs.scoot.desktop.apps.terminal.package == null;
      true
    )
    (
      assert hmApps.config.programs.scoot.desktop.apps.fileManager.package == null;
      true
    )
    (
      assert hmApps.config.programs.scoot.desktop.apps.network.cliPackage == null;
      true
    )
    (
      assert hmApps.config.programs.scoot.desktop.apps.network.menuPackage == null;
      true
    )
    (
      assert hmApps.config.programs.scoot.desktop.apps.bluetooth.cliPackage == null;
      true
    )
    (
      assert hmApps.config.programs.scoot.desktop.apps.bluetooth.menuPackage == null;
      true
    )
    (
      assert hmApps.config.programs.scoot.desktop.automount.package == null;
      true
    )
    # ...and the slots' own assertions refusing loudly, naming each
    # switch (the idle policy's five plus the daemon's one plus the
    # launcher's one plus the clipboard slot's three plus the capture
    # slot's four plus this slot's six plus the audio slot's two plus
    # the night light's one plus the theme's seven plus the agent's
    # one plus the keyring's two: the profile is on in this
    # evaluation)...
    (
      assert builtins.length (failing hmApps.config) == 33;
      true
    )
    (
      assert lib.any (m: lib.hasInfix "apps.terminal.package is null" m) (failing hmApps.config);
      true
    )
    (
      assert lib.any (m: lib.hasInfix "apps.network.cliPackage is null" m) (failing hmApps.config);
      true
    )
    (
      assert lib.any (m: lib.hasInfix "apps.network.menuPackage is null" m) (failing hmApps.config);
      true
    )
    (
      assert lib.any (m: lib.hasInfix "apps.bluetooth.cliPackage is null" m) (failing hmApps.config);
      true
    )
    (
      assert lib.any (m: lib.hasInfix "apps.bluetooth.menuPackage is null" m) (failing hmApps.config);
      true
    )
    (
      assert lib.any (m: lib.hasInfix "automount.package is null" m) (failing hmApps.config);
      true
    )
    # Standalone (no profile): just the slots' own six.
    (
      assert builtins.length (failing hmAppsStandalone.config) == 6;
      true
    )
    # NixOS: the same nulls (no tools installed for the slots)...
    (
      assert osApps.config.programs.scoot.desktop.apps.terminal.package == null;
      true
    )
    (
      assert osApps.config.programs.scoot.desktop.apps.network.cliPackage == null;
      true
    )
    (
      assert osApps.config.programs.scoot.desktop.apps.bluetooth.cliPackage == null;
      true
    )
    (
      assert osApps.config.programs.scoot.desktop.automount.package == null;
      true
    )
    # ...refused loudly there too.
    (
      assert builtins.length (failing osApps.config) == 27;
      true
    )
  ];

  # --- notification daemon off Linux (fail `nix flake check` at eval) ---
  #
  # The notification daemon is Linux-only: off Linux its package
  # defaults to null, which
  # the daemon's own assertion refuses loudly instead of installing
  # nothing silently. Empty off Linux (the Linux check above is where
  # the daemon is pinned).
  _darwinNotifPins = lib.optionals (!isLinux) [
    # Home-manager: null, and the daemon's assertion refusing loudly
    # (the idle policy's five plus the daemon's one plus the launcher's
    # one plus the clipboard slot's three plus the capture slot's
    # four plus the audio slot's two plus the night light's one plus
    # the theme's seven plus the agent's one plus the keyring's two plus the apps slots' six (the terminal's one, each picker's two, the automounter's one):
    # the profile is on in this evaluation, so its slot is open).
    (
      assert hmNotif.config.programs.scoot.desktop.notifications.package == null;
      true
    )
    (
      assert builtins.length (failing hmNotif.config) == 33;
      true
    )
    (
      assert lib.any (m: lib.hasInfix "notifications.package is null" m) (failing hmNotif.config);
      true
    )
    # NixOS: the same null (no daemon installed)...
    (
      assert osNotif.config.programs.scoot.desktop.notifications.package == null;
      true
    )
    # ...refused loudly there too (the idle policy's five plus the
    # daemon's one plus the launcher's one plus the clipboard slot's
    # three plus the capture slot's five -- gtk beside wlr -- plus the
    # audio slot's two plus the night light's one plus the
    # agent's one plus the keyring's two plus the apps slots' six (the terminal's one, each picker's two, the automounter's one): the profile is on in this
    # evaluation, so its slot is open).
    (
      assert builtins.length (failing osNotif.config) == 27;
      true
    )
    (
      assert lib.any (m: lib.hasInfix "notifications.package is null" m) (failing osNotif.config);
      true
    )
    # ...while the bar feed stays unwritten (no daemon, no bell or
    # toggle).
    (
      assert
        (hmDeskBarNotif.config.programs.scootbar.settings.bell or { }) == { }
        && (hmDeskBarNotif.config.programs.scootbar.settings.push or { }) == { };
      true
    )
    # ...and the default degrades the same way against raw nixpkgs
    # (no daemon build off Linux: null, refused loudly).
    (
      assert hmNotifNoOverlay.config.programs.scoot.desktop.notifications.daemon == "scootnotify";
      true
    )
    (
      assert hmNotifNoOverlay.config.programs.scoot.desktop.notifications.package == null;
      true
    )
    (
      assert lib.any (m: lib.hasInfix "notifications.package is null" m) (
        failing hmNotifNoOverlay.config
      );
      true
    )
  ];

  # --- night light (`programs.scoot.desktop.nightlight`) pins (fail
  # `nix flake check` at eval) ---
  #
  # Linux only: the unit names absolute store paths here (off Linux the
  # tool is null, refused loudly -- pinned in
  # `_darwinNightlightPins`). The profile turns the slot on; the manual
  # schedule needs neither location nor network, and the gammastep
  # daemon covers location-based sunrise/sunset.
  _nightlightPins = lib.optionals isLinux [
    # Home-manager: the whole slot on with the profile (the tool on
    # PATH, the user unit bound to the session scope)...
    (
      assert allAssertionsHold hmNight.config;
      true
    )
    (
      assert hmNight.config.programs.scoot.desktop.nightlight.enable;
      true
    )
    (
      assert hmNight.config.programs.scoot.desktop.nightlight.daemon == "wlsunset";
      true
    )
    (
      assert hmNight.config.programs.scoot.desktop.nightlight.package.drvPath == pkgs.wlsunset.drvPath;
      true
    )
    (
      assert lib.any (p: (p.pname or "") == "wlsunset") hmNight.config.home.packages;
      true
    )
    (
      assert
        hmNight.config.systemd.user.services.scoot-nightlight.Install.WantedBy
        == [ "scoot-session.target" ];
      true
    )
    (
      assert
        hmNight.config.systemd.user.services.scoot-nightlight.Unit.PartOf == [ "scoot-session.target" ];
      true
    )
    (
      assert
        hmNight.config.systemd.user.services.scoot-nightlight.Unit.After == [ "scoot-session.target" ];
      true
    )
    # ...warming to the look's own night temperature (linen keeps
    # most blue at 4200)...
    (
      assert hmNight.config.programs.scoot.desktop.nightlight.nightTemp == 4200;
      true
    )
    # ...and afterglow warming to its own 3600...
    (
      assert
        (evalHome {
          enable = true;
          desktop.enable = true;
          look = "afterglow";
        }).config.programs.scoot.desktop.nightlight.nightTemp == 3600;
      true
    )
    # A retired look still evaluates: the declared default and a `looks`
    # entry become the look that replaced it (with a warning), so an
    # upgrade never fails evaluation over a name. Every look built on an
    # agent-generated wallpaper goes to afterglow, the default...
    (
      assert lib.all (
        name:
        (evalHome {
          enable = true;
          desktop.enable = true;
          look = name;
        }).config.programs.scoot.look == "afterglow"
      ) retiredGenerated;
      true
    )
    (
      assert lib.all (
        name:
        (evalNixos {
          enable = true;
          package = fakePkg;
          desktop.enable = true;
          look = name;
        }).config.environment.etc."scoot/look-default".text == "afterglow"
      ) retiredGenerated;
      true
    )
    # ...as do the older names that had pointed at them...
    (
      assert
        (evalHome {
          enable = true;
          desktop.enable = true;
          look = "vinyl-sunset";
        }).config.programs.scoot.look == "afterglow";
      true
    )
    (
      assert
        (evalHome {
          enable = true;
          desktop.enable = true;
          looks = [
            "sumi"
            "linen"
          ];
          look = "sumi";
        }).config.programs.scoot.looks == [
          "afterglow"
          "linen"
        ];
      true
    )
    (
      assert
        (evalHome {
          enable = true;
          desktop.enable = true;
          look = "ginger-night";
        }).config.xdg.configFile."scoot/look-default".text == "afterglow";
      true
    )
    # ...the greeter's look migrates the same way...
    (
      assert
        (evalNixosRegreet {
          enable = true;
          package = fakePkg;
          desktop.enable = true;
          look = "afterglow";
          greeter.enable = true;
          greeter.look = "nocturne";
        } greeterUser).config.programs.scoot.greeter.look == "afterglow";
      true
    )
    # ...the Stylix base migrates the same way, and keeps a declared
    # source's name...
    (
      assert
        (evalHome {
          enable = true;
          desktop.enable = true;
          stylix.extends = "graphite";
        }).config.programs.scoot.stylix.extends == "afterglow";
      true
    )
    (
      assert
        (evalHome {
          enable = true;
          desktop.enable = true;
          looks = [
            ./test-look-retired/hearth
            "afterglow"
          ];
          stylix.extends = "hearth";
        }).config.programs.scoot.stylix.extends == "hearth";
      true
    )
    # ...and a source directory named like a retired look keeps its name.
    (
      assert
        (evalHome {
          enable = true;
          desktop.enable = true;
          looks = [
            ./test-look-retired/hearth
            "afterglow"
          ];
          look = "hearth";
        }).config.programs.scoot.look == "hearth";
      true
    )
    # ...a user value winning per key over the look's...
    (
      assert hmNightUserWins.config.programs.scoot.desktop.nightlight.nightTemp == 3000;
      true
    )
    (
      assert allAssertionsHold hmNightUserWins.config;
      true
    )
    # ...opted out of look theming (the plain 3500 stands while the
    # rest follows the look)...
    (
      assert hmNightTargetOff.config.programs.scoot.desktop.nightlight.nightTemp == 3500;
      true
    )
    (
      assert allAssertionsHold hmNightTargetOff.config;
      true
    )
    # ...and without a look the plain default stands.
    (
      assert hmNightNoLook.config.programs.scoot.desktop.nightlight.nightTemp == 3500;
      true
    )
    (
      assert allAssertionsHold hmNightNoLook.config;
      true
    )
    # The unit runs the wrapper, which reads the night temperature from
    # the live look at start (day 6500 baked, the look's 4200 on linen
    # as the fallback, 07:00/19:00 over 15 min, gamma neutral -- the flags
    # themselves pinned by content below)...
    (
      assert lib.hasInfix "scoot-nightlight-run"
        hmNight.config.systemd.user.services.scoot-nightlight.Service.ExecStart;
      true
    )
    # ...location mode instead with the pair set (the wrapper, again;
    # the manual times and the duration unread: the sun computes the
    # boundaries)...
    (
      assert allAssertionsHold hmNightLocated.config;
      true
    )
    (
      assert lib.hasInfix "scoot-nightlight-run"
        hmNightLocated.config.systemd.user.services.scoot-nightlight.Service.ExecStart;
      true
    )
    (
      assert
        !(lib.hasInfix "-S" hmNightLocated.config.systemd.user.services.scoot-nightlight.Service.ExecStart);
      true
    )
    # ...and the gammastep daemon in its own spelling (the wrapper again;
    # Wayland method, day:night, location, per-channel gamma pinned by
    # content below).
    (
      assert allAssertionsHold hmNightGamma.config;
      true
    )
    (
      assert
        hmNightGamma.config.programs.scoot.desktop.nightlight.package.drvPath == pkgs.gammastep.drvPath;
      true
    )
    (
      assert lib.hasInfix "scoot-nightlight-run"
        hmNightGamma.config.systemd.user.services.scoot-nightlight.Service.ExecStart;
      true
    )
    # ...the slot off: no tool, no unit (the profile's own stay)...
    (
      assert allAssertionsHold hmNightOff.config;
      true
    )
    (
      assert !(hmNightOff.config.systemd.user.services ? scoot-nightlight);
      true
    )
    (
      assert !(lib.any (p: (p.pname or "") == "wlsunset") hmNightOff.config.home.packages);
      true
    )
    # ...standalone (no profile): the tool and the unit, unthemed, with
    # the session scope installed for it...
    (
      assert allAssertionsHold hmNightStandalone.config;
      true
    )
    (
      assert hmNightStandalone.config.systemd.user.services ? scoot-nightlight;
      true
    )
    (
      assert hmNightStandalone.config.xdg.configFile ? "systemd/user/scoot-session.target";
      true
    )
    # Refusals, each naming its switch: no tool to run...
    (
      assert builtins.length (failing hmNightNoPkg.config) == 1;
      true
    )
    (
      assert lib.hasInfix "nightlight.package is null" (builtins.head (failing hmNightNoPkg.config));
      true
    )
    # ...a day outside 1000..10000, a night outside it, and a night
    # bluer than the day...
    (
      assert builtins.length (failing hmNightBadDay.config) == 1;
      true
    )
    (
      assert lib.hasInfix "nightlight.dayTemp" (builtins.head (failing hmNightBadDay.config));
      true
    )
    (
      assert builtins.length (failing hmNightBadNight.config) == 1;
      true
    )
    (
      assert lib.hasInfix "nightlight.nightTemp" (builtins.head (failing hmNightBadNight.config));
      true
    )
    (
      assert builtins.length (failing hmNightNightAboveDay.config) == 1;
      true
    )
    (
      assert lib.hasInfix "warmer" (builtins.head (failing hmNightNightAboveDay.config));
      true
    )
    (
      assert builtins.length (failing hmNightEqualTemps.config) == 1;
      assert lib.hasInfix "not below dayTemp" (builtins.head (failing hmNightEqualTemps.config));
      true
    )
    # ...a sunrise/sunset outside 24-hour `HH:MM`...
    (
      assert builtins.length (failing hmNightBadRise.config) == 1;
      true
    )
    (
      assert lib.hasInfix "nightlight.sunrise" (builtins.head (failing hmNightBadRise.config));
      true
    )
    (
      assert builtins.length (failing hmNightBadSet.config) == 1;
      true
    )
    (
      assert lib.hasInfix "nightlight.sunset" (builtins.head (failing hmNightBadSet.config));
      true
    )
    # ...a transition outside 0..7200, and a multiplier outside
    # 0.1..10...
    (
      assert builtins.length (failing hmNightBadDuration.config) == 1;
      true
    )
    (
      assert lib.hasInfix "nightlight.duration" (builtins.head (failing hmNightBadDuration.config));
      true
    )
    (
      assert builtins.length (failing hmNightBadGamma.config) == 1;
      true
    )
    (
      assert lib.hasInfix "nightlight.gamma" (builtins.head (failing hmNightBadGamma.config));
      true
    )
    # ...a latitude outside its degrees, and one coordinate without
    # the other...
    (
      assert builtins.length (failing hmNightBadLat.config) == 1;
      true
    )
    (
      assert lib.hasInfix "nightlight.latitude" (builtins.head (failing hmNightBadLat.config));
      true
    )
    (
      assert builtins.length (failing hmNightHalfLoc.config) == 1;
      true
    )
    (
      assert lib.hasInfix "only one of" (builtins.head (failing hmNightHalfLoc.config));
      true
    )
    # ...gammastep with nowhere to stand...
    (
      assert builtins.length (failing hmNightGammaNoLoc.config) == 1;
      true
    )
    (
      assert lib.hasInfix "is \"gammastep\" with" (builtins.head (failing hmNightGammaNoLoc.config));
      true
    )
    # ...and an unknown daemon, an enum type error (verified by hand
    # to name the two valid values).
    (
      assert !hmNightDaemonBogus.success;
      true
    )
    # NixOS: the profile installs the tool system-wide, still additive
    # (no default session)...
    (
      assert allAssertionsHold osNight.config;
      true
    )
    (
      assert osNight.config.programs.scoot.desktop.nightlight.enable;
      true
    )
    (
      assert osNight.config.programs.scoot.desktop.nightlight.package.drvPath == pkgs.wlsunset.drvPath;
      true
    )
    (
      assert lib.any (p: (p.pname or "") == "wlsunset") osNight.config.environment.systemPackages;
      true
    )
    # ...the slot off: the profile's own packages only...
    (
      assert allAssertionsHold osNightOff.config;
      true
    )
    (
      assert !(lib.any (p: (p.pname or "") == "wlsunset") osNightOff.config.environment.systemPackages);
      true
    )
    # ...standalone (no profile): the tool without the session entry...
    (
      assert allAssertionsHold osNightStandalone.config;
      true
    )
    (
      assert builtins.length osNightStandalone.config.services.displayManager.sessionPackages == 0;
      true
    )
    (
      assert lib.any (
        p: (p.pname or "") == "wlsunset"
      ) osNightStandalone.config.environment.systemPackages;
      true
    )
    # ...and the refusal names the switch on this side as well.
    (
      assert builtins.length (failing osNightNoPkg.config) == 1;
      true
    )
    (
      assert lib.hasInfix "nightlight.package is null" (builtins.head (failing osNightNoPkg.config));
      true
    )
  ];

  # --- input method (`programs.scoot.desktop.inputMethod`) ---
  #
  # Linux only: the engine, its unit, the toolkit variables and the
  # look's candidate theme. (Off Linux the tool is null -- pinned in
  # `_darwinInputMethodPins`.)
  _inputMethodPins = lib.optionals isLinux [
    # Home-manager standalone: the slot on (the engine on PATH, fcitx5
    # by default -- off by default, and the profile leaves it off, so
    # this is also the shape `desktop.enable` alone never takes), its
    # unit bound to the session scope...
    (
      assert allAssertionsHold hmInputMethod.config;
      true
    )
    (
      assert hmInputMethod.config.programs.scoot.desktop.inputMethod.enable;
      true
    )
    (
      assert hmInputMethod.config.programs.scoot.desktop.inputMethod.daemon == "fcitx5";
      true
    )
    (
      assert
        hmInputMethod.config.programs.scoot.desktop.inputMethod.package.drvPath == pkgs.fcitx5.drvPath;
      true
    )
    (
      assert lib.any (p: (p.pname or "") == "fcitx5") hmInputMethod.config.home.packages;
      true
    )
    (
      assert
        hmInputMethod.config.systemd.user.services.scoot-input-method.Install.WantedBy
        == [ "scoot-session.target" ];
      true
    )
    (
      assert
        hmInputMethod.config.systemd.user.services.scoot-input-method.Unit.PartOf
        == [ "scoot-session.target" ];
      true
    )
    (
      assert
        hmInputMethod.config.systemd.user.services.scoot-input-method.Unit.After
        == [ "scoot-session.target" ];
      true
    )
    # ...running the engine itself, not a wrapper (nothing periodic
    # lives here: the engine wakes on protocol events and D-Bus calls
    # only -- a polling wrapper would show in this line)...
    (
      assert
        hmInputMethod.config.systemd.user.services.scoot-input-method.Service.ExecStart
        == "${pkgs.fcitx5}/bin/fcitx5";
      true
    )
    # ...retried like the bar's unit, and gated on the display the
    # way the notification daemon's unit is...
    (
      assert
        hmInputMethod.config.systemd.user.services.scoot-input-method.Service.Restart == "on-failure";
      true
    )
    (
      assert lib.hasInfix "WAYLAND_DISPLAY"
        hmInputMethod.config.systemd.user.services.scoot-input-method.Service.ExecCondition;
      true
    )
    # ...with the session scope installed for it...
    (
      assert hmInputMethod.config.xdg.configFile ? "systemd/user/scoot-session.target";
      true
    )
    # ...the toolkit variables only where a toolkit still needs them
    # (XMODIFIERS for XWayland, the Qt pair for Qt5 and older/newer
    # Qt6; GTK_IM_MODULE stays unset so GTK3/4 take their native
    # text-input path)...
    (
      assert hmInputMethod.config.home.sessionVariables.XMODIFIERS == "@im=fcitx";
      true
    )
    (
      assert hmInputMethod.config.home.sessionVariables.QT_IM_MODULE == "fcitx";
      true
    )
    (
      assert hmInputMethod.config.home.sessionVariables.QT_IM_MODULES == "wayland;fcitx";
      true
    )
    (
      assert hmInputMethod.config.systemd.user.sessionVariables.XMODIFIERS == "@im=fcitx";
      true
    )
    (
      assert hmInputMethod.config.systemd.user.sessionVariables.QT_IM_MODULE == "fcitx";
      true
    )
    (
      assert hmInputMethod.config.systemd.user.sessionVariables.QT_IM_MODULES == "wayland;fcitx";
      true
    )
    (
      assert !(hmInputMethod.config.home.sessionVariables ? GTK_IM_MODULE);
      true
    )
    (
      assert !(hmInputMethod.config.systemd.user.sessionVariables ? GTK_IM_MODULE);
      true
    )
    # ...and unthemed without a look (no theme files: fcitx5's own
    # theme stands).
    (
      assert !(hmInputMethod.config.xdg.dataFile ? "fcitx5/themes/scoot-look/theme.conf");
      true
    )
    (
      assert !(hmInputMethod.config.xdg.configFile ? "fcitx5/conf/classicui.conf");
      true
    )
    # With the profile and a look, explicitly on beside them: the
    # engine runs, and the candidate window wears the look...
    (
      assert allAssertionsHold hmInputMethodThemed.config;
      true
    )
    (
      assert hmInputMethodThemed.config.programs.scoot.desktop.inputMethod.enable;
      true
    )
    (
      assert hmInputMethodThemed.config.xdg.dataFile ? "fcitx5/themes/scoot-look/theme.conf";
      true
    )
    (
      assert hmInputMethodThemed.config.xdg.configFile ? "fcitx5/conf/classicui.conf";
      true
    )
    # ...in the look's own roles (linen: violet ink on cloud white, the
    # violet accent selecting, its ring on the border -- pinned by
    # content in the check script below, not here: reading a
    # derivation output at eval builds it, which breaks evaluating
    # this system's checks from another platform (gh #486's
    # FlakeHub gate), so file bytes are asserted at build time
    # instead).
    # ...opted out of candidate theming: the engine runs unthemed
    # (both files gone, the unit staying)...
    (
      assert allAssertionsHold hmInputMethodTargetOff.config;
      true
    )
    (
      assert hmInputMethodTargetOff.config.systemd.user.services ? scoot-input-method;
      true
    )
    (
      assert !(hmInputMethodTargetOff.config.xdg.dataFile ? "fcitx5/themes/scoot-look/theme.conf");
      true
    )
    (
      assert !(hmInputMethodTargetOff.config.xdg.configFile ? "fcitx5/conf/classicui.conf");
      true
    )
    # ...with an addon beside the core: both on PATH...
    (
      assert allAssertionsHold hmInputMethodAddons.config;
      true
    )
    (
      assert lib.elem fakeImAddon hmInputMethodAddons.config.home.packages;
      true
    )
    # NixOS: the engine (and the addon) system-wide when on...
    (
      assert allAssertionsHold osInputMethod.config;
      true
    )
    (
      assert lib.any (p: (p.pname or "") == "fcitx5") osInputMethod.config.environment.systemPackages;
      true
    )
    (
      assert lib.elem fakeImAddon osInputMethod.config.environment.systemPackages;
      true
    )
    # ...nothing without the slot (the profile alone installs no
    # engine)...
    (
      assert allAssertionsHold osInputMethodOff.config;
      true
    )
    (
      assert
        !(lib.any (p: (p.pname or "") == "fcitx5") osInputMethodOff.config.environment.systemPackages);
      true
    )
    # ...standalone (no profile): the engine without the session entry...
    (
      assert allAssertionsHold osInputMethodStandalone.config;
      true
    )
    (
      assert builtins.length osInputMethodStandalone.config.services.displayManager.sessionPackages == 0;
      true
    )
    (
      assert lib.any (
        p: (p.pname or "") == "fcitx5"
      ) osInputMethodStandalone.config.environment.systemPackages;
      true
    )
    # ...and the refusal names the switch on this side as well.
    (
      assert builtins.length (failing osInputMethodNoPkg.config) == 1;
      true
    )
    (
      assert lib.hasInfix "inputMethod.package is null" (
        builtins.head (failing osInputMethodNoPkg.config)
      );
      true
    )
    # Home-manager refusal: no engine beside `enable`...
    (
      assert builtins.length (failing hmInputMethodNoPkg.config) == 1;
      true
    )
    (
      assert lib.hasInfix "inputMethod.package is null" (
        builtins.head (failing hmInputMethodNoPkg.config)
      );
      true
    )
    # ...and an unknown engine fails at the option type.
    (
      assert !hmInputMethodDaemonBogus.success;
      true
    )
  ];

  # --- look-link seed (activation, `nix/modules/look-leaves-seed.nix`) ---
  #
  # With a declared look and a binary the seed runs once (the declared
  # default, from the flake's own looks); without a look it runs
  # nothing. The seed only fires when no choice is recorded yet, so it
  # never overrides a live choice.
  _seedPins = lib.optionals isLinux [
    (
      assert allAssertionsHold hmSeed.config;
      true
    )
    (
      assert hmSeed.config.home.activation ? scootLookSeed;
      true
    )
    (
      assert !(hmSeedNoLook.config.home.activation ? scootLookSeed);
      true
    )
  ];

  # --- night light off Linux (fail `nix flake check` at eval) ---
  #
  # The tool is Linux-only like the idle policy's: off Linux its
  # package defaults to null, which the slot's own assertion refuses
  # loudly instead of installing nothing silently. The schedule values
  # are plain data, so they still land. (The Linux check above is where
  # the slot is pinned.)
  _darwinNightlightPins = lib.optionals (!isLinux) [
    # Home-manager: null, the daemon following it (wlsunset without a
    # package to name)...
    (
      assert hmNight.config.programs.scoot.desktop.nightlight.package == null;
      true
    )
    # ...refused loudly beside the profile's other twenty-five (the idle
    # policy's five, the daemon's one, the launcher's one, the
    # clipboard slot's three, the capture slot's four, the audio
    # slot's two, the night light's one, the theme's seven, the
    # agent's one, the keyring's two, the apps slots' six (the terminal's one, each picker's two, the automounter's one)).
    (
      assert builtins.length (failing hmNight.config) == 33;
      true
    )
    (
      assert lib.any (m: lib.hasInfix "nightlight.package is null" m) (failing hmNight.config);
      true
    )
    # NixOS: the same null (no tool installed)...
    (
      assert osNight.config.programs.scoot.desktop.nightlight.package == null;
      true
    )
    # ...refused loudly there too (the idle policy's five plus the
    # daemon's one plus the launcher's one plus the clipboard slot's
    # three plus the capture slot's five -- gtk beside wlr -- plus the
    # audio slot's two plus the night light's one plus the agent's
    # one plus the keyring's two plus the apps slots' six (the terminal's one, each picker's two, the automounter's one)).
    (
      assert builtins.length (failing osNight.config) == 27;
      true
    )
  ];

  # --- input method off Linux (fail `nix flake check` at eval) ---
  #
  # The tool is Linux-only like the idle policy's: off Linux its
  # package defaults to null, which the slot's own assertion refuses
  # loudly instead of installing nothing silently. The engine choice
  # is plain data, so it still lands. (The Linux check above is where
  # the slot is pinned.)
  _darwinInputMethodPins = lib.optionals (!isLinux) [
    # Home-manager: null, refused loudly beside `enable`...
    (
      assert hmInputMethod.config.programs.scoot.desktop.inputMethod.package == null;
      true
    )
    (
      assert hmInputMethod.config.programs.scoot.desktop.inputMethod.daemon == "fcitx5";
      true
    )
    (
      assert builtins.length (failing hmInputMethod.config) == 1;
      true
    )
    (
      assert lib.any (m: lib.hasInfix "inputMethod.package is null" m) (failing hmInputMethod.config);
      true
    )
    # NixOS: the same null (nothing installed)...
    (
      assert osInputMethod.config.programs.scoot.desktop.inputMethod.package == null;
      true
    )
    # ...refused loudly there too.
    (
      assert builtins.length (failing osInputMethod.config) == 1;
      true
    )
  ];

  # An evaluation refused for a newline in the lock command, by name.
  refusesNewline =
    eval:
    let
      messages = failing eval.config;
    in
    builtins.length messages == 1
    && lib.hasInfix "idle.lock.command" (builtins.head messages)
    && lib.hasInfix "newline" (builtins.head messages);

  # The lock key and the bar's Lock row never do nothing in silence: with
  # no listener for logind's Lock and the command left at its default, the
  # key is scoot's own `lock` (which locks, or logs why it cannot) and the
  # menu has no Lock row. A command that was set always runs from the key;
  # a `loginctl lock-session` nothing answers says so first.
  _lockKeyPins = lib.optionals isLinux (
    lib.concatMap (
      case:
      let
        policy = case.idle != false;
        lockOn = if case.lock == null then policy else case.lock;
        # Refused by name: pinned in `_idleSwitchPins`.
        refused = lockOn && !policy;
        command = if case.command == null then defaultLockCommand else case.command;
        config = {
          enable = true;
          package = fakePkg;
          desktop.enable = true;
          desktop.idle =
            idleSwitches (case // { inhibit = null; })
            // lib.optionalAttrs (case.lock != null || case.command != null) {
              lock =
                lib.optionalAttrs (case.lock != null) { enable = case.lock; }
                // lib.optionalAttrs (case.command != null) {
                  command = if case.weak then lib.mkDefault case.command else case.command;
                };
            };
        };
        home = evalHomeDesktop config { package = fakeBar; };
        nixos = evalNixos config;
        key = home.config.programs.scoot.settings.binds."super+escape";
        row = home.config.programs.scootbar.settings.power.lock-command or null;
        name = side: "lock key, ${side}, ${builtins.toJSON case}";
      in
      [
        (
          assert lib.assertMsg (allAssertionsHold home.config == !refused) (name "home accepted");
          assert lib.assertMsg (allAssertionsHold nixos.config == !refused) (name "nixos accepted");
          true
        )
        (
          assert lib.assertMsg (
            refused
            ||
              key == (
                if lockOn then
                  lockBind command
                else if case.command == null then
                  "lock"
                else if case.command == "my-locker --now" then
                  lockBind command
                else
                  lockBindUnanswered command
              )
          ) "${name "home"}: ${key}";
          true
        )
        (
          assert lib.assertMsg (
            refused
            ||
              row == (
                if lockOn then
                  [
                    pkgs.runtimeShell
                    "-c"
                    command
                  ]
                else
                  null
              )
          ) "${name "menu"}: ${builtins.toJSON row}";
          true
        )
        # The NixOS side writes no binds at all, so a profile set up only
        # there leaves the key to scoot's own `lock` in every case.
        (
          assert lib.assertMsg (!(nixos.options.programs.scoot ? settings)) (name "nixos");
          true
        )
      ]
    ) (lib.filter (case: case.command != null || !case.weak) lockKeyCases)
    ++ [
      # The option's example, copied into the default setup, locks through
      # the profile's locker from the key, the menu and the timeout: each
      # asks logind, and the locker's `lock` line answers. The refusals
      # suggest the same command, on both sides.
      (
        assert lockExample == "loginctl lock-session";
        assert osIdle.options.programs.scoot.desktop.idle.lock.command.example == lockExample;
        assert allAssertionsHold hmLockExample.config;
        assert hmLockExample.config.programs.scoot.settings.binds."super+escape" == lockBind lockExample;
        assert
          hmLockExample.config.programs.scootbar.settings.power.lock-command == [
            pkgs.runtimeShell
            "-c"
            lockExample
          ];
        true
      )
      (
        assert
          let
            lines = lib.splitString "\n" hmLockExample.config.xdg.configFile."swayidle/config".source.text;
          in
          lib.elem "timeout 240 '${lockExample}'" lines
          && lib.any (line: lib.hasPrefix "lock '" line && lib.hasSuffix "/bin/scoot-locker'" line) lines;
        true
      )
      (
        assert lib.all (eval: lib.hasInfix "`${lockExample}`" (builtins.head (failing eval.config))) [
          hmLockCmdEmpty
          osLockCmdEmpty
        ];
        true
      )
      (
        assert !(hmLockOffNoBind.config.programs.scoot.settings.binds ? "super+escape");
        true
      )
      (
        assert hmLockOffOwnBind.config.programs.scoot.settings.binds."super+escape" == "spawn my-locker";
        true
      )
      (
        assert
          map
            (
              daemon:
              let
                eval = hmLockOffLocker daemon;
              in
              assert allAssertionsHold eval.config;
              assert eval.config.programs.scoot.settings.binds."super+escape" == "lock";
              eval.config.programs.scoot.settings.lock.command
            )
            [
              "scootlock"
              "swaylock-effects"
              "swaylock"
            ] == [
            (lib.getExe fakeLockScoot)
            (lib.getExe pkgs.swaylock-effects)
            (lib.getExe pkgs.swaylock)
          ];
        true
      )
    ]
  );

  # `idle.enable = false` alone turns the whole policy off; an inner
  # switch set by hand keeps its value, and is refused by name when it is
  # on without the policy.
  _idleSwitchPins = lib.optionals isLinux (
    lib.concatMap (
      case:
      let
        policy = case.idle != false;
        follows = switch: if switch == null then policy else switch;
        lockOn = follows case.lock;
        inhibitOn = follows case.inhibit;
        refused =
          lib.optional (lockOn && !policy) "idle.lock.enable needs"
          ++ lib.optional (inhibitOn && !policy) "idle.mediaInhibit.enable needs";
        config = {
          enable = true;
          package = fakePkg;
          desktop.enable = true;
          desktop.idle = idleSwitches case;
        };
        check =
          side: eval:
          let
            idle = eval.config.programs.scoot.desktop.idle;
            messages = failing eval.config;
          in
          lib.assertMsg (
            idle.enable == policy
            && idle.lock.enable == lockOn
            && idle.mediaInhibit.enable == inhibitOn
            && builtins.length messages == builtins.length refused
            && lib.all (want: lib.any (lib.hasInfix want) messages) refused
          ) "idle switches, ${side}, ${builtins.toJSON case}: ${builtins.toJSON messages}";
        home = evalHome config;
        units = home.config.systemd.user.services;
      in
      [
        (
          assert check "home" home;
          true
        )
        (
          assert check "nixos" (evalNixos config);
          true
        )
        # What runs, wherever the configuration is accepted.
        (
          assert
            refused != [ ]
            ||
              (units ? scoot-idle) == policy
              && (units ? scoot-audio-inhibit) == inhibitOn
              && (home.config.xdg.configFile ? "swayidle/config") == policy;
          true
        )
      ]
    ) idleSwitchCases
  );

  # --- shared keymap (fail `nix flake check` at eval) ---
  #
  # Linux only: the actions name absolute store paths here (the bare
  # fallbacks are pinned in `_darwinKeysPins`). Every default bind is
  # pinned by combo and action below; an override and a removal prove
  # the two user paths.
  _keysPins = lib.optionals isLinux [
    # Home-manager: the profile turns the keymap on...
    (
      assert allAssertionsHold hmKeys.config;
      true
    )
    (
      assert hmKeys.config.programs.scoot.desktop.keys.enable;
      true
    )
    # ...rendering exactly the twenty-three binds beside the profile
    # (the twelve keymap-owned binds plus the three notification
    # binds, the clipboard picker, the two launcher binds, the two
    # apps pickers and the three capture binds -- the daemon, the
    # clipboard slot, the launcher slot, the apps pickers and the
    # capture slot are on with the profile, so their slots are open;
    # every other future slot is off: its binds stay out; the volume,
    # brightness and mic-mute binds run through the audio slot's
    # scripts, which is on with the profile too)...
    (
      assert
        hmKeys.config.programs.scoot.settings.binds == {
          "XF86MonBrightnessUp" = {
            action = "spawn ${slotScriptBin hmKeys "scoot-brightness"} up";
            repeat = true;
            allow_when_locked = true;
          };
          "XF86MonBrightnessDown" = {
            action = "spawn ${slotScriptBin hmKeys "scoot-brightness"} down";
            repeat = true;
            allow_when_locked = true;
          };
          "XF86AudioRaiseVolume" = {
            action = "spawn ${slotScriptBin hmKeys "scoot-volume"} sink-up";
            repeat = true;
            allow_when_locked = true;
          };
          "XF86AudioLowerVolume" = {
            action = "spawn ${slotScriptBin hmKeys "scoot-volume"} sink-down";
            repeat = true;
            allow_when_locked = true;
          };
          "XF86AudioMute" = {
            action = "spawn ${slotScriptBin hmKeys "scoot-volume"} sink-mute";
            repeat = true;
            allow_when_locked = true;
          };
          "XF86AudioMicMute" = {
            action = "spawn ${slotScriptBin hmKeys "scoot-volume"} mic-mute";
            repeat = true;
            allow_when_locked = true;
          };
          "XF86AudioPlay" = {
            action = "spawn ${lib.getExe pkgs.playerctl} play-pause";
            repeat = true;
            allow_when_locked = true;
          };
          "XF86AudioPause" = {
            action = "spawn ${lib.getExe pkgs.playerctl} pause";
            repeat = true;
            allow_when_locked = true;
          };
          "XF86AudioStop" = {
            action = "spawn ${lib.getExe pkgs.playerctl} stop";
            repeat = true;
            allow_when_locked = true;
          };
          "XF86AudioNext" = {
            action = "spawn ${lib.getExe pkgs.playerctl} next";
            repeat = true;
            allow_when_locked = true;
          };
          "XF86AudioPrev" = {
            action = "spawn ${lib.getExe pkgs.playerctl} previous";
            repeat = true;
            allow_when_locked = true;
          };
          "super+escape" = lockBind "${lib.getExe' pkgs.systemd "loginctl"} lock-session";
          "super+d" = "spawn ${slotScriptBin hmKeys "scoot-launcher"}";
          "ctrl+alt+space" = "spawn ${slotScriptBin hmKeys "scoot-launcher"} --list-executables-in-path";
          "super+v" = "spawn ${slotScriptBin hmKeys "scoot-clipboard-pick"}";
          "super+n" = "spawn ${fakeNotifyScoot}/bin/scootnotify msg dismiss --all";
          "super+shift+n" = "spawn ${fakeNotifyScoot}/bin/scootnotify msg dnd toggle";
          "super+ctrl+n" = "spawn ${fakeNotifyScoot}/bin/scootnotify msg restore";
          "print" = "spawn ${slotScriptBin hmKeys "scoot-capture-output"}";
          "shift+print" = "spawn ${slotScriptBin hmKeys "scoot-capture-region"}";
          "ctrl+print" = "spawn ${slotScriptBin hmKeys "scoot-capture-clipboard"}";
          "super+w" = "spawn ${slotScriptBin hmKeys "scoot-network-pick"} pick";
          "super+b" = "spawn ${slotScriptBin hmKeys "scoot-bluetooth-pick"} pick";
        };
      true
    )
    # ...beside the profile's and the policy's packages (scoot, the
    # five idle tools, the notification daemon, the clipboard slot's three, the
    # package, the capture slot's four tools, the audio slot's OSD and
    # its four scripts, the displays watcher, the terminal and its
    # `xdg-open` plumbing, both pickers' tools and their scripts, the
    # automounter, the slot scripts, the agent and the
    # secrets client
    # and the keymap's three)...
    (
      assert
        sorted hmKeys.config.home.packages == sorted [
          fakePkg
          # scootbg installs for the catalog's wallpapers even with
          # `look = null` (a manual apply needs it; the layer is gone,
          # the images are not).
          fakeBg
          pkgs.swayidle
          pkgs.brightnessctl
          pkgs.wlopm
          fakeLockScoot
          (slotScriptDrv hmKeys "scoot-locker")
          pkgs.sway-audio-idle-inhibit
          fakeNotifyScoot
          leanClip
          pkgs.wl-clipboard
          fakeLaunchScoot
          fakeLaunchScoot
          (slotScriptDrv hmKeys "scoot-clipboard-pick")
          (slotScriptDrv hmKeys "scoot-launcher")
          pkgs.grim
          pkgs.slurp
          fakeLaunchScoot
          pkgs.wl-clipboard
          (slotScriptDrv hmKeys "scoot-capture-output")
          (slotScriptDrv hmKeys "scoot-capture-region")
          (slotScriptDrv hmKeys "scoot-capture-clipboard")
          pkgs.wob
          (slotScriptDrv hmKeys "scoot-osd")
          (slotScriptDrv hmKeys "scoot-volume")
          (slotScriptDrv hmKeys "scoot-brightness")
          (slotScriptDrv hmKeys "scoot-audio-sink")
          (slotScriptDrv hmKeys "scoot-displays")
          pkgs.wlsunset
          pkgs.polkit_gnome
          pkgs.libsecret
          pkgs.foot
          pkgs.xdg-utils
          pkgs.networkmanager
          fakeLaunchScoot
          (slotScriptDrv hmKeys "scoot-network-pick")
          pkgs.bluez
          fakeLaunchScoot
          (slotScriptDrv hmKeys "scoot-bluetooth-pick")
          defaultUdiskie
          pkgs.brightnessctl
          pkgs.wireplumber
          pkgs.playerctl
        ];
      true
    )
    # ...every other future slot on: all twenty-three binds (the
    # launcher, clipboard and capture binds through the keymap's own
    # scripts, the notification binds through the default daemon's bare
    # names, the pickers through theirs)...
    (
      assert allAssertionsHold hmKeysSlots.config;
      true
    )
    (
      assert builtins.length (builtins.attrNames hmKeysSlots.config.programs.scoot.settings.binds) == 23;
      true
    )
    (
      assert
        hmKeysSlots.config.programs.scoot.settings.binds."super+d"
        == "spawn ${slotScriptBin hmKeysSlots "scoot-launcher"}";
      true
    )
    (
      assert
        hmKeysSlots.config.programs.scoot.settings.binds."ctrl+alt+space"
        == "spawn ${slotScriptBin hmKeysSlots "scoot-launcher"} --list-executables-in-path";
      true
    )
    (
      assert
        hmKeysSlots.config.programs.scoot.settings.binds."super+v"
        == "spawn ${slotScriptBin hmKeysSlots "scoot-clipboard-pick"}";
      true
    )
    (
      assert
        hmKeysSlots.config.programs.scoot.settings.binds."super+n"
        == "spawn ${fakeNotifyScoot}/bin/scootnotify msg dismiss --all";
      true
    )
    (
      assert
        hmKeysSlots.config.programs.scoot.settings.binds."super+shift+n"
        == "spawn ${fakeNotifyScoot}/bin/scootnotify msg dnd toggle";
      true
    )
    (
      assert
        hmKeysSlots.config.programs.scoot.settings.binds."super+ctrl+n"
        == "spawn ${fakeNotifyScoot}/bin/scootnotify msg restore";
      true
    )
    # ...and on the mako escape hatch the same three binds run makoctl
    # by absolute path instead (byte-identical to the pre-flip binds,
    # pinned here so a later change to either side fails loudly)...
    (
      assert allAssertionsHold hmKeysMako.config;
      true
    )
    (
      assert
        hmKeysMako.config.programs.scoot.settings.binds."super+n"
        == "spawn ${leanMako}/bin/makoctl dismiss";
      true
    )
    (
      assert
        hmKeysMako.config.programs.scoot.settings.binds."super+shift+n"
        == "spawn ${leanMako}/bin/makoctl mode -t do-not-disturb";
      true
    )
    (
      assert
        hmKeysMako.config.programs.scoot.settings.binds."super+ctrl+n"
        == "spawn ${leanMako}/bin/makoctl restore";
      true
    )
    # ...and the DND key runs the daemon's own command by absolute
    # path, matching the bell's right-click default (the bell table is
    # empty, so the default is the daemon on PATH; the key names the
    # installed build).
    (
      assert
        hmKeysSlots.config.programs.scoot.settings.binds."super+shift+n"
        == "spawn ${fakeNotifyScoot}/bin/scootnotify msg dnd toggle";
      true
    )
    (
      assert
        hmKeysSlots.config.programs.scoot.settings.binds."print"
        == "spawn ${slotScriptBin hmKeysSlots "scoot-capture-output"}";
      true
    )
    (
      assert
        hmKeysSlots.config.programs.scoot.settings.binds."shift+print"
        == "spawn ${slotScriptBin hmKeysSlots "scoot-capture-region"}";
      true
    )
    (
      assert
        hmKeysSlots.config.programs.scoot.settings.binds."ctrl+print"
        == "spawn ${slotScriptBin hmKeysSlots "scoot-capture-clipboard"}";
      true
    )
    (
      assert
        hmKeysSlots.config.programs.scoot.settings.binds."super+w"
        == "spawn ${slotScriptBin hmKeysSlots "scoot-network-pick"} pick";
      true
    )
    (
      assert
        hmKeysSlots.config.programs.scoot.settings.binds."super+b"
        == "spawn ${slotScriptBin hmKeysSlots "scoot-bluetooth-pick"} pick";
      true
    )
    # ...the six slot scripts installed beside the keymap's tools...
    (
      assert lib.any (p: (p.name or "") == "scoot-clipboard-pick") hmKeysSlots.config.home.packages;
      true
    )
    (
      assert lib.any (p: (p.name or "") == "scoot-network-pick") hmKeysSlots.config.home.packages;
      true
    )
    (
      assert lib.any (p: (p.name or "") == "scoot-bluetooth-pick") hmKeysSlots.config.home.packages;
      true
    )
    (
      assert lib.any (p: (p.name or "") == "scoot-capture-output") hmKeysSlots.config.home.packages;
      true
    )
    (
      assert lib.any (p: (p.name or "") == "scoot-capture-region") hmKeysSlots.config.home.packages;
      true
    )
    (
      assert lib.any (p: (p.name or "") == "scoot-capture-clipboard") hmKeysSlots.config.home.packages;
      true
    )
    # ...and the audio slot's four beside them (the OSD and its three
    # control scripts, on with the profile)...
    (
      assert lib.any (p: (p.name or "") == "scoot-osd") hmKeysSlots.config.home.packages;
      true
    )
    (
      assert lib.any (p: (p.name or "") == "scoot-volume") hmKeysSlots.config.home.packages;
      true
    )
    (
      assert lib.any (p: (p.name or "") == "scoot-brightness") hmKeysSlots.config.home.packages;
      true
    )
    (
      assert lib.any (p: (p.name or "") == "scoot-audio-sink") hmKeysSlots.config.home.packages;
      true
    )
    # ...one bind removed: its combo unbound, the other twenty-one
    # still there (twenty-three with the daemon, the clipboard slot,
    # the launcher slot, the apps pickers and the capture slot on,
    # minus two)...
    (
      assert allAssertionsHold hmKeysOmit.config;
      true
    )
    (
      assert !(hmKeysOmit.config.programs.scoot.settings.binds ? "XF86AudioRaiseVolume");
      true
    )
    (
      assert !(hmKeysOmit.config.programs.scoot.settings.binds ? "super+escape");
      true
    )
    (
      assert builtins.length (builtins.attrNames hmKeysOmit.config.programs.scoot.settings.binds) == 21;
      true
    )
    # ...one bind overridden: the user's own `[binds]` entry wins...
    (
      assert
        hmKeysOverride.config.programs.scoot.settings.binds."XF86AudioRaiseVolume" == "spawn sh -c true";
      true
    )
    (
      assert
        builtins.length (builtins.attrNames hmKeysOverride.config.programs.scoot.settings.binds) == 23;
      true
    )
    # ...a slot bind overridden the same way (the slot's command
    # loses to the user's)...
    (
      assert hmKeysSlotOverride.config.programs.scoot.settings.binds."super+d" == "spawn foot";
      true
    )
    # ...and keys-only (policy and locker off): an empty lock action
    # still fails -- `super+escape` runs it...
    (
      assert builtins.length (failing hmKeysLockCmdEmpty.config) == 1;
      true
    )
    (
      assert lib.hasInfix "idle.lock.command" (builtins.head (failing hmKeysLockCmdEmpty.config));
      true
    )
    # ...the whole keymap off: no `[binds]` from it (no other eval
    # sets binds here, so the table is absent entirely) and none of
    # the keymap's own slot scripts either (those install beside the
    # binds), so the idle policy's five, the notification daemon, the
    # launcher, the
    # clipboard slot's tools, the capture slot's tools, the audio
    # slot's OSD and scripts and the night light's tool beside scoot
    # only...
    (
      assert allAssertionsHold hmKeysOff.config;
      true
    )
    (
      assert !(hmKeysOff.config.programs.scoot.settings ? binds);
      true
    )
    (
      assert
        sorted hmKeysOff.config.home.packages == sorted [
          fakePkg
          # scootbg installs for the catalog's wallpapers even with
          # `look = null` (a manual apply needs it).
          fakeBg
          pkgs.swayidle
          pkgs.brightnessctl
          pkgs.wlopm
          fakeLockScoot
          (slotScriptDrv hmKeysOff "scoot-locker")
          pkgs.sway-audio-idle-inhibit
          fakeNotifyScoot
          fakeLaunchScoot
          leanClip
          pkgs.wl-clipboard
          fakeLaunchScoot
          pkgs.grim
          pkgs.slurp
          fakeLaunchScoot
          pkgs.wl-clipboard
          pkgs.wob
          (slotScriptDrv hmKeysOff "scoot-osd")
          (slotScriptDrv hmKeysOff "scoot-volume")
          (slotScriptDrv hmKeysOff "scoot-brightness")
          (slotScriptDrv hmKeysOff "scoot-audio-sink")
          (slotScriptDrv hmKeysOff "scoot-displays")
          pkgs.wlsunset
          pkgs.polkit_gnome
          pkgs.libsecret
          pkgs.foot
          pkgs.xdg-utils
          pkgs.networkmanager
          fakeLaunchScoot
          (slotScriptDrv hmKeysOff "scoot-network-pick")
          pkgs.bluez
          fakeLaunchScoot
          (slotScriptDrv hmKeysOff "scoot-bluetooth-pick")
          defaultUdiskie
        ];
      true
    )
    # NixOS: the keymap off leaves the profile's other packages
    # only (the five idle tools, the notification daemon, the
    # launcher, the clipboard
    # slot's tools, the capture slot's tools, the audio slot's OSD,
    # the night light's tool, the agent, the daemon and the secrets
    # client beside scoot and scootbg).
    (
      assert allAssertionsHold osKeysOff.config;
      true
    )
    (
      assert
        sorted (withoutCatalog osKeysOff.config.environment.systemPackages) == sorted [
          fakePkg
          fakeBg
          pkgs.swayidle
          pkgs.brightnessctl
          pkgs.wlopm
          fakeLockScoot
          pkgs.sway-audio-idle-inhibit
          fakeNotifyScoot
          fakeLaunchScoot
          leanClip
          pkgs.wl-clipboard
          fakeLaunchScoot
          pkgs.xdg-desktop-portal-wlr
          pkgs.xdg-desktop-portal-gtk
          pkgs.grim
          pkgs.slurp
          fakeLaunchScoot
          pkgs.wob
          pkgs.pipewire
          pkgs.wlsunset
          pkgs.polkit_gnome
          pkgs.gnome-keyring
          pkgs.libsecret
          pkgs.foot
          pkgs.networkmanager
          fakeLaunchScoot
          pkgs.bluez
          fakeLaunchScoot
          defaultUdiskie
        ];
      true
    )
  ];

  # --- idle policy off Linux (fail `nix flake check` at eval) ---
  #
  # The tools above are Linux-only: off Linux each package defaults to
  # null (their attributes exist on Darwin but refuse evaluation when
  # forced, so `or null` alone does not save them), the lock action
  # falls back to its bare form, and the policy's own assertions refuse
  # loudly instead of installing nothing silently. Empty off Linux (the
  # Linux check above is where the policy is pinned).
  _darwinIdlePins = lib.optionals (!isLinux) [
    # Home-manager: every tool null, nothing installed for the policy...
    (
      assert hmIdle.config.programs.scoot.desktop.idle.package == null;
      true
    )
    (
      assert hmIdle.config.programs.scoot.desktop.idle.dimPackage == null;
      true
    )
    (
      assert hmIdle.config.programs.scoot.desktop.idle.offPackage == null;
      true
    )
    (
      assert hmIdle.config.programs.scoot.desktop.idle.mediaInhibit.package == null;
      true
    )
    (
      assert hmIdle.config.programs.scoot.desktop.idle.lock.package == null;
      true
    )
    # ...the lock action in its bare form (no store path: logind is
    # Linux-only)...
    (
      assert hmIdle.config.programs.scoot.desktop.idle.lock.command == "loginctl lock-session";
      true
    )
    # ...and the policy's own assertions refusing loudly, naming the
    # switch (one per null tool: the policy, the dim and screens-off
    # steps, the inhibitor, the locker -- plus the notification
    # daemon's one, the launcher's one, the clipboard slot's three,
    # the capture slot's four, the audio slot's two (the OSD and the
    # sink helper's dump tool), the night light's one, the theme's
    # seven, the agent's one plus the keyring's two plus the apps slots' six (the terminal's one, each picker's two, the automounter's one),
    # on with the profile; order-insensitive: the daemon's module
    # contributes its refusal first).
    (
      assert builtins.length (failing hmIdle.config) == 33;
      true
    )
    (
      assert lib.any (m: lib.hasInfix "idle.package is null" m) (failing hmIdle.config);
      true
    )
    (
      assert lib.any (m: lib.hasInfix "clipboard.managerPackage is null" m) (failing hmIdle.config);
      true
    )
    # NixOS: the same nulls (no tools installed for the policy)...
    (
      assert osIdle.config.programs.scoot.desktop.idle.package == null;
      true
    )
    (
      assert osIdle.config.programs.scoot.desktop.idle.lock.package == null;
      true
    )
    (
      assert osIdle.config.programs.scoot.desktop.idle.lock.command == "loginctl lock-session";
      true
    )
    # ...refused loudly there too (the idle policy's five plus the
    # daemon's one plus the launcher's one plus the clipboard slot's
    # three plus the capture slot's five -- gtk beside wlr -- plus the
    # audio slot's two (the OSD and the sink helper's dump tool) plus
    # the night light's one plus the agent's one plus the keyring's
    # two plus the apps slots' six -- while the docked-lid rule (plain
    # values, no tools) still lands.
    (
      assert builtins.length (failing osIdle.config) == 27;
      true
    )
    (
      assert osIdle.config.services.logind.settings.Login.HandleLidSwitchDocked == "lock";
      true
    )
  ];

  # --- shared keymap off Linux (fail `nix flake check` at eval) ---
  #
  # The keymap's tools are Linux-only like the policy's, but the
  # binds stay benign without them (a missing tool fails quietly at
  # runtime), so off Linux the tools are null, the binds render in
  # their bare form for the Linux box the config deploys to, and --
  # unlike the policy -- the keymap itself refuses nothing (the
  # daemon's null-package refusal beside it is pinned below).
  _darwinKeysPins = lib.optionals (!isLinux) [
    # Home-manager: every keymap tool null, nothing installed for it
    # (scoot itself aside: this eval sets `package`)...
    (
      assert hmKeys.config.programs.scoot.desktop.keys.brightnessPackage == null;
      true
    )
    (
      assert hmKeys.config.programs.scoot.desktop.keys.volumePackage == null;
      true
    )
    (
      assert hmKeys.config.programs.scoot.desktop.keys.mediaPackage == null;
      true
    )
    (
      assert
        sorted hmKeys.config.home.packages == sorted [
          fakePkg
          # scootbg installs for the catalog's wallpapers even with
          # `look = null` (a manual apply needs it; the layer is gone,
          # the images are not).
          fakeBg
          # The notification daemon runs with the profile on every
          # platform in the test set (the stand-in builds anywhere);
          # on real Darwin without the overlay it stays null.
          fakeNotifyScoot
        ];
      true
    )
    # ...the keymap still on with the profile, its binds in bare
    # form (the lock action bare too: logind is Linux-only -- and the
    # notification binds bare as well: the daemon is Linux-only, while
    # its slot is open with the profile -- and the clipboard picker,
    # the launcher binds and the capture binds through their own
    # scripts, whose tools are bare there too while their slots are
    # open with the profile)...
    (
      assert hmKeys.config.programs.scoot.desktop.keys.enable;
      true
    )
    # Twenty-three binds: the fifteen above plus the picker, the two
    # launcher binds, the two apps pickers and the three capture
    # binds, whose store paths are unknowable in the pin (so each is
    # matched by suffix, and the rest byte-equal without them).
    (
      assert
        builtins.removeAttrs hmKeys.config.programs.scoot.settings.binds [
          "super+v"
          "super+d"
          "ctrl+alt+space"
          "print"
          "shift+print"
          "ctrl+print"
          "super+w"
          "super+b"
        ] == {
          "XF86MonBrightnessUp" = {
            action = "spawn brightnessctl -e set +5%";
            repeat = true;
            allow_when_locked = true;
          };
          "XF86MonBrightnessDown" = {
            action = "spawn brightnessctl -e set 5%-";
            repeat = true;
            allow_when_locked = true;
          };
          "XF86AudioRaiseVolume" = {
            action = "spawn wpctl set-volume @DEFAULT_AUDIO_SINK@ 5%+";
            repeat = true;
            allow_when_locked = true;
          };
          "XF86AudioLowerVolume" = {
            action = "spawn wpctl set-volume @DEFAULT_AUDIO_SINK@ 5%-";
            repeat = true;
            allow_when_locked = true;
          };
          "XF86AudioMute" = {
            action = "spawn wpctl set-mute @DEFAULT_AUDIO_SINK@ toggle";
            repeat = true;
            allow_when_locked = true;
          };
          "XF86AudioMicMute" = {
            action = "spawn wpctl set-mute @DEFAULT_AUDIO_SOURCE@ toggle";
            repeat = true;
            allow_when_locked = true;
          };
          "XF86AudioPlay" = {
            action = "spawn playerctl play-pause";
            repeat = true;
            allow_when_locked = true;
          };
          "XF86AudioPause" = {
            action = "spawn playerctl pause";
            repeat = true;
            allow_when_locked = true;
          };
          "XF86AudioStop" = {
            action = "spawn playerctl stop";
            repeat = true;
            allow_when_locked = true;
          };
          "XF86AudioNext" = {
            action = "spawn playerctl next";
            repeat = true;
            allow_when_locked = true;
          };
          "XF86AudioPrev" = {
            action = "spawn playerctl previous";
            repeat = true;
            allow_when_locked = true;
          };
          "super+escape" = lockBind "loginctl lock-session";
          "super+n" = "spawn ${fakeNotifyScoot}/bin/scootnotify msg dismiss --all";
          "super+shift+n" = "spawn ${fakeNotifyScoot}/bin/scootnotify msg dnd toggle";
          "super+ctrl+n" = "spawn ${fakeNotifyScoot}/bin/scootnotify msg restore";
        };
      true
    )
    (
      assert lib.hasSuffix "/bin/scoot-clipboard-pick"
        hmKeys.config.programs.scoot.settings.binds."super+v";
      true
    )
    (
      assert lib.hasSuffix "/bin/scoot-launcher" hmKeys.config.programs.scoot.settings.binds."super+d";
      true
    )
    (
      assert lib.hasSuffix "/bin/scoot-launcher --list-executables-in-path"
        hmKeys.config.programs.scoot.settings.binds."ctrl+alt+space";
      true
    )
    (
      assert lib.hasSuffix "/bin/scoot-capture-output"
        hmKeys.config.programs.scoot.settings.binds."print";
      true
    )
    (
      assert lib.hasSuffix "/bin/scoot-capture-region"
        hmKeys.config.programs.scoot.settings.binds."shift+print";
      true
    )
    (
      assert lib.hasSuffix "/bin/scoot-capture-clipboard"
        hmKeys.config.programs.scoot.settings.binds."ctrl+print";
      true
    )
    (
      assert lib.hasSuffix "/bin/scoot-network-pick pick"
        hmKeys.config.programs.scoot.settings.binds."super+w";
      true
    )
    (
      assert lib.hasSuffix "/bin/scoot-bluetooth-pick pick"
        hmKeys.config.programs.scoot.settings.binds."super+b";
      true
    )
    # ...and the picker, both launcher binds and the three capture
    # binds stay plain strings: never repeat, never allowed while
    # locked (unlike the eleven hardware tables above).
    (
      assert lib.isString hmKeys.config.programs.scoot.settings.binds."super+v";
      true
    )
    (
      assert lib.isString hmKeys.config.programs.scoot.settings.binds."super+d";
      true
    )
    (
      assert lib.isString hmKeys.config.programs.scoot.settings.binds."ctrl+alt+space";
      true
    )
    (
      assert lib.isString hmKeys.config.programs.scoot.settings.binds."print";
      true
    )
    (
      assert lib.isString hmKeys.config.programs.scoot.settings.binds."shift+print";
      true
    )
    (
      assert lib.isString hmKeys.config.programs.scoot.settings.binds."ctrl+print";
      true
    )
    (
      assert builtins.length (builtins.attrNames hmKeys.config.programs.scoot.settings.binds) == 23;
      true
    )
    # ...and the keymap refuses nothing itself: the only failing
    # assertions are the idle policy's five plus the daemon's one plus
    # the launcher's one plus the clipboard slot's three plus the
    # capture slot's four plus the audio slot's two plus the night
    # light's one plus the agent's one plus the keyring's two plus the apps slots' six (the terminal's one, each picker's two, the automounter's one) (their
    # packages are null off Linux -- the daemon's pinned in
    # `_darwinNotifPins`, the launcher's in `_darwinLaunchPins`, the
    # clipboard slot's in `_darwinClipPins`, the capture slot's in
    # `_darwinCapturePins`, the audio slot's in `_darwinAudioPins`,
    # the night light's in `_darwinNightlightPins`, the agent's and
    # the keyring's in `_darwinAuthPins`), so bare tool names stay
    # valid config, just quiet at runtime.
    (
      assert builtins.length (failing hmKeys.config) == 26;
      true
    )
    (
      assert lib.any (m: lib.hasInfix "notifications.package is null" m) (failing hmKeys.config);
      true
    )
    # NixOS: the same nulls, nothing installed for the keymap.
    (
      assert osIdle.config.programs.scoot.desktop.keys.brightnessPackage == null;
      true
    )
    (
      assert osIdle.config.programs.scoot.desktop.keys.volumePackage == null;
      true
    )
    (
      assert osIdle.config.programs.scoot.desktop.keys.mediaPackage == null;
      true
    )
  ];

  # --- power policy (`programs.scoot.desktop.power`) pins (fail
  # `nix flake check` at eval) ---
  #
  # Linux only: the daemon, the logind/UPower policy and the charge
  # service are system-level wirings with no meaning on Darwin (same
  # gating as the idle policy above). Each refusal pin also proves
  # the message names the option (the `hasInfix` half), not just that
  # something fails.
  _powerPins = lib.optionals isLinux [
    # Home-manager: every assertion holds, standalone or with the
    # profile...
    (
      assert allAssertionsHold hmPower.config;
      true
    )
    (
      assert allAssertionsHold hmPowerStandalone.config;
      true
    )
    (
      assert allAssertionsHold hmPowerChargeOff.config;
      true
    )
    (
      assert allAssertionsHold hmPowerChargeBounds.config;
      true
    )
    (
      assert allAssertionsHold hmPowerAuto.config;
      true
    )
    (
      assert allAssertionsHold hmPowerLid.config;
      true
    )
    (
      assert allAssertionsHold hmPowerLowAction.config;
      true
    )
    (
      assert allAssertionsHold hmPowerNoProfiles.config;
      true
    )
    # ...the profiles daemon wanted by default, droppable where no
    # driver honors it...
    (
      assert hmPower.config.programs.scoot.desktop.power.profiles.enable;
      true
    )
    (
      assert !hmPowerNoProfiles.config.programs.scoot.desktop.power.profiles.enable;
      true
    )
    # ...without it no switch script, no daemon package and no bind
    # (twenty-three binds, the keymap without the policy's own)...
    (
      assert
        !(lib.any (p: (p.name or "") == "scoot-power-profile") hmPowerNoProfiles.config.home.packages);
      true
    )
    (
      assert
        !(lib.any (p: (p.pname or "") == "power-profiles-daemon") hmPowerNoProfiles.config.home.packages);
      true
    )
    (
      assert
        builtins.length (builtins.attrNames hmPowerNoProfiles.config.programs.scoot.settings.binds) == 23;
      true
    )
    (
      assert !(hmPowerNoProfiles.config.programs.scoot.settings.binds ? "super+p");
      true
    )
    # ...the charge cap rides with the policy (still individually
    # disable-able)...
    (
      assert hmPower.config.programs.scoot.desktop.power.chargeLimit.enable;
      true
    )
    (
      assert hmPowerStandalone.config.programs.scoot.desktop.power.chargeLimit.enable;
      true
    )
    (
      assert !hmPowerChargeOff.config.programs.scoot.desktop.power.chargeLimit.enable;
      true
    )
    # ...the M2's values as defaults (80% cap, auto-detect battery,
    # trip after 30 min on battery, back after a day on the
    # charger)...
    (
      assert hmPower.config.programs.scoot.desktop.power.chargeLimit.limit == 80;
      true
    )
    (
      assert hmPower.config.programs.scoot.desktop.power.chargeLimit.battery == null;
      true
    )
    (
      assert hmPower.config.programs.scoot.desktop.power.chargeLimit.fullAfter == 1800;
      true
    )
    (
      assert hmPower.config.programs.scoot.desktop.power.chargeLimit.tripEndsAfter == 86400;
      true
    )
    # ...the charge bounds as set (a lower cap on a named battery, an
    # hourly trip, a half-day trip end)...
    (
      assert hmPowerChargeBounds.config.programs.scoot.desktop.power.chargeLimit.limit == 70;
      true
    )
    (
      assert hmPowerChargeBounds.config.programs.scoot.desktop.power.chargeLimit.battery == "BAT0";
      true
    )
    (
      assert hmPowerChargeBounds.config.programs.scoot.desktop.power.chargeLimit.fullAfter == 3600;
      true
    )
    (
      assert hmPowerChargeBounds.config.programs.scoot.desktop.power.chargeLimit.tripEndsAfter == 43200;
      true
    )
    # ...no auto-switch by default (PPD holds whatever is set), the
    # lid and power-key actions as set, the PowerOff trip as set...
    (
      assert hmPower.config.programs.scoot.desktop.power.profileOnAC == null;
      true
    )
    (
      assert hmPower.config.programs.scoot.desktop.power.profileOnBattery == null;
      true
    )
    (
      assert hmPowerAuto.config.programs.scoot.desktop.power.profileOnAC == "performance";
      true
    )
    (
      assert hmPowerAuto.config.programs.scoot.desktop.power.profileOnBattery == "power-saver";
      true
    )
    (
      assert hmPower.config.programs.scoot.desktop.power.lidSwitch == "suspend";
      true
    )
    (
      assert hmPower.config.programs.scoot.desktop.power.lidSwitchDocked == "lock";
      true
    )
    (
      assert hmPower.config.programs.scoot.desktop.power.lidSwitchExternalPower == "suspend";
      true
    )
    (
      assert hmPower.config.programs.scoot.desktop.power.powerKey == "suspend";
      true
    )
    (
      assert hmPowerLid.config.programs.scoot.desktop.power.lidSwitch == "lock";
      true
    )
    (
      assert hmPowerLid.config.programs.scoot.desktop.power.powerKey == "ignore";
      true
    )
    (
      assert hmPower.config.programs.scoot.desktop.power.lowBattery.percentage == 2;
      true
    )
    (
      assert hmPower.config.programs.scoot.desktop.power.lowBattery.action == "Suspend";
      true
    )
    (
      assert hmPowerLowAction.config.programs.scoot.desktop.power.lowBattery.action == "PowerOff";
      true
    )
    # ...the daemon's package on PATH beside the switch script...
    (
      assert lib.any (p: (p.pname or "") == "power-profiles-daemon") hmPower.config.home.packages;
      true
    )
    (
      assert lib.any (p: (p.name or "") == "scoot-power-profile") hmPower.config.home.packages;
      true
    )
    # ...the fill unit beside the bar calls the system-wide
    # `scoot-charge` by absolute path (systemd resolves a bare
    # `ExecStart` through its own compile-time search path, never the
    # manager's PATH: a bare name fails every login with 203/EXEC)...
    (
      assert allAssertionsHold hmPowerBar.config;
      true
    )
    (
      assert
        hmPowerBar.config.systemd.user.services.scoot-charge-push.Service.ExecStart
        == "/run/current-system/sw/bin/scoot-charge push";
      true
    )
    # ...and without the bar module no fill unit renders...
    (
      assert !(hmPower.config.systemd.user.services ? scoot-charge-push);
      true
    )
    # ...and the profile bind beside the keymap's twenty-three (a
    # plain string: fire once, never while locked, like the other
    # slot binds)...
    (
      assert builtins.length (builtins.attrNames hmPower.config.programs.scoot.settings.binds) == 24;
      true
    )
    (
      assert lib.isString hmPower.config.programs.scoot.settings.binds."super+p";
      true
    )
    (
      assert lib.hasInfix "/bin/scoot-power-profile cycle"
        hmPower.config.programs.scoot.settings.binds."super+p";
      true
    )
    # ...while the profile without the policy stays at twenty-three
    # (the new bind is slot-gated, not keymap-owned).
    (
      assert builtins.length (builtins.attrNames hmKeys.config.programs.scoot.settings.binds) == 23;
      true
    )
    # Refusals: the policy with no daemon...
    (
      assert builtins.length (failing hmPowerNoPkg.config) == 1;
      true
    )
    (
      assert lib.hasInfix "power.profiles.package is null" (builtins.head (failing hmPowerNoPkg.config));
      true
    )
    # ...a cap outside 1..100...
    (
      assert builtins.length (failing hmPowerBadLimit.config) == 1;
      true
    )
    (
      assert lib.hasInfix "chargeLimit.limit" (builtins.head (failing hmPowerBadLimit.config));
      true
    )
    # ...a blank battery name...
    (
      assert builtins.length (failing hmPowerBadBattery.config) == 1;
      true
    )
    (
      assert lib.hasInfix "chargeLimit.battery" (builtins.head (failing hmPowerBadBattery.config));
      true
    )
    # ...and a low-battery percent above UPower's critical.
    (
      assert builtins.length (failing hmPowerBadLowPct.config) == 1;
      true
    )
    (
      assert lib.hasInfix "lowBattery.percentage" (builtins.head (failing hmPowerBadLowPct.config));
      true
    )
    # ...and a bad charge bound with the policy off (the bounds sit
    # outside `power.enable`).
    (
      assert builtins.length (failing hmChargeBadLimitNoPower.config) == 1;
      true
    )
    (
      assert lib.hasInfix "chargeLimit.limit" (builtins.head (failing hmChargeBadLimitNoPower.config));
      true
    )
    # NixOS: every assertion holds, with the profile or standalone...
    (
      assert allAssertionsHold osPower.config;
      true
    )
    (
      assert allAssertionsHold osPowerStandalone.config;
      true
    )
    (
      assert allAssertionsHold osPowerChargeOff.config;
      true
    )
    (
      assert allAssertionsHold osPowerAuto.config;
      true
    )
    (
      assert allAssertionsHold osPowerLidOverride.config;
      true
    )
    (
      assert allAssertionsHold osPowerLowAction.config;
      true
    )
    (
      assert allAssertionsHold osPowerNoProfiles.config;
      true
    )
    (
      assert allAssertionsHold osPowerDockedSuspend.config;
      true
    )
    (
      assert allAssertionsHold osPowerServiceOverride.config;
      true
    )
    # ...the profiles daemon enabled, the flake's package behind it
    # (still additive: no default session, ever)...
    (
      assert osPower.config.services.power-profiles-daemon.enable;
      true
    )
    (
      assert
        osPower.config.services.power-profiles-daemon.package.drvPath == pkgs.power-profiles-daemon.drvPath;
      true
    )
    (
      assert osPower.config.services.displayManager.defaultSession == null;
      true
    )
    # ...the daemon wanted by default, droppable where no driver
    # honors it (the lid, low-battery and charge-limit policy still
    # applies)...
    (
      assert osPower.config.programs.scoot.desktop.power.profiles.enable;
      true
    )
    (
      assert !osPowerNoProfiles.config.services.power-profiles-daemon.enable;
      true
    )
    (
      assert
        !(lib.any (
          p: (p.pname or "") == "power-profiles-daemon"
        ) osPowerNoProfiles.config.environment.systemPackages);
      true
    )
    # ...while a user's own service values win over the policy's
    # defaults without an eval error...
    (
      assert !osPowerServiceOverride.config.services.power-profiles-daemon.enable;
      true
    )
    (
      assert !osPowerServiceOverride.config.services.upower.enable;
      true
    )
    # ...low battery through UPower (suspend at 2%, the risky-action
    # flag beside it -- s2idle, not the HybridSleep default that
    # would fail without persistent swap)...
    (
      assert osPower.config.services.upower.enable;
      true
    )
    (
      assert osPower.config.services.upower.percentageAction == 2;
      true
    )
    (
      assert osPower.config.services.upower.criticalPowerAction == "Suspend";
      true
    )
    (
      assert osPower.config.services.upower.allowRiskyCriticalPowerAction;
      true
    )
    # ...with a PowerOff trip the flag stays out...
    (
      assert osPowerLowAction.config.services.upower.criticalPowerAction == "PowerOff";
      true
    )
    (
      assert !(osPowerLowAction.config.services.upower ? allowRiskyCriticalPowerAction);
      true
    )
    # ...the lid and power-key actions on the canonical logind path
    # (docked locks, never suspends; logout leaves the user processes
    # a remote session shares this manager with to nixpkgs' own
    # default, which the real-NixOS pin below checks)...
    (
      assert osPower.config.services.logind.settings.Login.HandleLidSwitch == "suspend";
      true
    )
    (
      assert osPower.config.services.logind.settings.Login.HandleLidSwitchDocked == "lock";
      true
    )
    # ...while a user-set docked rule wins over the idle child's twin
    # (which defers while the policy runs)...
    (
      assert
        osPowerDockedSuspend.config.services.logind.settings.Login.HandleLidSwitchDocked == "suspend";
      true
    )
    (
      assert osPower.config.services.logind.settings.Login.HandleLidSwitchExternalPower == "suspend";
      true
    )
    (
      assert osPower.config.services.logind.settings.Login.HandlePowerKey == "suspend";
      true
    )
    (
      assert !(osPower.config.services.logind.settings.Login ? KillUserProcesses);
      true
    )
    # ...an explicit lid action winning over the policy default...
    (
      assert osPowerLidOverride.config.services.logind.settings.Login.HandleLidSwitch == "ignore";
      true
    )
    # ...the charge cap on with the policy (still individually
    # disable-able)...
    (
      assert osPower.config.programs.scoot.desktop.power.chargeLimit.enable;
      true
    )
    (
      assert !osPowerChargeOff.config.programs.scoot.desktop.power.chargeLimit.enable;
      true
    )
    # ...the daemon and the charge script installed beside the
    # profile's own system packages (exactly those two added)...
    (
      assert
        sorted (withoutCatalog osPower.config.environment.systemPackages) == sorted (
          withoutCatalog osDesk.config.environment.systemPackages
          ++ [
            pkgs.power-profiles-daemon
            (import ./modules/power-charge.nix {
              inherit pkgs lib;
              limit = 80;
              fullAfter = 1800;
              tripEndsAfter = 86400;
              battery = null;
            })
          ]
        );
      true
    )
    # ...standalone (no profile): the policy without the session
    # entry or its units...
    (
      assert osPowerStandalone.config.services.displayManager.sessionPackages == [ ];
      true
    )
    (
      assert osPowerStandalone.config.systemd.user.units == { };
      true
    )
    # ...the profile without the policy: no daemon, no UPower, no
    # charge units, no udev rules -- while the idle child's
    # docked-lid rule (which the policy twins when on) still lands.
    (
      assert osPowerOff.config.services.power-profiles-daemon == { };
      true
    )
    (
      assert osPowerOff.config.services.upower == { };
      true
    )
    (
      assert osPowerOff.config.services.logind.settings.Login == { HandleLidSwitchDocked = "lock"; };
      true
    )
    (
      assert !(osPowerOff.config.systemd.services ? scoot-charge-sync);
      true
    )
    (
      assert !(osPowerOff.config.systemd.timers ? scoot-charge-sync);
      true
    )
    (
      assert osPowerOff.config.services.udev.extraRules == "";
      true
    )
    (
      assert !osPowerOff.config.programs.scoot.desktop.power.chargeLimit.enable;
      true
    )
    # ...the charge cap off: the daemon and the lid policy without
    # the service, the timer or any udev rule...
    (
      assert !(osPowerChargeOff.config.systemd.services ? scoot-charge-sync);
      true
    )
    (
      assert !(osPowerChargeOff.config.systemd.timers ? scoot-charge-sync);
      true
    )
    (
      assert osPowerChargeOff.config.systemd.tmpfiles.rules == [ ];
      true
    )
    (
      assert osPowerChargeOff.config.services.udev.extraRules == "";
      true
    )
    # Refusals: the policy with no daemon, a cap outside 1..100, a
    # blank battery name, and a low-battery percent above UPower's
    # critical (each naming the option) -- plus a bad charge bound
    # with the policy off (the bounds sit outside `power.enable`).
    (
      assert builtins.length (failing osPowerNoPkg.config) == 1;
      true
    )
    (
      assert lib.hasInfix "power.profiles.package is null" (builtins.head (failing osPowerNoPkg.config));
      true
    )
    (
      assert builtins.length (failing osPowerBadLimit.config) == 1;
      true
    )
    (
      assert lib.hasInfix "chargeLimit.limit" (builtins.head (failing osPowerBadLimit.config));
      true
    )
    (
      assert builtins.length (failing osPowerBadBattery.config) == 1;
      true
    )
    (
      assert lib.hasInfix "chargeLimit.battery" (builtins.head (failing osPowerBadBattery.config));
      true
    )
    (
      assert builtins.length (failing osPowerBadLowPct.config) == 1;
      true
    )
    (
      assert lib.hasInfix "lowBattery.percentage" (builtins.head (failing osPowerBadLowPct.config));
      true
    )
    (
      assert builtins.length (failing osChargeBadLimitNoPower.config) == 1;
      true
    )
    (
      assert lib.hasInfix "chargeLimit.limit" (builtins.head (failing osChargeBadLimitNoPower.config));
      true
    )
  ];

  _displaysPins = lib.optionals isLinux [
    # Home-manager: every assertion holds, with the profile,
    # standalone, or with no profiles...
    (
      assert allAssertionsHold hmDisplays.config;
      true
    )
    (
      assert allAssertionsHold hmDisplaysStandalone.config;
      true
    )
    (
      assert allAssertionsHold hmDisplaysNoProfiles.config;
      true
    )
    (
      assert allAssertionsHold hmDisplaysScriptTest.config;
      true
    )
    # ...the slot on with the profile (still disable-able: off is
    # just its half missing)...
    (
      assert hmDisplays.config.programs.scoot.desktop.displays.enable;
      true
    )
    # ...the two profiles as configured...
    (
      assert
        hmDisplays.config.programs.scoot.desktop.displays.profiles
        == hmDisplaysScriptTest.config.programs.scoot.desktop.displays.profiles;
      true
    )
    (
      assert (builtins.head hmDisplays.config.programs.scoot.desktop.displays.profiles).name == "docked";
      true
    )
    # ...the watcher installed, the profiles file rendered beside the
    # unit that runs it...
    (
      assert lib.any (p: (p.name or "") == "scoot-displays") hmDisplays.config.home.packages;
      true
    )
    (
      assert hmDisplays.config.xdg.configFile ? "scoot/displays.json";
      true
    )
    # ...the unit bound to the session scope (wanted by it, part of
    # it, after it -- never the shared graphical target, which would
    # start this watcher inside someone else's session), retrying
    # like the bar's unit, restarting on new watcher or profiles...
    (
      assert
        hmDisplays.config.systemd.user.services.scoot-displays.Install.WantedBy
        == [ "scoot-session.target" ];
      true
    )
    (
      assert
        hmDisplays.config.systemd.user.services.scoot-displays.Unit.PartOf == [ "scoot-session.target" ];
      true
    )
    (
      assert
        hmDisplays.config.systemd.user.services.scoot-displays.Unit.After == [ "scoot-session.target" ];
      true
    )
    (
      assert hmDisplays.config.systemd.user.services.scoot-displays.Service.Restart == "on-failure";
      true
    )
    (
      assert
        builtins.length hmDisplays.config.systemd.user.services.scoot-displays.Unit.X-Restart-Triggers == 2;
      true
    )
    (
      assert lib.hasSuffix "/bin/scoot-displays watch"
        hmDisplays.config.systemd.user.services.scoot-displays.Service.ExecStart;
      true
    )
    # ...standalone (no profile): the watcher and its (empty) profiles
    # file, with the session scope installed for the unit...
    (
      assert hmDisplaysStandalone.config.programs.scoot.desktop.displays.enable;
      true
    )
    (
      assert hmDisplaysStandalone.config.programs.scoot.desktop.displays.profiles == [ ];
      true
    )
    (
      assert lib.any (p: (p.name or "") == "scoot-displays") hmDisplaysStandalone.config.home.packages;
      true
    )
    (
      assert hmDisplaysStandalone.config.xdg.configFile ? "scoot/displays.json";
      true
    )
    (
      assert hmDisplaysStandalone.config.xdg.configFile ? "systemd/user/scoot-session.target";
      true
    )
    # ...the slot off: no watcher, no profiles file, no unit...
    (
      assert allAssertionsHold hmDisplaysOff.config;
      true
    )
    (
      assert !(lib.any (p: (p.name or "") == "scoot-displays") hmDisplaysOff.config.home.packages);
      true
    )
    (
      assert !(hmDisplaysOff.config.xdg.configFile ? "scoot/displays.json");
      true
    )
    (
      assert !(hmDisplaysOff.config.systemd.user.services ? scoot-displays);
      true
    )
    # ...a static `[[outputs]]` (scale and mode) beside the watcher
    # holds: the watcher writes no file, so nothing fights it...
    (
      assert allAssertionsHold hmDisplaysStaticOutputs.config;
      true
    )
    # Refusals: a `mode` in a profile, refused with the way out...
    (
      assert builtins.length (failing hmDisplaysMode.config) == 1;
      true
    )
    (
      assert lib.hasInfix "programs.scoot.settings.outputs" (
        builtins.head (failing hmDisplaysMode.config)
      );
      true
    )
    # ...a blank profile name, an empty connected set, and a blank
    # output name...
    (
      assert builtins.length (failing hmDisplaysBlankName.config) == 1;
      true
    )
    (
      assert lib.hasInfix "empty or blank name" (builtins.head (failing hmDisplaysBlankName.config));
      true
    )
    (
      assert builtins.length (failing hmDisplaysEmptySet.config) == 1;
      true
    )
    (
      assert lib.hasInfix "`outputs` is empty" (builtins.head (failing hmDisplaysEmptySet.config));
      true
    )
    (
      assert builtins.length (failing hmDisplaysBlankOutput.config) == 1;
      true
    )
    (
      assert lib.hasInfix "empty or blank output" (builtins.head (failing hmDisplaysBlankOutput.config));
      true
    )
    # ...a scale outside the compositor's range...
    (
      assert builtins.length (failing hmDisplaysBadScale.config) == 1;
      true
    )
    (
      assert lib.hasInfix "0.5 to 4.0" (builtins.head (failing hmDisplaysBadScale.config));
      true
    )
    # ...a scale and a disable outside the profile's own set...
    (
      assert builtins.length (failing hmDisplaysScaleOutside.config) == 1;
      true
    )
    (
      assert lib.hasInfix "scales an output outside" (
        builtins.head (failing hmDisplaysScaleOutside.config)
      );
      true
    )
    (
      assert builtins.length (failing hmDisplaysDisableOutside.config) == 1;
      true
    )
    (
      assert lib.hasInfix "disables an output outside" (
        builtins.head (failing hmDisplaysDisableOutside.config)
      );
      true
    )
    # ...a profile that disables every output it matches...
    (
      assert builtins.length (failing hmDisplaysSelfDark.config) == 1;
      true
    )
    (
      assert lib.hasInfix "disables every output it matches" (
        builtins.head (failing hmDisplaysSelfDark.config)
      );
      true
    )
    # ...(an empty set stays one refusal, not two: the self-dark
    # check is guarded on a non-empty set)...
    (
      assert builtins.length (failing hmDisplaysEmptySet.config) == 1;
      true
    )
    # ...the watcher handed to the idle policy only while it is
    # installed: set with the slot on, null with it off, and null
    # with the idle policy on its own (whose resume then stays bare)...
    (
      assert hmDisplays.config.programs.scoot.desktop.displays.watcher != null;
      true
    )
    (
      assert hmDisplaysOff.config.programs.scoot.desktop.displays.watcher == null;
      true
    )
    (
      assert hmIdleStandalone.config.programs.scoot.desktop.displays.watcher == null;
      true
    )
    # ...and two profiles alike by name, and two alike by connected
    # set.
    (
      assert builtins.length (failing hmDisplaysDupName.config) == 1;
      true
    )
    (
      assert lib.hasInfix "names two profiles" (builtins.head (failing hmDisplaysDupName.config));
      true
    )
    (
      assert builtins.length (failing hmDisplaysDupSet.config) == 1;
      true
    )
    (
      assert lib.hasInfix "one connected set" (builtins.head (failing hmDisplaysDupSet.config));
      true
    )
  ];

  # --- power policy off Linux (fail `nix flake check` at eval) ---
  #
  # The daemon package is Linux-only like the idle policy's tools: off
  # Linux it defaults to null, which the assertion refuses loudly
  # instead of installing nothing silently. The logind, UPower and
  # charge values are plain data, so the docked-lid rule (and the
  # rest) still land. (The Linux check above is where the policy is
  # pinned.)
  _darwinPowerPins = lib.optionals (!isLinux) [
    # Home-manager: the daemon null...
    (
      assert hmPower.config.programs.scoot.desktop.power.profiles.package == null;
      true
    )
    # ...refused loudly beside the profile's other twenty (the
    # idle policy's five, the daemon's one, the launcher's one, the
    # clipboard slot's three, the capture slot's four, the audio
    # slot's two, the night light's one, the agent's one, the
    # keyring's two, the apps slots' six (the terminal's one, each picker's two, the automounter's one)).
    (
      assert builtins.length (failing hmPower.config) == 27;
      true
    )
    (
      assert lib.any (m: lib.hasInfix "power.profiles.package is null" m) (failing hmPower.config);
      true
    )
    # NixOS: the same null...
    (
      assert osPower.config.programs.scoot.desktop.power.profiles.package == null;
      true
    )
    # ...refused loudly there too (the idle policy's five plus the
    # daemon's one plus the launcher's one plus the clipboard slot's
    # three plus the capture slot's five on this side plus the audio
    # slot's two plus the night light's one plus the agent's one
    # plus the keyring's two plus the apps slots' six (the terminal's one, each picker's two, the automounter's one)), while the docked-lid rule (plain
    # values, no tools) still lands.
    (
      assert builtins.length (failing osPower.config) == 28;
      true
    )
    (
      assert osPower.config.services.logind.settings.Login.HandleLidSwitchDocked == "lock";
      true
    )
  ];
in
assert lib.all (x: x) _pins;
assert lib.all (x: x) _greeterPins;
assert lib.all (x: x) _desktopPins;
assert lib.all (x: x) _sessionPins;
assert lib.all (x: x) _startLimitPins;
assert lib.all (x: x) _idlePins;
assert lib.all (x: x) _idleSwitchPins;
assert lib.all (x: x) _lockKeyPins;
assert lib.all (x: x) _notifPins;
assert lib.all (x: x) _clipPins;
assert lib.all (x: x) _appsPins;
assert lib.all (x: x) _launchPins;
assert lib.all (x: x) _capturePins;
assert lib.all (x: x) _audioPins;
assert lib.all (x: x) _nightlightPins;
assert lib.all (x: x) _inputMethodPins;
assert lib.all (x: x) _seedPins;
assert lib.all (x: x) _authPins;
assert lib.all (x: x) _themePins;
assert lib.all (x: x) _lookShippedPins;
assert lib.all (x: x) _lookCatalogPins;
assert lib.all (x: x) _keysPins;
assert lib.all (x: x) _powerPins;
assert lib.all (x: x) _displaysPins;
assert lib.all (x: x) _darwinIdlePins;
assert lib.all (x: x) _darwinNotifPins;
assert lib.all (x: x) _darwinClipPins;
assert lib.all (x: x) _darwinAppsPins;
assert lib.all (x: x) _darwinLaunchPins;
assert lib.all (x: x) _darwinCapturePins;
assert lib.all (x: x) _darwinNightlightPins;
assert lib.all (x: x) _darwinInputMethodPins;
assert lib.all (x: x) _darwinAuthPins;
assert lib.all (x: x) _darwinThemePins;
assert lib.all (x: x) _darwinKeysPins;
assert lib.all (x: x) _darwinPowerPins;
assert lib.all (x: x) _flakePins;
runCommand "scoot-modules-check" { nativeBuildInputs = [ checkPython ]; } ''
  set -euo pipefail

  ${lib.optionalString isLinux ''
    python3 -c 'import json, sys; actual = json.load(open(sys.argv[1])); expected = json.load(open(sys.argv[2])); assert actual == expected; assert all("mode" not in profile for profile in actual)' \
      "${hmDisplays.config.xdg.configFile."scoot/displays.json".source}" "${displaysProfilesJson}"
  ''}

  # 1. Empty settings: valid TOML, parses to {} -- a minimal file the
  #    compositor runs as pure defaults.
  python3 -c 'import sys,tomllib; assert tomllib.load(open(sys.argv[1],"rb")) == {}, "empty settings must render an empty table"' ${emptyToml}
  echo "ok: empty settings render a valid minimal file"

  # 2. Full settings incl. odd binds keys: nix -> TOML -> python
  #    round-trips exactly (quoting faithful).
  python3 -c '
  import json,sys,tomllib
  got = tomllib.load(open(sys.argv[1],"rb"))
  want = json.loads(sys.argv[2])
  assert got == want, f"TOML round-trip mismatch:\n got: {got}\n want: {want}"
  ' ${fullToml} '${builtins.toJSON hmFull.config.programs.scoot.settings}'
  echo "ok: binds with quoting-needing keys round-trip"

  # 3. Relocated config renders under the overridden name with content.
  python3 -c 'import sys,tomllib; assert tomllib.load(open(sys.argv[1],"rb")) == {"layout": {"gap": 4}}' ${relocatedToml}
  echo "ok: configFile override relocates the rendered file"

  # 3b. Relocated session script: written beside the relocated config
  # (the pairing pin -- eval already asserts nothing stays at the
  # default path), shebang + executable bit.
  grep -q '^#!/bin/sh$' <<<"$(head -1 <<<'${relocatedSessionText}')"
  test "${if relocatedSessionExe then "yes" else "no"}" = yes
  echo "ok: session script follows the relocated config"

  # 4. Portals file is the shipped one, selecting backends.
  grep -q '^default=gtk' ${portalsFile}
  grep -q 'org.freedesktop.impl.portal.ScreenCast=wlr' ${portalsFile}
  echo "ok: portals.conf installed with backend selection"

  # 5. Session script: shebang + executable bit.
  grep -q '^#!/bin/sh$' <<<"$(head -1 <<<'${sessionText}')"
  test "${if sessionExe then "yes" else "no"}" = yes
  echo "ok: session script written executable with shebang"

  # 6. Session .desktop: runs the session launcher from the configured
  #    package, and names the desktop (which is what sets
  #    XDG_CURRENT_DESKTOP when launched from a display manager).
  grep -q "^Exec=${fakePkg}/bin/scoot-session$" ${desktopFile}
  grep -q '^DesktopNames=scoot$' ${desktopFile}
  grep -q '^Type=Application$' ${desktopFile}
  echo "ok: wayland-session entry runs the session launcher"

  # 6b. Default is byte-identical with the option present-but-null: the
  # exact-match `$` anchor above already proves no `-- COMMAND` suffix
  # (or anything else) leaked into the launcher entry.

  # 6c. session.command as `-- COMMAND` append renders verbatim.
  grep -q "^Exec=${fakePkg}/bin/scoot --tty -- ${fakePkg}/bin/my-shell$" ${cmdDesktopFile}
  echo "ok: session.command appends the session command to Exec"

  # 6d. session.command as a wrapper path (the gh-#171 acceptance
  # shape): the whole Exec line is the wrapper, which launches scoot
  # itself.
  grep -q "^Exec=${sessionWrapper}/bin/scoot-session$" ${wrapperDesktopFile}
  echo "ok: session.command expresses the wrapper-script entry"

  # 6e. Quoting through the desktop file: spaces, quotes, pipes and
  # redirection survive verbatim (fixed-string match, so no regex
  # metacharacter can hide a mangling).
  grep -F "Exec=${trickyCmd}" ${quotingDesktopFile}
  echo "ok: session.command with quoting-needing characters renders verbatim"

  # 6f-6g. The entries with the prompt on (Linux only: the agent
  # packages default to null off Linux, so the entries carry no env
  # prefix there -- those nulls are pinned in `_darwinAuthPins`).
  ${lib.optionalString isLinux ''
    # 6f. The default entry with the prompt on: the agent rides the
    # `Exec` line in `SCOOT_POLKIT_AGENT` (an `env` prefix, so
    # shell-less greeters run it too), and the line still ends at the
    # session launcher.
    grep -F "SCOOT_POLKIT_AGENT=${osAuth.config.programs.scoot.desktop.auth.package}/libexec/polkit-gnome-authentication-agent-1" ${authEntryFile}
    grep -q "^Exec=.* ${fakePkg}/bin/scoot-session$" ${authEntryFile}
    echo "ok: default entry names the agent for the leader to spawn"

    # 6g. ...one per remaining agent (each entry names its own
    # command)...
    grep -F -q "lxqt-policykit-agent" <<<"$(grep -F "SCOOT_POLKIT_AGENT=" ${authLxqtEntryFile})"
    grep -F -q "hyprpolkitagent" <<<"$(grep -F "SCOOT_POLKIT_AGENT=" ${authHyprEntryFile})"
    echo "ok: each agent daemon renders its own entry command"
  ''}

  # 6h. ...and with the prompt off the entry is the plain launcher
  # (byte-exact: no env prefix leaks in).
  grep -F -x "Exec=${fakePkg}/bin/scoot-session" ${authOffEntryFile}
  echo "ok: entry without the prompt runs the plain launcher"

  # 6i. The launcher's units: the service runs this package's binary on
  # `--tty`, stopped with the session target it is `PartOf` (and bound
  # to no graphical target, so starting the service never reaches the
  # session early); the session target pulls the graphical target in
  # once the launcher starts it past the display import; the shutdown
  # target conflicts every session target away (stopping the
  # compositor through `PartOf` when scoot exits). (These embed the
  # unit text in single quotes, so the resource files must stay free
  # of `'` -- keep the prose apostrophe-free.)
  grep -F -q "ExecStart=${fakePkg}/bin/scoot --tty" <<<'${sessionServiceText}'
  grep -F -x -q 'PartOf=scoot-session.target' <<<'${sessionServiceText}'
  if grep -F -x -q -e 'BindsTo=graphical-session.target' -e 'Before=graphical-session.target' <<<'${sessionServiceText}'; then echo "scoot.service must not bind the graphical target" >&2; exit 1; fi
  grep -F -x -q 'BindsTo=graphical-session.target' <<<'${sessionTargetText}'
  grep -F -x -q 'Conflicts=scoot-session.target graphical-session.target graphical-session-pre.target' <<<'${sessionShutdownText}'
  echo "ok: session user units reach the session target past the display import"

  # 6j. The compositor survives a switch and takes the session down
  # with it when it ends (gh-461): the switcher reads the `X-` keys
  # from the `[Service]` section only (its own generated units carry
  # them there; under `[Unit]` they are silently ignored), so both
  # live there and neither under `[Unit]`; leaving the active state
  # either way (clean quit enters `inactive`, a crash `failed`) starts
  # the shutdown target, which is what stops the session targets past
  # the display going away.
  printf '%s' '${sessionServiceText}' | python3 -c '
  import sys
  sections, current = {}, None
  for line in sys.stdin.read().splitlines():
      line = line.strip()
      if line.startswith("[") and line.endswith("]"):
          current = line[1:-1]
          sections.setdefault(current, {})
      elif line and not line.startswith("#") and current is not None:
          k, _, v = line.partition("=")
          sections[current][k.strip()] = v.strip()
  unit, service = sections.get("Unit", {}), sections.get("Service", {})
  assert service.get("X-RestartIfChanged") == "false", service
  assert service.get("X-StopIfChanged") == "false", service
  assert "X-RestartIfChanged" not in unit, unit
  assert "X-StopIfChanged" not in unit, unit
  assert unit.get("OnSuccess") == "scoot-shutdown.target", unit
  assert unit.get("OnFailure") == "scoot-shutdown.target", unit
  '
  echo "ok: a switch leaves the compositor alone, and its exit ends the session"

  # 7. A representable-but-wrong scoot type renders as TOML (it is the
  #    loader, at session start, that refuses it -- fail-safe).
  grep -q '^gap = "wide"$' ${wrongTypeToml}
  echo "ok: wrong-but-representable types render (refused at startup, not at build)"

  # 8. [wallpaper]: `command` is the installed scootbg's store path, the
  #    rest of the table as written...
  python3 -c '
  import sys,tomllib
  got = tomllib.load(open(sys.argv[1],"rb"))["wallpaper"]
  want = {"command": sys.argv[2], "image": "~/Pictures/hills.jpg", "output": {"DP-2": {"color": "#101014"}}}
  assert got == want, f"{got} != {want}"
  ' ${hmWallToml} '${fakeBg}/bin/scootbg'
  echo "ok: [wallpaper] command points at the installed scootbg"
  #    ...a command the user set wins...
  python3 -c '
  import sys,tomllib
  got = tomllib.load(open(sys.argv[1],"rb"))["wallpaper"]
  assert got == {"color": "#1e1e2e", "command": "/opt/scootbg/bin/scootbg"}, got
  ' ${hmWallOwnCommandToml}
  echo "ok: a [wallpaper] command the user set is kept"
  #    ...opted out, the table renders as written...
  python3 -c '
  import sys,tomllib
  got = tomllib.load(open(sys.argv[1],"rb"))
  assert got == {"wallpaper": {"color": "#1e1e2e"}}, got
  ' ${hmWallOffToml}
  echo "ok: wallpaper.enable = false renders the table as written"
  #    ...no table, none is added; not a table, it renders as written.
  python3 -c '
  import sys,tomllib
  assert tomllib.load(open(sys.argv[1],"rb")) == {"layout": {"gap": 4}}
  assert tomllib.load(open(sys.argv[2],"rb")) == {"wallpaper": "blue"}
  ' ${hmNoWallToml} ${hmWallNotTableToml}
  echo "ok: no [wallpaper] table is added, and a non-table renders as written"
  #    ...a `{ url, hash }` image renders as the fetched file's store path
  #    (beside the injected scootbg `command`).
  python3 -c '
  import sys,tomllib
  got = tomllib.load(open(sys.argv[1],"rb"))["wallpaper"]
  assert got["mode"] == "fill", got
  assert got["image"].endswith("url-wallpaper.png"), got
  assert got["command"].endswith("/bin/scootbg"), got
  ' ${hmWallUrlToml}
  echo "ok: a [wallpaper] { url, hash } image renders as the fetched file"
  #    ...and a per-output `{ url, hash }` image renders as the fetched
  #    file's store path beside the top-level image as written.
  python3 -c '
  import sys,tomllib
  got = tomllib.load(open(sys.argv[1],"rb"))["wallpaper"]
  assert got["image"] == "~/Pictures/hills.jpg", got
  per = got["output"]["DP-2"]
  assert per["image"].endswith("url-wallpaper.png"), got
  assert got["command"].endswith("/bin/scootbg"), got
  ' ${hmWallPerOutputUrlToml}
  echo "ok: a per-output [wallpaper] { url, hash } image renders as the fetched file"

  # 9. Stylix: the rendered file carries no Stylix -- the synthesis
  #    lives in the `stylix` look, never in settings, so the file is
  #    the base file (neither an `[appearance]` nor a `[wallpaper]`
  #    table).
  python3 -c '
  import sys,tomllib
  got = tomllib.load(open(sys.argv[1],"rb"))
  assert "appearance" not in got, got
  assert "wallpaper" not in got, got
  ' ${hmStylixToml}
  echo "ok: with Stylix the file carries no Stylix (the stylix look does)"

  # 9b. Stylix wallpaper half off with a user color: just the color
  #    (and the injected `command`), no Stylix image beside it -- and
  #    still no `[appearance]` table.
  python3 -c '
  import sys,tomllib
  got = tomllib.load(open(sys.argv[1],"rb"))
  assert got["wallpaper"] == {"color": "#101014", "command": sys.argv[2]}, got["wallpaper"]
  assert "appearance" not in got, got
  ' ${hmStylixColorToml} '${fakeBg}/bin/scootbg'
  echo "ok: stylix.wallpaper.enable = false leaves a user color alone"

  # 10. Desktop profile, linen: the compositor config carries no
  #     look values (the palette arrives as a runtime layer), and neither
  #     does the bar file.
  python3 -c '
  import sys,tomllib
  got = tomllib.load(open(sys.argv[1],"rb"))
  assert "appearance" not in got, got
  assert "wallpaper" not in got, got
  ' ${hmDeskMusicToml}
  echo "ok: desktop look leaves the compositor config alone"
  python3 -c '
  import sys,tomllib
  got = tomllib.load(open(sys.argv[1],"rb"))
  assert "colors" not in got, got
  ' ${hmDeskBarToml}
  echo "ok: desktop look leaves the bar config alone"

  # 10b. Desktop profile, afterglow: no wallpaper or appearance
  #      table in the compositor config (the look arrives as a runtime
  #      layer, never as user values).
  python3 -c '
  import sys,tomllib
  got = tomllib.load(open(sys.argv[1],"rb"))
  assert "appearance" not in got, got
  assert "wallpaper" not in got, got
  ' ${hmDeskBurstToml}
  echo "ok: the afterglow look stays out of the compositor config"

  # 10c. Desktop profile, afterglow on the NixOS side: no colors in
  #      the bar file either.
  python3 -c '
  import sys,tomllib
  got = tomllib.load(open(sys.argv[1],"rb"))
  assert "colors" not in got, got
  ' ${osDeskBarToml}
  echo "ok: desktop look leaves the NixOS-side bar config alone"

  # 10d. Desktop profile, afterglow: nothing in the bar file either.
  python3 -c '
  import sys,tomllib
  got = tomllib.load(open(sys.argv[1],"rb"))
  assert "colors" not in got, got
  ' ${hmDeskBarDarkToml}
  echo "ok: desktop look leaves afterglow out of the bar config"

  # 10f. NixOS-module-only catalog, built: the derivation carries every
  # look's sources and renders under `share/scoot/` (what `pathsToLink`
  # links into `/run/current-system/sw`, pinned at eval above) — the
  # full render, targets on: cursor keys in the scoot fragment, the
  # bar font in the bar fragment.
  ${lib.optionalString isLinux ''
    for look in linen afterglow; do
      test -e ${osRealLookCatalog}/share/scoot/looks/"$look"/look.toml
      test -f ${osRealLookCatalog}/share/scoot/rendered/"$look"/scoot.toml
      test -f ${osRealLookCatalog}/share/scoot/rendered/"$look"/bar.toml
      test -f ${osRealLookCatalog}/share/scoot/rendered/"$look"/render.json
    done
    grep -q '^cursor_theme = ' ${osRealLookCatalog}/share/scoot/rendered/afterglow/scoot.toml
    grep -q '^font = "' ${osRealLookCatalog}/share/scoot/rendered/afterglow/bar.toml
    echo "ok: the system look catalog builds with sources and renders under share/scoot"
    # The lock text sits opposite each look's subject: afterglow and
    # linen wear photos and name the side in `[apps.scootlock]
    # text-side`: their sun and cloud sit on the right, so the text
    # takes the left.
    grep -qx 'text-side = "left"' ${osRealLookCatalog}/share/scoot/rendered/afterglow/greet.toml
    grep -qx 'text-side = "left"' ${osRealLookCatalog}/share/scoot/rendered/linen/greet.toml
    echo "ok: the catalog renders put the lock text opposite each look's subject"
  ''}

  # 10g. Nix-declared user targets: each directory holds regular files
  # `target.toml` + `template` (never symlinks, which the tool refuses),
  # the generated `target.toml` files parse, carry the pinned fields, and
  # the quoting-needing argv round-trips through TOML exactly (the tool
  # runs the argv directly, never through a shell).
  test ! -L ${userTargetKittyDir}/target.toml
  test ! -L ${userTargetKittyDir}/template
  test -f ${userTargetKittyDir}/target.toml
  test -f ${userTargetKittyDir}/template
  test ! -L ${userTargetQuotingDir}/target.toml
  test ! -L ${userTargetGhosttyDir}/template
  test ! -L ${userTargetTofileDir}/template
  python3 -c '
  import sys,tomllib
  got = tomllib.load(open(sys.argv[1],"rb"))
  assert got == {"name": "kitty-colors", "output": "kitty/colors.conf", "template": "template", "reload": {"argv": ["kitty", "@", "set-colors", "--all"], "timeout_secs": 10}}, got
  ' ${userTargetKittyDir}/target.toml
  python3 -c '
  import sys,tomllib
  got = tomllib.load(open(sys.argv[1],"rb"))
  assert got["reload"]["argv"] == ["my reload", "--name=\"quoted\""], got
  assert "timeout_secs" not in got["reload"], got
  ' ${userTargetQuotingDir}/target.toml
  python3 -c '
  import sys,tomllib
  got = tomllib.load(open(sys.argv[1],"rb"))
  assert got == {"name": "ghostty-theme", "output": "ghostty/theme", "template": "template"}, got
  ' ${userTargetGhosttyDir}/target.toml
  grep -F "background {{ palette.background }}" ${userTargetGhosttyDir}/template
  grep -F "background {{ palette.background }}" ${userTargetTofileDir}/template
  echo "ok: Nix-declared user targets render parseable target.toml files with exact argv"

  # 11-12c. Idle policy and locker content (Linux only: every line
  # below names a Linux-only tool's store path, and the files
  # themselves exist only where the policy runs -- off Linux the
  # tools default to null and no config is written).
  ${lib.optionalString isLinux ''
    # 11. Idle policy: the generated swayidle config carries the M2's
    #     timeouts -- dim at 2 min with save/restore, lock at 4 min
    #     through loginctl, screens off at 5 min with the output wildcard
    #     quoted intact -- plus the sleep lock and the lock event, each
    #     wiping the clipboard history before the locker script (the
    #     profile has the clipboard slot on). (Fixed-string
    #     matches throughout: the quoting is the assertion.)
    grep -F "timeout 120 '${pkgs.brightnessctl}/bin/brightnessctl -s set 10%' resume '${pkgs.brightnessctl}/bin/brightnessctl -r'" ${idleConf}
    grep -F "timeout 240 '${pkgs.systemd}/bin/loginctl lock-session'" ${idleConf}
    # With display profiles on (the profile turns them on), the resume
    # re-applies the matched profile after lighting every screen, so a
    # profile's disabled panel does not stay lit; without them it is
    # exactly `--on "*"`.
    grep -F "timeout 300 '${pkgs.wlopm}/bin/wlopm --off \"*\"' resume '${pkgs.wlopm}/bin/wlopm --on \"*\"; ${hmIdle.config.programs.scoot.desktop.displays.watcher}/bin/scoot-displays apply'" ${idleConf}
    grep -F "resume '${pkgs.wlopm}/bin/wlopm --on \"*\"'" ${idleStandaloneConf}
    if grep -F -q "scoot-displays" ${idleStandaloneConf}; then echo "the idle resume calls the watcher with display profiles off" >&2; exit 1; fi
    grep -F "before-sleep '${leanClip}/bin/cliphist wipe; ${idleDefaultLocker} --before-sleep'" ${idleConf}
    grep -F "lock '${leanClip}/bin/cliphist wipe; ${idleDefaultLocker}'" ${idleConf}
    echo "ok: swayidle config carries the idle timeouts, the sleep lock and the lock event"

    # 11-default. The default locker is scootlock: the profile's own
    #      locker script runs it with `--ready-fd` and no swaylock
    #      flags. swaylock-effects chosen by hand keeps its own script
    #      on the same two lines, with no `--before-sleep` (swaylock
    #      forks once locked and has no bound to take).
    grep -F -q '${fakeLockScoot}/bin/scootlock --ready-fd 3 3>&1' ${idleDefaultLocker}
    if grep -E -q 'swaylock| -f | -C ' ${idleDefaultLocker}; then echo "the default locker carries swaylock flags" >&2; exit 1; fi
    grep -F "before-sleep '${leanClip}/bin/cliphist wipe; ${idleLocker}'" ${idleSwaylockConf}
    grep -F "lock '${leanClip}/bin/cliphist wipe; ${idleLocker}'" ${idleSwaylockConf}
    grep -F -q '${pkgs.swaylock-effects}/bin/swaylock -f -C' ${idleLocker}
    echo "ok: the default locker is scootlock; swaylock-effects by hand keeps its script"

    # 11a. scootlock as the locker: swayidle's lock and before-sleep
    #      lines run the same locker script (before-sleep with
    #      `--before-sleep`, its longer bound), which runs scootlock
    #      with `--ready-fd` and no swaylock flags, and waits on that
    #      pipe, never on a `scoot msg locked` poll. Run for real against
    #      a stand-in: it returns 0 on the ready line while scootlock
    #      keeps running (swayidle `-w` is not held until the unlock) --
    #      well under the bound and saying nothing, so a read that never
    #      matches fails here instead of passing on the bound -- passes
    #      scootlock's own status through when it exits before ready (1,
    #      3, 4), exits 1, logging, about 1 s after a pipe closed without
    #      an exit, and exits 1, logging, at its bound when it never gets
    #      ready.
    grep -F "lock '${leanClip}/bin/cliphist wipe; ${idleScootlockLocker}'" ${idleScootlockConf}
    grep -F "before-sleep '${leanClip}/bin/cliphist wipe; ${idleScootlockLocker} --before-sleep'" ${idleScootlockConf}
    grep -F -q '${fakeLockScoot}/bin/scootlock --ready-fd 3 3>&1' ${idleScootlockLocker}
    if grep -F -q 'msg locked' ${idleScootlockLocker}; then echo "the scootlock locker still polls the compositor" >&2; exit 1; fi
    if grep -E -q 'swaylock| -f | -C ' ${idleScootlockLocker}; then echo "the scootlock locker carries swaylock flags" >&2; exit 1; fi
    (
      export LOCK_T="$(mktemp -d)"
      for arg in "" --before-sleep; do
        rm -f "$LOCK_T/locked"
        t0=$(date +%s%N)
        LOCK_T_MODE=ok ${idleScootlockRunLocker} $arg 2>"$LOCK_T/okerr"
        t1=$(date +%s%N)
        ms=$(( (t1 - t0) / 1000000 ))
        [ "$ms" -lt 2000 ] || { echo "the ready lock took $ms ms ($arg) (11a)" >&2; exit 1; }
        [ ! -s "$LOCK_T/okerr" ] || { echo "the ready lock logged ($arg): $(cat "$LOCK_T/okerr") (11a)" >&2; exit 1; }
        [ -e "$LOCK_T/locked" ] || { echo "the scootlock locker returned before the ready line ($arg) (11a)" >&2; exit 1; }
        kill -0 "$(cat "$LOCK_T/pid")" || { echo "scootlock did not outlive the locker script ($arg) (11a)" >&2; exit 1; }
        kill "$(cat "$LOCK_T/pid")"
      done
      rm -f "$LOCK_T/locked"
      for pair in busy:3 left:4 early:1; do
        status=0
        t0=$(date +%s)
        LOCK_T_MODE=''${pair%%:*} ${idleScootlockRunLocker} || status=$?
        [ "$status" = "''${pair#*:}" ] || { echo "the scootlock locker hid scootlock's exit ''${pair#*:} (got $status) (11a)" >&2; exit 1; }
        [ $(( $(date +%s) - t0 )) -le 2 ] || { echo "the locker waited out its bound after scootlock exited (''${pair%%:*}) (11a)" >&2; exit 1; }
      done
      status=0
      t0=$(date +%s)
      LOCK_T_MODE=closer ${idleScootlockRunLocker} 2>"$LOCK_T/err" || status=$?
      [ "$status" = 1 ] || { echo "a pipe closed without an exit returned $status, not 1 (11a)" >&2; exit 1; }
      grep -q "closed its ready pipe without exiting" "$LOCK_T/err" || { echo "no closed-pipe message (11a): $(cat "$LOCK_T/err")" >&2; exit 1; }
      [ $(( $(date +%s) - t0 )) -le 3 ] || { echo "the wait after the pipe closed was not bounded (11a)" >&2; exit 1; }
      kill "$(cat "$LOCK_T/pid")"
      start=$(date +%s)
      status=0
      LOCK_T_MODE=hang ${idleScootlockRunLocker} 2>"$LOCK_T/err" || status=$?
      end=$(date +%s)
      [ "$status" = 1 ] || { echo "the bound returned $status, not 1 (11a)" >&2; exit 1; }
      grep -q "not ready after 5 s" "$LOCK_T/err" || { echo "no give-up message (11a): $(cat "$LOCK_T/err")" >&2; exit 1; }
      [ $((end - start)) -ge 4 ] || { echo "the bound came early: $((end - start)) s (11a)" >&2; exit 1; }
      [ $((end - start)) -le 20 ] || { echo "the bound did not hold: $((end - start)) s (11a)" >&2; exit 1; }
      kill "$(cat "$LOCK_T/pid")"
    )
    echo "ok: scootlock locks through the same lines, the locker waits for the lock and never for the unlock"

    # 11b. The lock off: dim and screens-off stay, and no line locks
    #      (no timeout through loginctl, no before-sleep, no lock event).
    grep -F "timeout 120 '" ${idleNoLockConf}
    grep -F "timeout 300 '" ${idleNoLockConf}
    if grep -q lock ${idleNoLockConf}; then echo "lock lines present with the locker off" >&2; exit 1; fi
    echo "ok: with the lock off, dim and screens-off stay and nothing locks"

    # 11c. Retimed: every override lands (timeouts and the dim level).
    grep -F "timeout 60 '${pkgs.brightnessctl}/bin/brightnessctl -s set 20%'" ${idleTimeoutsConf}
    grep -F "timeout 90 '" ${idleTimeoutsConf}
    grep -F "timeout 120 '" ${idleTimeoutsConf}
    echo "ok: retimed idle policy renders its overrides"

    # 11d. Zeroed: a 0 timeout omits that step's line (the lock step
    #      stays: sleep still locks while the locker is on).
    if grep -q "timeout 120\|timeout 300" ${idleZeroConf}; then echo "disabled step still present" >&2; exit 1; fi
    grep -F "timeout 240 '" ${idleZeroConf}
    grep -F "before-sleep '" ${idleZeroConf}
    echo "ok: a 0 timeout omits that step"

    # 11e. Rebound: the lock action override is what the timeout runs
    #      (and what the keymap's `super+escape` bind runs).
    grep -F "timeout 240 'loginctl lock-session'" ${idleCmdConf}
    echo "ok: the lock action override reaches the timeout"

    # 11f. A lock action with quotes, spaces and `&&` does the same from
    #      the key, the bar's menu and the timeout: each runs here the way
    #      its program runs it (scoot splits a bind on whitespace, with no
    #      shell; the bar runs an argv; swayidle splits its line like a
    #      shell and hands the word to `sh -c`).
    python3 -c '
    import json, os, shlex, subprocess, sys
    paths = json.load(open(sys.argv[1]))
    verb, *key = paths["key"].split()
    assert verb == "spawn", paths["key"]
    lines = [shlex.split(l) for l in open(paths["swayidle"]) if l.startswith("timeout 240 ")]
    assert len(lines) == 1 and len(lines[0]) == 3, lines
    runs = {"key": key, "menu": paths["menu"], "timeout": ["sh", "-c", lines[0][2]]}
    for name, argv in runs.items():
        out = os.path.abspath("lock-" + name)
        code = subprocess.run(argv, env={**os.environ, "LOCK_OUT": out}).returncode
        got = open(out).read() if os.path.exists(out) else None
        assert (code, got) == (0, "<two  spaces><a \"b\">done"), (name, argv, code, got)
    ' ${lockShellPaths}
    echo "ok: the key, the menu and the timeout run the same lock action"

    # 11g. The key with a hand-set `loginctl lock-session`: it runs either
    #      way, and says on stderr that nothing answers it only while the
    #      locker is off. A stand-in `loginctl`.
    mkdir lock-bin
    printf '%s\n' '#!${pkgs.runtimeShell}' 'echo "$@" >> "$LOCK_OUT"' > lock-bin/loginctl
    chmod +x lock-bin/loginctl
    python3 -c '
    import json, os, subprocess, sys
    want = json.load(open(sys.argv[1]))
    for name, stderr in (("off", want["line"] + "\n"), ("on", "")):
        out = os.path.abspath("loginctl-" + name)
        env = {**os.environ, "LOCK_OUT": out, "PATH": os.path.abspath("lock-bin") + ":" + os.environ["PATH"]}
        run = subprocess.run(want[name].split()[1:], env=env, capture_output=True, text=True)
        got = (run.returncode, run.stdout, run.stderr, open(out).read())
        assert got == (0, "", stderr, "lock-session\n"), (name, got)
    ' ${lockLoginctlPaths}
    echo "ok: a lock command nothing answers runs, and says so"

    # 12. Locker config, linen: the look's roles as swaylock leaves
    #     (screen and indicator backgrounds, active ring, accent key
    #     highlight, ink text, urgent wrong-ring), over the look's
    #     wallpaper blurred at build time, with the always-visible
    #     indicator and the unlock message.
    grep -F -x "color=f5f1f4" ${idleLockConf}
    grep -F -x "inside-color=f5f1f4" ${idleLockConf}
    grep -F -x "ring-color=4b4588" ${idleLockConf}
    grep -F -x "key-hl-color=4b4588" ${idleLockConf}
    grep -F -x "text-color=241f33" ${idleLockConf}
    grep -F -x "ring-wrong-color=b03e5c" ${idleLockConf}
    grep -F "image=/nix/store/" ${idleLockConf}
    grep -F -x "scaling=fill" ${idleLockConf}
    grep -F -x "indicator" ${idleLockConf}
    grep -F -x "indicator-radius=100" ${idleLockConf}
    grep -F -x "indicator-thickness=10" ${idleLockConf}
    grep -F -x "text-wrong=Wrong password. Try again." ${idleLockConf}
    grep -F "effect-compose=50%,68%;70%x-1;center;/nix/store/" ${idleLockConf}
    echo "ok: locker config carries the look's colors over its blurred wallpaper, the indicator and the message"

    # 12b. A locker setting wins per key (verbatim, leading `#` kept --
    #      swaylock's own parser strips it), and an empty string renders
    #      a bare flag.
    grep -F -x "ring-color=#123456" ${idleSettingsConf}
    grep -F -x "show-failed-attempts" ${idleSettingsConf}
    grep -F -x "color=f5f1f4" ${idleSettingsConf}
    echo "ok: locker settings win per key, flags render bare"

    # 12c. Opted out (or lookless): the fallback leaves stand where
    #      the theme stood (navy screen, white ring and text -- never
    #      the locker's white default), over the navy image, the
    #      indicator and the message still on; with the opt-out the
    #      settings still apply, so the locker is theirs over the
    #      fallback.
    grep -F -x "color=2B3648" ${idleTargetOffConf}
    grep -F -x "ring-color=#123456" ${idleTargetOffConf}
    grep -F "image=/nix/store/" ${idleTargetOffConf}
    grep -F -x "scaling=fill" ${idleTargetOffConf}
    grep -F -x "indicator" ${idleTargetOffConf}
    grep -F -x "color=2B3648" ${idleNoLookConf}
    grep -F -x "ring-color=FFFFFF" ${idleNoLookConf}
    grep -F -x "text-color=FFFFFF" ${idleNoLookConf}
    grep -F "image=/nix/store/" ${idleNoLookConf}
    grep -F -x "scaling=fill" ${idleNoLookConf}
    grep -F -x "indicator" ${idleNoLookConf}
    grep -F -x "text-wrong=Wrong password. Try again." ${idleNoLookConf}
    echo "ok: opting out (or no look) falls back to navy, still with the indicator and the message"

    # 12d. The locker merges the live look's colors with the user's own
    #      settings (next lock) and falls back to the generated store
    #      config: a session that never applied a look locks exactly as
    #      before. The merge reads the look first and the settings after
    #      (swaylock takes duplicate keys last-wins), into one private
    #      runtime file; a merge that cannot be written still locks with
    #      the store config. The bare look file never reaches `-C`: that
    #      flag replaces the user's config instead of layering over it.
    grep -F -q 'if [ -f "$look_conf" ]' ${idleLocker}
    grep -F -q 'scoot_swaylock_merged "$look_conf"' ${idleLocker}
    grep -F -q -- '-f -C "$merged"' ${idleLocker}
    grep -F -q -- '-f -C /nix/store/' ${idleLocker}
    grep -F -q 'look/swaylock' ${idleLocker}
    if grep -F -q -- '-C "$look_conf"' ${idleLocker}; then echo "the locker points -C at the bare look file" >&2; exit 1; fi
    echo "ok: the locker merges the live look under the user's settings when applied"

    # 12d1. The live pictures (https://linear.app/yackey-labs/issue/YAC-700):
    #       a themed lock reads scootbg's index at lock time and hands
    #       swaylock one `-i OUTPUT:FILE` per line, on BOTH launches
    #       (the merged config and the stored one), as an array so a pair
    #       stays two words whatever an output is called. The config's
    #       own global `image` stays: it is the fallback under them. A
    #       lock that is not themed, or whose settings point at an image
    #       of their own, passes none.
    grep -F -x -q 'scoot_lockscreen_images' ${idleLocker}
    grep -F -q 'scoot_lockscreen_images() {' ${idleLocker}
    [ "$(grep -F 'exec ' ${idleLocker} | grep -c -F '"''${lock_images[@]}"')" = 2 ] || { echo "want the live pictures on both exec lines" >&2; cat ${idleLocker} >&2; exit 1; }
    grep -F -q 'image=/nix/store/' ${idleLockConf}
    for bare in ${idleLockerOwnImage} ${idleLockerTargetOff}; do
      if grep -F -q 'scoot_lockscreen_images' "$bare" || grep -F -q '"''${lock_images[@]}"' "$bare"; then echo "a lock that is not themed (or has its own image) passes live pictures: $bare" >&2; exit 1; fi
    done
    echo "ok: the themed locker passes one -i per scootbg picture on both launches; an own image or an opt-out passes none"

    ${lib.optionalString isLinux ''
      # 12d2. The merge, live: the look's colors land first, the user's
      #      own settings after (what swaylock reads last wins), and the
      #      merged file parses in the real swaylock. `env -i`
      #      throughout: without a display swaylock parses but never
      #      locks (the display connect fails before any fork).
      export SWL_T="$PWD/swl-test"
      rm -rf "$SWL_T"
      mkdir -p "$SWL_T/rt" "$SWL_T/home" "$SWL_T/state/scoot/look"
      printf '%s\n' "color=AAAAAA" "inside-color=BBBBBB" "ring-color=CCCCCC" "text-color=DDDDDD" > "$SWL_T/state/scoot/look/swaylock"
      export SCOOT_LOOK_STATE="$SWL_T/state/scoot" XDG_RUNTIME_DIR="$SWL_T/rt" HOME="$SWL_T/home" XDG_CONFIG_HOME="$SWL_T/home/.config"
      if env -i PATH=${pkgs.coreutils}/bin SCOOT_LOOK_STATE="$SCOOT_LOOK_STATE" XDG_RUNTIME_DIR="$XDG_RUNTIME_DIR" HOME="$HOME" ${idleLockerSettings} 2>"$SWL_T/stderr"; then echo "the locker locked without a display (12d2)" >&2; exit 1; fi
      grep -q "Unable to connect to the compositor" "$SWL_T/stderr" || { echo "real swaylock said '$(cat "$SWL_T/stderr")' (12d2)" >&2; exit 1; }
      merged="$XDG_RUNTIME_DIR/scoot-swaylock-config"
      [ -f "$merged" ] || { echo "no merged file (12d2)" >&2; exit 1; }
      # The look fills the colors; the user's ring-color, read last,
      # wins; the bare flag survives.
      grep -F -x -q "color=AAAAAA" "$merged"
      grep -F -x -q "show-failed-attempts" "$merged"
      [ "$(grep -c -F "ring-color=" "$merged")" = 2 ] || { echo "want the look and the user ring-color (12d2)"; cat "$merged"; exit 1; }
      [ "$(grep -F "ring-color=" "$merged" | tail -n 1)" = "ring-color=#123456" ] || { echo "the user ring-color is not last (12d2)"; cat "$merged"; exit 1; }
      # The background and the prompt leaves ride along: the blurred
      # image, the indicator and the message in the merged file too
      # (not only the store config), and both images name real PNGs.
      grep -F -q "image=/nix/store/" "$merged"
      grep -F -x -q "scaling=fill" "$merged"
      grep -F -x -q "indicator" "$merged"
      grep -F -x -q "text-wrong=Wrong password. Try again." "$merged"
      [ "$(grep -c -F "effect-compose=" "$merged")" = 1 ] || { echo "want one compose line (12d2)"; cat "$merged"; exit 1; }
      image="$(grep -F "image=" "$merged" | tail -n 1 | cut -d= -f2-)"
      compose="$(grep -F "effect-compose=" "$merged" | tail -n 1)"
      banner="$(printf '%s' "$compose" | sed 's/.*;//')"
      ${checkPython}/bin/python3 - "$image" "$banner" <<'PYEOF' || { echo "locker image is not a PNG (12d2)" >&2; exit 1; }
      import struct, sys
      for path in sys.argv[1:]:
          with open(path, "rb") as f:
              head = f.read(33)
          assert head[:8] == b"\x89PNG\r\n\x1a\n", f"no PNG magic: {path}"
          w, h = struct.unpack(">II", head[16:24])
          assert w >= 60 and h >= 40, f"image too small: {path} {w}x{h}"
          print(f"image ok: {path} {w}x{h}")
      PYEOF
      # The real parser takes the merged file: it reaches the display
      # error with no complaint about any line (getopt names an
      # unrecognized one on stderr, so its absence proves every line
      # parsed), while a sectioned file is refused at parse (the
      # renderer stays section-less for a reason).
      if env -i ${pkgs.swaylock-effects}/bin/swaylock --config "$merged" 2>"$SWL_T/parse"; then echo "swaylock parsed nothing (12d2)" >&2; exit 1; fi
      grep -q "Unable to connect to the compositor" "$SWL_T/parse" || { echo "merged file does not parse (12d2): '$(cat "$SWL_T/parse")'" >&2; exit 1; }
      if grep -q "unrecognized option" "$SWL_T/parse"; then echo "a merged line refused (12d2): '$(cat "$SWL_T/parse")'" >&2; exit 1; fi
      printf '%s\n' "[colors]" "color=AAAAAA" > "$SWL_T/bad"
      if env -i ${pkgs.swaylock-effects}/bin/swaylock --config "$SWL_T/bad" 2>"$SWL_T/baderr"; then echo "swaylock took a sectioned file (12d2)" >&2; exit 1; fi
      grep -q "unrecognized option" "$SWL_T/baderr" || { echo "sectioned file not refused at parse (12d2): '$(cat "$SWL_T/baderr")'" >&2; exit 1; }
      # With no live look nothing merges: the store config locks as
      # before, and no runtime file appears.
      rm -rf "$SWL_T/rt2" "$SWL_T/empty"
      mkdir -p "$SWL_T/rt2" "$SWL_T/empty"
      if env -i PATH=${pkgs.coreutils}/bin SCOOT_LOOK_STATE="$SWL_T/empty" XDG_RUNTIME_DIR="$SWL_T/rt2" HOME="$HOME" ${idleLockerSettings} 2>"$SWL_T/stderr2"; then echo "the fallback locked without a display (12d2)" >&2; exit 1; fi
      grep -q "Unable to connect to the compositor" "$SWL_T/stderr2" || { echo "fallback swaylock said '$(cat "$SWL_T/stderr2")' (12d2)" >&2; exit 1; }
      [ ! -e "$SWL_T/rt2/scoot-swaylock-config" ] || { echo "a merge appeared with no live look (12d2)" >&2; exit 1; }
      echo "ok: the live merge layers the look under the user's settings, and the store config still locks alone"

      # 12d3. The live pictures, run: scootbg's index becomes one `-i
      #       NAME:FILE` pair per usable line -- the file must exist and
      #       be plain path characters (swaylock `wordexp`s it), the name
      #       must be nonempty and colon-free, and a name with a space
      #       stays one argument. The display name is scootbg's
      #       (`paths::display_name`, pinned on the Rust side with the
      #       same input): last component, each byte outside
      #       `[A-Za-z0-9._-]` an underscore.
      export LIVE_T="$SWL_T/live"
      rm -rf "$LIVE_T"
      mkdir -p "$LIVE_T/rt/scootbg-wayland-test.lockscreen" "$LIVE_T/rt/scootbg-way_land___.lockscreen" "$LIVE_T/rt/scootbg-wayland-0.lockscreen"
      pic="$LIVE_T/rt/scootbg-wayland-test.lockscreen"
      cp "$image" "$pic/output-1.png"
      cp "$image" "$pic/output-4.png"
      cp "$image" "$pic/with space.png"
      printf '%s\t%s\n' \
        "DP-1" "$pic/output-1.png" \
        "HDMI-A-1" "$pic/output-2.png" \
        "bad:name" "$pic/output-1.png" \
        "" "$pic/output-1.png" \
        "SPACE" "$pic/with space.png" \
        "SUB" '/$(touch '"$LIVE_T"'/pwned).png' \
        "REL" "output-1.png" \
        "Dell 27" "$pic/output-4.png" > "$pic/index"
      collect() {
        env -i PATH=${pkgs.coreutils}/bin "$@" ${pkgs.bash}/bin/bash -c 'source ${./modules/lock-images.sh}; scoot_lockscreen_images; printf "%s\n" "''${lock_images[@]}"'
      }
      got="$(collect XDG_RUNTIME_DIR="$LIVE_T/rt" WAYLAND_DISPLAY=/run/user/1/wayland-test)"
      want="$(printf '%s\n' -i "DP-1:$pic/output-1.png" -i "Dell 27:$pic/output-4.png")"
      [ "$got" = "$want" ] || { echo "live pictures (12d3): got '$got', want '$want'" >&2; exit 1; }
      [ ! -e "$LIVE_T/pwned" ] || { echo "an index line ran a command (12d3)" >&2; exit 1; }
      # The display name: a hostile one maps byte by byte, the same
      # string as the Rust pin.
      cp "$image" "$LIVE_T/rt/scootbg-way_land___.lockscreen/output-9.png"
      printf '%s\t%s\n' "ODD" "$LIVE_T/rt/scootbg-way_land___.lockscreen/output-9.png" > "$LIVE_T/rt/scootbg-way_land___.lockscreen/index"
      got="$(collect XDG_RUNTIME_DIR="$LIVE_T/rt" "WAYLAND_DISPLAY=way land:é")"
      [ "$got" = "$(printf '%s\n' -i "ODD:$LIVE_T/rt/scootbg-way_land___.lockscreen/output-9.png")" ] || { echo "display name mapping (12d3): '$got'" >&2; exit 1; }
      # No WAYLAND_DISPLAY is wayland-0; a missing index, a missing
      # runtime dir and an empty index all give no arguments.
      : > "$LIVE_T/rt/scootbg-wayland-0.lockscreen/index"
      [ -z "$(collect XDG_RUNTIME_DIR="$LIVE_T/rt")" ] || { echo "empty index gave arguments (12d3)" >&2; exit 1; }
      [ -z "$(collect XDG_RUNTIME_DIR="$LIVE_T/rt" WAYLAND_DISPLAY=nothing-here)" ] || { echo "missing index gave arguments (12d3)" >&2; exit 1; }
      [ -z "$(collect WAYLAND_DISPLAY=wayland-test)" ] || { echo "no runtime dir gave arguments (12d3)" >&2; exit 1; }
      # The real swaylock takes the pairs on top of the merged config:
      # the good picture loads for its output, the one that cannot load
      # (a file that is not an image) is skipped without ending the
      # lock, and it still reaches the display connect.
      rm -f "$pic/output-4.png"
      printf 'not a png' > "$pic/output-4.png"
      args=()
      while IFS= read -r a; do args+=("$a"); done < <(collect XDG_RUNTIME_DIR="$LIVE_T/rt" WAYLAND_DISPLAY=wayland-test)
      if env -i ${pkgs.swaylock-effects}/bin/swaylock -d --config "$merged" "''${args[@]}" 2>"$LIVE_T/log"; then echo "swaylock locked without a display (12d3)" >&2; exit 1; fi
      grep -q "Loaded image $pic/output-1.png for output DP-1" "$LIVE_T/log" || { echo "swaylock did not load the live picture (12d3): $(cat "$LIVE_T/log")" >&2; exit 1; }
      grep -q "Unable to connect to the compositor" "$LIVE_T/log" || { echo "a bad picture ended the lock before the display (12d3): $(cat "$LIVE_T/log")" >&2; exit 1; }
      if grep -q "unrecognized option" "$LIVE_T/log"; then echo "swaylock refused -i (12d3)" >&2; exit 1; fi
      echo "ok: the live pictures become -i pairs (unsafe lines skipped), swaylock loads them over the config's image and survives one that cannot load"
    ''}

    # 13. Notification daemon on the mako escape hatch, linen:
    #     the overlay layer (popups
    #     above fullscreen -- mako's own default is `top`, which the
    #     compositor hides), the DND section hiding, and the live look
    #     fragment included first (the look's roles render at apply time
    #     through `scoot-look`'s mako renderer, pinned byte-exact by the
    #     `shipped` Rust gate, linen included -- so the user config
    #     carries no color itself). Keys after the include win.
    grep -F -x "include=~/.local/state/scoot/look/mako" ${notifConf}
    [ "$(sed -n '3p' ${notifConf})" = "include=~/.local/state/scoot/look/mako" ]
    grep -F -x "[mode=do-not-disturb]" ${notifConf}
    grep -F -x "invisible=1" ${notifConf}
    if grep -q "^background-color=" ${notifConf}; then echo "eval-time color in the live config" >&2; exit 1; fi
    if grep -q "urgency=critical" ${notifConf}; then echo "eval-time critical section in the live config" >&2; exit 1; fi
    echo "ok: mako config includes the live look fragment, DND stays"

    # 13b. A daemon setting wins per key (verbatim, leading `#` kept),
    #      a new key lands, and the DND section stays. The look's own
    #      colors stay out (they render into the fragment, not here).
    grep -F -x "include=~/.local/state/scoot/look/mako" ${notifSettingsConf}
    grep -F -x "layer=top" ${notifSettingsConf}
    if grep -q "^layer=overlay$" ${notifSettingsConf}; then echo "overridden default still present" >&2; exit 1; fi
    grep -F -x "anchor=bottom-right" ${notifSettingsConf}
    grep -F -x "background-color=#123456" ${notifSettingsConf}
    grep -F -x "[mode=do-not-disturb]" ${notifSettingsConf}
    if grep -q "urgency=critical" ${notifSettingsConf}; then echo "eval-time critical section beside settings" >&2; exit 1; fi
    echo "ok: daemon settings win per key, the look stays in the fragment"

    # 13c. Opted out (or lookless): no themed leaf at all -- with the
    #      opt-out the settings still apply, so the daemon is theirs.
    #      The DND section stays in both (it is behavior, not theme).
    if grep -q "^background-color=" ${notifTargetOffConf}; then echo "themed leaf present with theming off" >&2; exit 1; fi
    grep -F -x "border-color=#123456" ${notifTargetOffConf}
    grep -F -x "[mode=do-not-disturb]" ${notifTargetOffConf}
    if grep -q "background-color=" ${notifNoLookConf}; then echo "themed leaf present with no look" >&2; exit 1; fi
    if grep -q "urgency=critical" ${notifNoLookConf}; then echo "critical section present with no look" >&2; exit 1; fi
    grep -F -x "layer=overlay" ${notifNoLookConf}
    grep -F -x "[mode=do-not-disturb]" ${notifNoLookConf}
    echo "ok: opting out (or no look) leaves mako unthemed but hiding"

    # 13d. The bar feed on the mako escape hatch: the push table
    #      carries the envelope icon and the DND toggle (the daemon's
    #      own command, absolute, so it works off PATH).
    python3 -c '
    import sys,tomllib
    got = tomllib.load(open(sys.argv[1],"rb"))
    assert got["push"]["notifications"]["icon"] == "○", got["push"]
    assert got["push"]["notifications"]["on-click"]["exec"] == [sys.argv[2], "mode", "-t", "do-not-disturb"], got["push"]
    ' ${notifBarToml} '${leanMako}/bin/makoctl'
    echo "ok: bar push module toggles do-not-disturb"

    # 13d1. The bar feed by default: the bell's table, empty so the
    #       module's own defaults (center click, DND right click, via
    #       the daemon on PATH) stand; no push table beside it.
    python3 -c '
    import sys,tomllib
    got = tomllib.load(open(sys.argv[1],"rb"))
    assert got["bell"]["notifications"] == {}, got.get("bell")
    assert "push" not in got, got
    ' ${hmDeskBarNotifScoot.config.programs.scootbar.configFile}
    echo "ok: default bar bell module opens the center and toggles DND"

    # 13d2. Overridden state icons: the bar's static icon is the custom
      #       idle one (the envelope, back where it was), while the feed
      #       bridge carries the custom unread mark and an empty DND.
      python3 -c '
      import sys,tomllib
      got = tomllib.load(open(sys.argv[1],"rb"))
      assert got["push"]["notifications"]["icon"] == "✉", got["push"]
      ' ${notifIconsBarToml}
    grep -F -q -- "--arg icon_unread '!" ${feedIconsBridge}
    # An empty icon interpolates as two bare quotes: extract the DND
    # value and require it empty (spelling those quotes literally
    # would end this file's own string, so match around them).
    icon_dnd_val="$(grep -o -- "--arg icon_dnd '[^']*'" ${feedIconsBridge} | sed -e "s/^[^']*'//" -e "s/'$//")"
    [ -z "$icon_dnd_val" ] || { echo "want an empty DND icon (13d2), got: $icon_dnd_val"; exit 1; }
    echo "ok: overridden state icons reach the bar and the feed"

      # 13d3. By default the bridge carries the solid dot for unread and
      #       the crescent moon for DND.
      grep -F -q -- "--arg icon_unread '●'" ${feedBridge}
      grep -F -q -- "--arg icon_dnd '☾'" ${feedBridge}
      echo "ok: default state icons ride the feed"

    # 13e. The lean daemon: its runtime closure names no GTK stack
    #      (the `wrapGAppsHook3` weight the profile refuses to ship:
    #      gtk+3, tinysparql, cups, at-spi2-core, avahi). Any of those
    #      names reappearing -- a rebase silently restoring the hook,
    #      say -- fails loudly here.
    if grep -E "gtk\+3|tinysparql|cups|at-spi2|avahi" ${leanMakoClosure}/store-paths; then echo "GTK-stack path in lean mako closure" >&2; exit 1; fi
    echo "ok: lean mako closure carries no GTK stack"

    # 13f. ...while its wrapper still sets what icons need: the pixbuf
    #      loaders cache and an icon theme dir (both gtk-free: the
    #      cache names only gdk-pixbuf and librsvg).
    grep -q "GDK_PIXBUF_MODULE_FILE=" ${leanMako}/bin/mako
    grep -q "hicolor-icon-theme" ${leanMako}/bin/mako
    if grep -E "gtk\+3|tinysparql" ${leanMako}/bin/mako ${leanMako}/bin/makoctl; then echo "GTK-stack reference in lean mako wrapper" >&2; exit 1; fi
    echo "ok: lean mako wrapper sets the pixbuf loaders and the icon theme"

    # 13g. The default state icons are each at most one glyph, and all
    #      in DejaVu Sans (the bar's default font file), so they render
    #      with no symbol font. The icons come from the evaluated
    #      options, not pasted here, so a default no DejaVu ships (or a
    #      two-glyph one) fails loudly here instead of shipping a
    #      missing glyph.
    python3 -c '
    import sys
    from fontTools.ttLib import TTFont
    cmap = TTFont(sys.argv[1]).getBestCmap()
    icons = sys.argv[2:]
    long = [c for c in icons if len(c) > 1]
    assert not long, "state icons longer than one glyph: %s" % long
    missing = ["U+%04X" % ord(c) for c in "".join(icons) if ord(c) not in cmap]
    assert not missing, "state icons missing from DejaVu Sans: %s" % ", ".join(missing)
    ' ${pkgs.dejavu_fonts.minimal}/share/fonts/truetype/DejaVuSans.ttf '${hmNotif.config.programs.scoot.desktop.notifications.bar.icons.idle}' '${hmNotif.config.programs.scoot.desktop.notifications.bar.icons.unread}' '${hmNotif.config.programs.scoot.desktop.notifications.bar.icons.dnd}'
    echo "ok: default state icons are each one glyph in DejaVu Sans"

    # 13h. Theme GTK settings, linen (light): the Adwaita theme,
    #      the icon theme, the look's proportional sans and cursor,
    #      and no dark preference (the bar keeps the mono face; GTK
    #      text is proportional).
    grep -F -x "gtk-theme-name=Adwaita" ${gtkLightConf}
    grep -F -x "gtk-icon-theme-name=Adwaita" ${gtkLightConf}
    grep -F -x "gtk-font-name=Inter 11" ${gtkLightConf}
    grep -F -x "gtk-cursor-theme-name=Mocu" ${gtkLightConf}
    grep -F -x "gtk-cursor-theme-size=24" ${gtkLightConf}
    grep -F -x "gtk-application-prefer-dark-theme=false" ${gtkLightConf}
    echo "ok: GTK settings carry the light look"

    # 13i. ...afterglow (dark): the dark theme and preference.
    grep -F -x "gtk-theme-name=Adwaita-dark" ${gtkDarkConf}
    grep -F -x "gtk-application-prefer-dark-theme=true" ${gtkDarkConf}
    echo "ok: GTK settings carry the dark look"

    # 13j. A theme setting wins per key (verbatim theme name over the
    #      generated one, plus a new key), and a user value wins over
    #      the look (Stylix only themes through the `stylix` look).
    grep -F -x "gtk-theme-name=HighContrast" ${gtkSettingsConf}
    if grep -q "^gtk-theme-name=Adwaita$" ${gtkSettingsConf}; then echo "overridden default still present" >&2; exit 1; fi
    grep -F -x "gtk-xft-hintstyle=hintslight" ${gtkSettingsConf}
    grep -F -x "gtk-xft-hintstyle=hintslight" ${gtkStylixUserConf}
    grep -F -x "gtk-theme-name=Adwaita" ${gtkStylixUserConf}
    echo "ok: theme settings win per key, user over look"

    # 13k. Theme Qt config: the Adwaita style in the look's polarity
    #      (capitalized exactly as the plugin registers it), the icon
    #      theme, and the generated per-look palette beside it (without
    #      both keys the platform theme keeps its default light
    #      palette, which showed a light preview inside dark looks).
    grep -F -x "style=Adwaita" ${qtLightConf}
    grep -F -x "icon_theme=Adwaita" ${qtLightConf}
    grep -F -x "style=Adwaita-Dark" ${qtDarkConf}
    grep -F -x "custom_palette=true" ${qtLightConf}
    grep -F -x "custom_palette=true" ${qtDarkConf}
    grep -F -x "color_scheme_path=~/.config/qt6ct/colors/scoot-look.conf" ${qtLightConf}
    echo "ok: Qt config carries the look's polarity and palette"

    # 13l. Theme fontconfig default: the proportional sans for
    #      sans-serif, the terminal face for monospace -- written as
    #      `match` rules (the `alias` form parsed but registered
    #      nothing: `fc-match` still resolved the system default) --
    #      and well-formed XML (a `--` inside a comment is illegal and
    #      fontconfig refuses the file).
    python3 -c 'import sys,xml.dom.minidom; xml.dom.minidom.parse(sys.argv[1])' ${themeFontsConf}
    grep -F "<string>Inter</string>" ${themeFontsConf}
    grep -F "<string>JetBrains Mono</string>" ${themeFontsConf}
    grep -F 'binding="strong"' ${themeFontsConf}
    # ...each rule only for a generic asked for first (an unqualified
    # test turns an explicit "Arial" into the look's face), with
    # system-ui following the sans.
    grep -F '<test name="family" qual="first"><string>sans-serif</string></test>' ${themeFontsConf}
    grep -F '<test name="family" qual="first"><string>system-ui</string></test>' ${themeFontsConf}
    grep -F '<test name="family" qual="first"><string>monospace</string></test>' ${themeFontsConf}
    if grep -F '<test name="family"><string>' ${themeFontsConf}; then
      echo "FAIL: an unqualified family test hijacks named families" >&2
      exit 1
    fi
    echo "ok: fontconfig defaults to the look's faces"

    # 13l2. The GTK named colors, one accent per look (measured in
    #      13l4 for AA): gold on afterglow instead of Adwaita's
    #      default blue, violet on linen.
    grep -F -x "@define-color accent_bg_color #4b4588;" ${gtkCssLight}
    grep -F -x "@define-color accent_color #4b4588;" ${gtkCssLight}
    grep -F -x "@define-color window_bg_color #f5f1f4;" ${gtkCssLight}
    grep -F -x "@define-color window_fg_color #241f33;" ${gtkCssLight}
    grep -F -x "@define-color accent_bg_color #f2b35c;" ${gtkCssBurst}
    grep -F -x "@define-color accent_color #f2b35c;" ${gtkCssBurst}
    grep -F -x "@define-color accent_fg_color #15131a;" ${gtkCssBurst}
    grep -F -x "@define-color window_bg_color #15131a;" ${gtkCssBurst}
    grep -F -x "@define-color view_bg_color #15131a;" ${gtkCssBurst}
    grep -F -x "@define-color headerbar_bg_color #15131a;" ${gtkCssBurst}
    echo "ok: GTK named colors carry each look's accent"

    # 13l2b. The `:root` vars beside the names: what libadwaita
    #      widgets paint with (names alone rendered stock blue while
    #      dark applied -- the vars route the look through).
    grep -F -x "  --accent-bg-color: #f2b35c;" ${gtkCssBurst}
    grep -F -x "  --accent-fg-color: #15131a;" ${gtkCssBurst}
    grep -F -x "  --window-bg-color: #15131a;" ${gtkCssBurst}
    grep -F -x "  --view-bg-color: #15131a;" ${gtkCssBurst}
    grep -F -x "  --headerbar-bg-color: #15131a;" ${gtkCssBurst}
    grep -F -x "  --accent-bg-color: #4b4588;" ${gtkCssLight}
    grep -F -x "  --window-bg-color: #f5f1f4;" ${gtkCssLight}
    echo "ok: GTK root vars carry each look's accent"

    # 13l3. The Qt color schemes, dark palettes for dark looks and a
    #      light one for the light look (the preview-window mismatch
    #      was a light palette inside a dark style): the window role
    #      is the look's background, the text roles its foreground,
    #      Highlight its accent. Role order is qt6ct 0.11's
    #      `QPalette::ColorRole` (ButtonText=8, Base=9, Window=10 --
    #      verified against its shipped `colors/simple.conf`).
    grep -F -q "[ColorScheme]" ${qtSchemeBurst}
    grep -F -q "active_colors=#ff241f33, #fff5f1f4" ${qtSchemeLight}
    grep -F -q "#ff4b4588, #fff5f1f4" ${qtSchemeLight}
    grep -F -q "active_colors=#fff1efea, #ff15131a" ${qtSchemeBurst}
    grep -F -q "#fff2b35c, #ff15131a" ${qtSchemeBurst}
    grep -F -q "active_colors=#fff1efea, #ff15131a" ${qtSchemeDark}
    echo "ok: Qt schemes carry each look's palette and polarity"

    # 13l4. Contrast, measured from the generated files (WCAG AA: text
    #      4.5, the accent swatch 3.0): window text on window
    #      background, accent text on the accent, and the accent
    #      itself on the background, for every look's `gtk.css`.
    python3 -c '
    import re, sys
    def lum(h):
        r, g, b = (int(h[i:i+2], 16) / 255 for i in (0, 2, 4))
        f = lambda c: c / 12.92 if c <= 0.04045 else ((c + 0.055) / 1.055) ** 2.4
        return 0.2126 * f(r) + 0.7152 * f(g) + 0.0722 * f(b)
    def cr(a, b):
        l1, l2 = lum(a), lum(b)
        hi, lo = max(l1, l2), min(l1, l2)
        return (hi + 0.05) / (lo + 0.05)
    for path in sys.argv[1:]:
        css = open(path).read()
        got = dict(re.findall(r"@define-color (\w+) (#......);", css))
        text = cr(got["window_fg_color"].lstrip("#"), got["window_bg_color"].lstrip("#"))
        on_accent = cr(got["accent_fg_color"].lstrip("#"), got["accent_bg_color"].lstrip("#"))
        accent = cr(got["accent_bg_color"].lstrip("#"), got["window_bg_color"].lstrip("#"))
        assert text >= 4.5, (path, "window text", text)
        assert on_accent >= 4.5, (path, "accent text", on_accent)
        assert accent >= 3.0, (path, "accent swatch", accent)
        print("ok: %s text=%.2f on-accent=%.2f accent=%.2f" % (path.split("/")[-1], text, on_accent, accent))
    ' ${gtkCssLight} ${gtkCssDark} ${gtkCssBurst}
    echo "ok: every look's app colors pass AA"

    # 13l5. The Mocu cursor theme files (`nix/mocu-cursor-theme.nix`,
    #      the same expression both `cursor.package` defaults import):
    #      both theme dirs with their `index.theme`, every canonical
    #      name the compositor looks up (each `CursorIcon`'s own name --
    #      `left_ptr`, `default`, `pointer`, `text`, `wait`,
    #      `progress`, `crosshair`, `not-allowed`, `grab`, `grabbing`,
    #      `all-scroll`, `col-resize`, `row-resize`, every
    #      `n/s/e/w/ne/nw/se/sw/ew/ns/nesw/nwse-resize`, `zoom-in`,
    #      `zoom-out`, `help`, `context-menu`, `alias`, `copy`,
    #      `no-drop`, `cell`, `vertical-text` -- plus the legacy
    #      aliases `hand2`, `xterm`, `watch`, `fleur`,
    #      `sb_h_double_arrow` and the sides/corners), and every file
    #      loadable by libXcursor: `xcur2png` loads through libXcursor
    #      and re-emits an xcursorgen config, so rendering each file
    #      (symlinks resolved first) is the round-trip proof that
    #      `xcursorgen`'s output loads.
    grep -F -x "Name=Mocu" ${mocuTheme.out}/share/icons/Mocu/index.theme
    grep -F -x "Name=Mocu-Black" ${mocuTheme.black}/share/icons/Mocu-Black/index.theme
    for cursor in left_ptr default pointer hand2 text xterm wait watch progress crosshair not-allowed grab grabbing all-scroll col-resize row-resize n-resize s-resize e-resize w-resize ne-resize nw-resize se-resize sw-resize ew-resize ns-resize nesw-resize nwse-resize zoom-in zoom-out help context-menu alias copy no-drop cell vertical-text fleur sb_h_double_arrow move all-resize top_side bottom_side left_side right_side top_left_corner top_right_corner bottom_left_corner bottom_right_corner; do
      test -e "${mocuTheme.out}/share/icons/Mocu/cursors/$cursor" || { echo "white theme missing $cursor" >&2; exit 1; }
      test -e "${mocuTheme.black}/share/icons/Mocu-Black/cursors/$cursor" || { echo "black theme missing $cursor" >&2; exit 1; }
    done
    echo "ok: both Mocu themes carry every canonical and legacy cursor name"
    mkdir -p "$TMPDIR/xcur"
    for cursor in ${mocuTheme.out}/share/icons/Mocu/cursors/* ${mocuTheme.black}/share/icons/Mocu-Black/cursors/*; do
      target=$(readlink -f "$cursor")
      ${pkgs.xcur2png}/bin/xcur2png -q -d "$TMPDIR/xcur" -c "$TMPDIR/xcur/probe.conf" "$target" || { echo "xcur2png refused $cursor" >&2; exit 1; }
    done
    echo "ok: every Mocu cursor file loads through libXcursor"


    # 13m. The look's static app files apply from the flake (foot
    #      palette, starship prompt, Helix config beside its theme,
    #      btop config): each the example's own file, not generated.
    grep -F -q "font=JetBrains Mono:size=10.5" ${themeFootConf}
    grep -F -q "background=f5f1f4" ${themeFootConf}
    grep -F -q 'style = "bold #4B4588"' ${themeStarshipConf}
    grep -F -q 'theme = "scoot-linen"' ${themeHelixConf}
    grep -F -q '"ui.background" = {}' ${themeHelixTheme}
    grep -F -q "theme_background = False" ${themeBtopConf}
    echo "ok: the look's app files apply from the flake"

    # 14. The bar feed, against stub tools (the REAL bridge script from
    #     the module, scenario files below -- `mode`/`list` are what
    #     `makoctl` prints, `bus` what `busctl monitor` prints,
    #     `bar-err`/`bar-code` how `scootbar` answers, `calls` what it
    #     was asked). Every scenario asserts the exit status (bare:
    #     any other status fails the check) and the exact stderr lines.
    export SCOOT_FEED_TEST_DIR="$PWD/feed-test"
    mkdir -p "$SCOOT_FEED_TEST_DIR"
    feed_setup() {
      # $1 mode, $2 mode-code, $3 list, $4 list-code, $5 bar-err, $6 bar-code
      printf '%s' "$1" > "$SCOOT_FEED_TEST_DIR/mode"
      printf '%s' "$2" > "$SCOOT_FEED_TEST_DIR/mode-code"
      printf '%s' "$3" > "$SCOOT_FEED_TEST_DIR/list"
      printf '%s' "$4" > "$SCOOT_FEED_TEST_DIR/list-code"
      printf '%s' "$5" > "$SCOOT_FEED_TEST_DIR/bar-err"
      printf '%s' "$6" > "$SCOOT_FEED_TEST_DIR/bar-code"
      : > "$SCOOT_FEED_TEST_DIR/calls"
      : > "$SCOOT_FEED_TEST_DIR/stderr"
    }

    # 14a. The module not placed: the guidance names the missing
    #      module (not a dead bar), exactly one stderr line, exit 0.
    feed_setup 'default' 0 '[]' 0 'daemon: `notifications` is not placed in this bar (it shows: clock)' 1
    ${feedBridge} 2>"$SCOOT_FEED_TEST_DIR/stderr"
    [ "$(wc -l < "$SCOOT_FEED_TEST_DIR/stderr")" -eq 1 ] || { echo "want exactly one stderr line (14a)"; cat "$SCOOT_FEED_TEST_DIR/stderr"; exit 1; }
    grep -q "no notifications module" "$SCOOT_FEED_TEST_DIR/stderr"
    if grep -q "not running" "$SCOOT_FEED_TEST_DIR/stderr"; then echo "blamed the bar for an unplaced module (14a)" >&2; exit 1; fi
    grep -q '^msg set notifications' "$SCOOT_FEED_TEST_DIR/calls"
    echo "ok: feed names the unplaced module, once"

    # 14b. The bar not running: that is what the line says, once.
    feed_setup 'default' 0 '[]' 0 'scootbar: no scootbar daemon is running for eDP-1 (nothing listens on /run/user/1000/scootbar-eDP-1.sock); start one with `scootbar daemon`' 1
    ${feedBridge} 2>"$SCOOT_FEED_TEST_DIR/stderr"
    [ "$(wc -l < "$SCOOT_FEED_TEST_DIR/stderr")" -eq 1 ] || { echo "want exactly one stderr line (14b)"; cat "$SCOOT_FEED_TEST_DIR/stderr"; exit 1; }
    grep -q "cannot reach the bar" "$SCOOT_FEED_TEST_DIR/stderr"
    echo "ok: feed names the dead bar, once"

    # 14c. Malformed `makoctl list`: counts as empty, never as a
    #      crash -- exit 0, so `Restart=on-failure` does not respawn
    #      into a 2 s crash loop. One warning line; the push shows
    #      the empty bell.
    feed_setup 'default' 0 'this is not json' 0 "" 0
    ${feedBridge} 2>"$SCOOT_FEED_TEST_DIR/stderr"
    [ "$(wc -l < "$SCOOT_FEED_TEST_DIR/stderr")" -eq 1 ] || { echo "want exactly one stderr line (14c)"; cat "$SCOOT_FEED_TEST_DIR/stderr"; exit 1; }
    grep -q "malformed JSON" "$SCOOT_FEED_TEST_DIR/stderr"
    grep -qF '{"text":""}' "$SCOOT_FEED_TEST_DIR/calls"
    echo "ok: malformed list shows empty, no crash loop"

    # 14d. mako gone: the bar is cleared instead of left stale, one
    #      line saying so, exit 0.
    feed_setup "" 1 '[]' 0 "" 0
    ${feedBridge} 2>"$SCOOT_FEED_TEST_DIR/stderr"
    [ "$(wc -l < "$SCOOT_FEED_TEST_DIR/stderr")" -eq 1 ] || { echo "want exactly one stderr line (14d)"; cat "$SCOOT_FEED_TEST_DIR/stderr"; exit 1; }
    grep -q "cleared the bar" "$SCOOT_FEED_TEST_DIR/stderr"
    grep -qF '{"text":""}' "$SCOOT_FEED_TEST_DIR/calls"
    echo "ok: mako gone clears the bar"

    # 14e. `--watch`: losing the bus name clears the bar (the initial
    #      sync pushes the urgent count first). The monitor ending is
    #      exit 1, which is what restarts the feed.
    feed_setup 'default' 0 '[{"urgency": 2}]' 0 "" 0
    printf '%s\n' '{"type":"signal","sender":"org.freedesktop.DBus","path":"/org/freedesktop/DBus","interface":"org.freedesktop.DBus","member":"NameOwnerChanged","payload":{"type":"sss","data":["org.freedesktop.Notifications",":1.5",""]}}' > "$SCOOT_FEED_TEST_DIR/bus"
    if ${feedBridge} --watch 2>"$SCOOT_FEED_TEST_DIR/stderr"; then echo "monitor end should exit 1 (14e)" >&2; exit 1; fi
    grep -qF '"urgent"' "$SCOOT_FEED_TEST_DIR/calls"
    grep -qF '{"text":""}' "$SCOOT_FEED_TEST_DIR/calls"
    grep -q "cleared the bar" "$SCOOT_FEED_TEST_DIR/stderr"
    grep -q "bus monitor ended" "$SCOOT_FEED_TEST_DIR/stderr"
    echo "ok: bus-name loss clears the bar on watch"

    # 14f. `--watch`: a new owner re-syncs (no clear, the state is
    #      fresh from the restarted daemon).
    feed_setup 'default' 0 '[{"urgency": 1}]' 0 "" 0
    printf '%s\n' '{"type":"signal","sender":"org.freedesktop.DBus","path":"/org/freedesktop/DBus","interface":"org.freedesktop.DBus","member":"NameOwnerChanged","payload":{"type":"sss","data":["org.freedesktop.Notifications","",":1.9"]}}' > "$SCOOT_FEED_TEST_DIR/bus"
    if ${feedBridge} --watch 2>"$SCOOT_FEED_TEST_DIR/stderr"; then echo "monitor end should exit 1 (14f)" >&2; exit 1; fi
    [ "$(grep -c '^msg set notifications' "$SCOOT_FEED_TEST_DIR/calls")" = 2 ] || { echo "want initial sync plus re-sync (14f)"; cat "$SCOOT_FEED_TEST_DIR/calls"; exit 1; }
    if grep -q "cleared the bar" "$SCOOT_FEED_TEST_DIR/stderr"; then echo "re-sync cleared instead (14f)" >&2; exit 1; fi
    echo "ok: bus-name gain re-syncs on watch"

    # 14g. `--watch`: a monitor line that is not JSON is skipped,
    #      never fatal (the initial sync still lands).
    feed_setup 'default' 0 '[]' 0 "" 0
    printf '%s\n' 'this is not a bus message' > "$SCOOT_FEED_TEST_DIR/bus"
    if ${feedBridge} --watch 2>"$SCOOT_FEED_TEST_DIR/stderr"; then echo "monitor end should exit 1 (14g)" >&2; exit 1; fi
    [ "$(wc -l < "$SCOOT_FEED_TEST_DIR/stderr")" -eq 1 ] || { echo "want exactly the monitor-ended line (14g)"; cat "$SCOOT_FEED_TEST_DIR/stderr"; exit 1; }
    grep -q "bus monitor ended" "$SCOOT_FEED_TEST_DIR/stderr"
    grep -q '^msg set notifications' "$SCOOT_FEED_TEST_DIR/calls"
    echo "ok: garbage monitor line is skipped"

    # 14h. Unread: the count arrives with the state's icon (a
      #      per-update icon, so it overrides the static idle one while
      #      set) -- exact payload, one line.
      feed_setup 'default' 0 '[{"urgency": 1},{"urgency": 0}]' 0 "" 0
      ${feedBridge} 2>"$SCOOT_FEED_TEST_DIR/stderr"
      grep -qF '{"text":"2","class":"normal","tooltip":"2 notifications -- click to hold them with do-not-disturb","icon":"●"}' "$SCOOT_FEED_TEST_DIR/calls"
      echo "ok: unread count carries the unread icon"

      # 14i. DND: the state's icon rides along too (the crescent moon by
      #      default), beside the held count.
      feed_setup 'do-not-disturb' 0 '[{"urgency": 1}]' 0 "" 0
      ${feedBridge} 2>"$SCOOT_FEED_TEST_DIR/stderr"
      grep -qF '{"text":"DND 1","class":"muted","tooltip":"1 notifications held by do-not-disturb -- click to let them through","icon":"☾"}' "$SCOOT_FEED_TEST_DIR/calls"
      echo "ok: DND carries the DND icon"

      # 14j. Idle: no icon key at all (the static idle icon shows, set
      #      beside the module -- nothing to override it with).
      feed_setup 'default' 0 '[]' 0 "" 0
      ${feedBridge} 2>"$SCOOT_FEED_TEST_DIR/stderr"
      grep -qF '{"text":""}' "$SCOOT_FEED_TEST_DIR/calls"
      if grep -q '"icon"' "$SCOOT_FEED_TEST_DIR/calls"; then echo "idle payload names an icon (14j)"; cat "$SCOOT_FEED_TEST_DIR/calls"; exit 1; fi
      echo "ok: idle names no icon"

      # 14k. Overridden icons: the custom unread mark rides the count...
      feed_setup 'default' 0 '[{"urgency": 0}]' 0 "" 0
      ${feedIconsBridge} 2>"$SCOOT_FEED_TEST_DIR/stderr"
      grep -qF '{"text":"1","class":"normal","tooltip":"1 notifications -- click to hold them with do-not-disturb","icon":"!"}' "$SCOOT_FEED_TEST_DIR/calls"
      echo "ok: overridden unread icon rides the count"

      # 14l. ...and an empty DND icon stays out of the payload (the DND
      #      text alone).
      feed_setup 'do-not-disturb' 0 '[]' 0 "" 0
      ${feedIconsBridge} 2>"$SCOOT_FEED_TEST_DIR/stderr"
      grep -qF '{"text":"DND","class":"muted","tooltip":"do-not-disturb is on -- click to let notifications through"}' "$SCOOT_FEED_TEST_DIR/calls"
      if grep -q '"icon"' "$SCOOT_FEED_TEST_DIR/calls"; then echo "empty DND icon leaked into the payload (14l)"; cat "$SCOOT_FEED_TEST_DIR/calls"; exit 1; fi
      echo "ok: empty DND icon stays out of the payload"

    # 15. Keymap content: the rendered `[binds]` carries the
    #     twenty-three profile binds (the sigils -- `@...@`, `%`, `+` --
    #     intact through TOML; the notification binds through mako's
    #     absolute path, the daemon, the clipboard slot, the launcher
    #     slot and the capture slot being on with the profile -- the
    #     picker, both launcher binds and the three capture binds
    #     through their own scripts -- and the volume, brightness and
    #     mic-mute binds through the audio slot's scripts, on with the
    #     profile too),
    #     and with every slot on all twenty-three (slot scripts as store
    #     paths). No `wofi` anywhere: the launcher child reconciled the
    #     old default. The launcher binds stay plain strings (never
    #     repeat, never allowed while locked -- unlike the hardware
    #     tables above).
    python3 -c '
    import sys,tomllib
    got = tomllib.load(open(sys.argv[1],"rb"))["binds"]
    assert len(got) == 23, got.keys()
    assert "wofi" not in open(sys.argv[1]).read(), "wofi default left in [binds]"
    vol = got["XF86AudioRaiseVolume"]
    assert vol["action"].endswith("/bin/scoot-volume sink-up"), vol
    assert vol["repeat"] is True and vol["allow_when_locked"] is True, vol
    assert got["XF86AudioMute"]["action"].endswith("/bin/scoot-volume sink-mute"), got["XF86AudioMute"]
    assert got["XF86AudioMicMute"]["action"].endswith("/bin/scoot-volume mic-mute"), got["XF86AudioMicMute"]
    bri = got["XF86MonBrightnessUp"]
    assert bri["action"].endswith("/bin/scoot-brightness up"), bri
    assert bri["repeat"] is True and bri["allow_when_locked"] is True, bri
    assert got["super+escape"].endswith("/bin/scoot-lock"), got["super+escape"]
    assert isinstance(got["super+v"], str), got["super+v"]
    assert "/bin/scoot-clipboard-pick" in got["super+v"], got["super+v"]
    assert isinstance(got["super+d"], str), got["super+d"]
    assert "/bin/scoot-launcher" in got["super+d"], got["super+d"]
    assert "--list-executables-in-path" not in got["super+d"], got["super+d"]
    assert isinstance(got["ctrl+alt+space"], str), got["ctrl+alt+space"]
    assert got["ctrl+alt+space"].endswith("/bin/scoot-launcher --list-executables-in-path"), got["ctrl+alt+space"]
    assert got["super+n"].startswith("spawn ") and got["super+n"].endswith("scootnotify msg dismiss --all"), got["super+n"]
    assert got["super+shift+n"].endswith("scootnotify msg dnd toggle"), got["super+shift+n"]
    assert got["super+ctrl+n"].endswith("scootnotify msg restore"), got["super+ctrl+n"]
    assert isinstance(got["print"], str), got["print"]
    assert "/bin/scoot-capture-output" in got["print"], got["print"]
    assert isinstance(got["shift+print"], str), got["shift+print"]
    assert "/bin/scoot-capture-region" in got["shift+print"], got["shift+print"]
    assert isinstance(got["ctrl+print"], str), got["ctrl+print"]
    assert "/bin/scoot-capture-clipboard" in got["ctrl+print"], got["ctrl+print"]
    assert isinstance(got["super+w"], str), got["super+w"]
    assert got["super+w"].endswith("/bin/scoot-network-pick pick"), got["super+w"]
    assert isinstance(got["super+b"], str), got["super+b"]
    assert got["super+b"].endswith("/bin/scoot-bluetooth-pick pick"), got["super+b"]
    ' ${keysToml}
    python3 -c '
    import sys,tomllib
    got = tomllib.load(open(sys.argv[1],"rb"))["binds"]
    assert len(got) == 23, got.keys()
    assert "wofi" not in open(sys.argv[1]).read(), "wofi default left in [binds]"
    assert "/bin/scoot-launcher" in got["super+d"] and "--list-executables-in-path" not in got["super+d"], got["super+d"]
    assert got["ctrl+alt+space"].endswith("/bin/scoot-launcher --list-executables-in-path"), got["ctrl+alt+space"]
    assert got["super+n"].endswith("scootnotify msg dismiss --all"), got["super+n"]
    assert "/bin/scoot-clipboard-pick" in got["super+v"], got["super+v"]
    assert "/bin/scoot-volume sink-up" in got["XF86AudioRaiseVolume"]["action"], got["XF86AudioRaiseVolume"]
    assert "/bin/scoot-brightness up" in got["XF86MonBrightnessUp"]["action"], got["XF86MonBrightnessUp"]
    assert "/bin/scoot-capture-output" in got["print"], got["print"]
    assert "/bin/scoot-capture-region" in got["shift+print"], got["shift+print"]
    assert "/bin/scoot-capture-clipboard" in got["ctrl+print"], got["ctrl+print"]
    assert got["super+w"].endswith("/bin/scoot-network-pick pick"), got["super+w"]
    assert got["super+b"].endswith("/bin/scoot-bluetooth-pick pick"), got["super+b"]
    ' ${keysSlotsToml}
    # No `wofi` default left in the modules either (a dangling default
    # that spawns nothing): `clipboard-cliphist.nix` still names it
    # once, as the rejected picker fat the lean package drops -- that
    # comment is documentation, not a default, so it is excluded here.
    if grep -rn "wofi" ${./modules} | grep -v "clipboard-cliphist.nix"; then echo "wofi default left in nix/modules" >&2; exit 1; fi
    echo "ok: rendered [binds] carries the keymap (twenty-three with the daemon and the slots)"

    # 16. Clipboard slot content: the idle policy's lock lines carry
    #     the wipe (absolute cliphist path, before the locker, on both
    #     lock paths); with the slot off the lock lines stay wipe-free;
    #     the picker is themed by the look (linen roles as fuzzel
    #     CLI colors, opaque), unthemed without a look or opted out;
    #     the store entry bounds the history and guards the lock; the
    #     lean manager carries no picker fat.
    grep -F "lock '${leanClip}/bin/cliphist wipe; ${idleDefaultLocker}'" ${idleConf}
    grep -F "before-sleep '${leanClip}/bin/cliphist wipe; ${idleDefaultLocker} --before-sleep'" ${idleConf}
    echo "ok: the lock lines wipe the history before the locker"
    if grep -q cliphist <<<"$(grep -F "lock '" ${idleClipOffConf})"; then echo "wipe present with the slot off" >&2; exit 1; fi
    grep -F "lock '${idleClipOffLocker}'" ${idleClipOffConf}
    echo "ok: with the slot off the lock lines stay wipe-free"

    # 16b. The picker on the fuzzel escape hatch, linen: the look's
    #      roles as fuzzel colors (opaque `rrggbbaa`), the dmenu contract
    #      flags, the lock probe, and the byte-exact restore (temp file,
    #      never command substitution -- which would strip trailing
    #      newlines).
    grep -F -q -- "--background-color=f5f1f4ff" ${clipPickerThemed}
    grep -F -q -- "--text-color=241f33ff" ${clipPickerThemed}
    grep -F -q -- "--border-color=4b4588ff" ${clipPickerThemed}
    grep -F -q -- "--selection-color=4b4588ff" ${clipPickerThemed}
    grep -F -q -- "--selection-text-color=f5f1f4ff" ${clipPickerThemed}
    grep -F -q -- "--match-color=3d3875ff" ${clipPickerThemed}
    grep -F -q -- "--prompt-color=241f33ff" ${clipPickerThemed}
    grep -F -q -- "--dmenu --prompt='clipboard: ' --no-run-if-empty --only-match" ${clipPickerThemed}
    grep -F -q 'look/fuzzel.ini' ${clipPickerThemed}
    grep -q '^scoot_fuzzel_look_flags()' ${clipPickerThemed}
    grep -F -q 'scoot_fuzzel_look_flags "$look_ini"' ${clipPickerThemed}
    if grep -F -q -- '--config "$look_ini"' ${clipPickerThemed}; then echo "--config in the picker (the user's config would be replaced)" >&2; exit 1; fi
    grep -F -q "clipboard_unlocked" ${clipPickerThemed}
    grep -F -q "msg locked" ${clipPickerThemed}
    grep -F -q 'wl-copy <"$tmp"' ${clipPickerThemed}
    if grep -F -q 'wl-copy <<<' ${clipPickerThemed}; then echo "here-string restore (strips newlines)" >&2; exit 1; fi
    echo "ok: the picker carries the look, the dmenu contract and the lock probe"

    # 16c. Lookless (or opted out): no themed flag at all -- the probe
    #      and the dmenu contract stay (behavior, not theme).
    if grep -q -- "--background-color=" ${clipPickerNoLook}; then echo "themed flag present with no look" >&2; exit 1; fi
    grep -F -q -- "--dmenu --prompt='clipboard: '" ${clipPickerNoLook}
    grep -F -q "clipboard_unlocked" ${clipPickerNoLook}
    if grep -q -- "--background-color=" ${clipPickerTargetOff}; then echo "themed flag present with theming off" >&2; exit 1; fi
    grep -F -q "clipboard_unlocked" ${clipPickerTargetOff}
    echo "ok: opting out (or no look) leaves the menu unthemed but guarded"

    # 16c2. afterglow: the match highlight is its palette's `hover`
    #       (the sun's pale halo `f8cd8e`), not the accent.
    grep -F -q -- "--background-color=15131aff" ${clipPickerBurst}
    grep -F -q -- "--match-color=f8cd8eff" ${clipPickerBurst}
    echo "ok: the match highlight is the look's hover"

    # 16d. The store entry: the lock probe first (fail-open without
    #      IPC, so a broken probe costs the lock guarantee rather than
    #      the history), then the bounded store (oldest dropped first
    #      past the cap).
    grep -F -q "clipboard_unlocked" ${clipEntry}
    grep -F -q "msg locked" ${clipEntry}
    grep -F -q -- "-max-items 100 store" ${clipEntry}
    if grep -q -- "-db-path" ${clipEntry}; then echo "db flag present with the default db" >&2; exit 1; fi
    grep -F -q -- "-max-items 250 store" ${clipBoundsEntry}
    grep -F -q -- "-db-path '/home/scoot-test/.cache/cliphist-test/db'" ${clipBoundsEntry}
    echo "ok: the store entry guards the lock and bounds the history"

    # 16d2. One moved db: the store entry, the picker (`list` and
    #       `decode`) and the lock wipe all name the same absolute path
    #       (the eval refusal above is what keeps a `~` or spaced path
    #       from reaching these lines naming different files).
    grep -F -q -- "-db-path '/home/scoot-test/.cache/cliphist-test/db' list" ${clipBoundsPicker}
    grep -F -q -- "-db-path '/home/scoot-test/.cache/cliphist-test/db' decode" ${clipBoundsPicker}
    grep -F "lock '${leanClip}/bin/cliphist -db-path '/home/scoot-test/.cache/cliphist-test/db' wipe; " ${idleClipBoundsConf}
    echo "ok: the store, the picker and the wipe name the same db"

    # 16e. The lean manager: its runtime closure names no picker fat
    #      (the contrib scripts' weight the profile refuses to ship:
    #      wofi and fuzzel, fzf and chafa, gtk+3 and its
    #      tinysparql/cups/at-spi2 train, perl, resvg). Any of those
    #      names reappearing -- a rebase silently restoring the
    #      scripts, say -- fails loudly here.
    if grep -E "wofi|fuzzel|fzf|chafa|gtk\+3|tinysparql|cups|at-spi2|avahi|resvg|perl-5" ${leanClipClosure}/store-paths; then echo "picker fat in lean cliphist closure" >&2; exit 1; fi
    echo "ok: lean cliphist closure carries no picker fat"

    # 17. The store entry and the picker, against stub tools (the REAL
    #     scripts from the modules, scenario files below -- `list` is
    #     what `cliphist list` prints, `pick`/`pick-code` how `fuzzel`
    #     answers, `decode-bytes`/`decode-code` how `cliphist decode`
    #     answers, `locked-code`/`locked-value` how the lock probe's
    #     `scoot` answers, `calls` what `cliphist` was asked,
    #     `menu-input` what the menu was offered, `pasted` what
    #     `wl-copy` received). Every scenario asserts the exit status
    #     and the exact resulting files.
    export SCOOT_CLIP_TEST_DIR="$PWD/clip-test"
    mkdir -p "$SCOOT_CLIP_TEST_DIR"
    clip_setup() {
      # $1 locked-code, $2 locked-value
      printf '%s' "$1" > "$SCOOT_CLIP_TEST_DIR/locked-code"
      printf '%s' "$2" > "$SCOOT_CLIP_TEST_DIR/locked-value"
      : > "$SCOOT_CLIP_TEST_DIR/calls"
      : > "$SCOOT_CLIP_TEST_DIR/menu-input"
      rm -f "$SCOOT_CLIP_TEST_DIR/pasted"
    }

    # 17a. Unlocked copy: the entry stores (argv, sensitivity and bytes
    #      all land in the call log), exit 0.
    clip_setup 0 false
    printf 'hello' > "$SCOOT_CLIP_TEST_DIR/stdin"
    printf 'data' > "$SCOOT_CLIP_TEST_DIR/state"
    CLIPBOARD_STATE="$(cat "$SCOOT_CLIP_TEST_DIR/state")" ${clipStoreEntry} < "$SCOOT_CLIP_TEST_DIR/stdin"
    grep -q "store-argv:.*store state:data" "$SCOOT_CLIP_TEST_DIR/calls"
    grep -q "^hello$" "$SCOOT_CLIP_TEST_DIR/calls"
    echo "ok: unlocked copy stores with its bytes and sensitivity"

    # 17b. Sensitive copy: the wrapper passes it through (cliphist
    #      itself skips the store -- pinned by its upstream suite and
    #      proved live with `wl-copy --sensitive`; the wrapper must not
    #      second-guess the state).
    clip_setup 0 false
    printf 's3cret' > "$SCOOT_CLIP_TEST_DIR/stdin"
    CLIPBOARD_STATE="sensitive" ${clipStoreEntry} < "$SCOOT_CLIP_TEST_DIR/stdin"
    grep -q "store-argv:.*store state:sensitive" "$SCOOT_CLIP_TEST_DIR/calls"
    echo "ok: sensitive copy reaches the store entry untouched"

    # 17c. Locked copy: nothing recorded, exit 0 (refuse-while-locked).
    clip_setup 0 true
    printf 'while-locked' > "$SCOOT_CLIP_TEST_DIR/stdin"
    CLIPBOARD_STATE="data" ${clipStoreEntry} < "$SCOOT_CLIP_TEST_DIR/stdin"
    [ ! -s "$SCOOT_CLIP_TEST_DIR/calls" ] || { echo "locked copy recorded"; cat "$SCOOT_CLIP_TEST_DIR/calls"; exit 1; }
    echo "ok: locked copy records nothing"

    # 17d. No IPC (no compositor yet): fail open and store, exit 0 -- a
    #      broken probe costs the lock guarantee, never the history.
    clip_setup 1 false
    printf 'no-ipc' > "$SCOOT_CLIP_TEST_DIR/stdin"
    CLIPBOARD_STATE="data" ${clipStoreEntry} < "$SCOOT_CLIP_TEST_DIR/stdin"
    grep -q "store-argv:.*store" "$SCOOT_CLIP_TEST_DIR/calls"
    echo "ok: without IPC the entry stores (fail-open)"

    # 17e. Both selections share the one entry (and so the one
    #      history): the primary unit runs the same script.
    [ "${clipPrimaryEntry}" = "${clipStoreEntry}" ]
    echo "ok: clipboard and primary share one history"

    # 17f. Pick the second of three: the menu is offered the whole
    #      list, `wl-copy` receives the decoded bytes byte-exact
    #      (trailing newlines intact -- the tempfile restore, not
    #      command substitution), exit 0.
    clip_setup 0 false
    printf '1\tfirst\n2\tsecond\n3\tthird\n' > "$SCOOT_CLIP_TEST_DIR/list"
    printf '2\tsecond' > "$SCOOT_CLIP_TEST_DIR/pick"
    printf '0' > "$SCOOT_CLIP_TEST_DIR/pick-code"
    printf 'SECOND-BYTES\nwith newline\n\n' > "$SCOOT_CLIP_TEST_DIR/decode-bytes"
    printf '0' > "$SCOOT_CLIP_TEST_DIR/decode-code"
    ${clipPicker}
    cmp "$SCOOT_CLIP_TEST_DIR/decode-bytes" "$SCOOT_CLIP_TEST_DIR/pasted"
    cmp "$SCOOT_CLIP_TEST_DIR/list" "$SCOOT_CLIP_TEST_DIR/menu-input"
    echo "ok: picking restores the decoded bytes exactly"

    # 17g. Cancelled pick (Escape): exit 0, the clipboard untouched (no
    #      `wl-copy` call at all -- with empty stdin it would *clear*
    #      the selection).
    clip_setup 0 false
    printf '1\tfirst\n' > "$SCOOT_CLIP_TEST_DIR/list"
    : > "$SCOOT_CLIP_TEST_DIR/pick"
    printf '1' > "$SCOOT_CLIP_TEST_DIR/pick-code"
    ${clipPicker}
    [ ! -e "$SCOOT_CLIP_TEST_DIR/pasted" ] || { echo "cancel cleared the clipboard"; exit 1; }
    if grep -q "decode-argv" "$SCOOT_CLIP_TEST_DIR/calls"; then echo "cancel decoded"; exit 1; fi
    echo "ok: a cancelled pick touches nothing"

    # 17h. Wiped mid-pick (the lock landed between list and decode):
    #      exit 0, the clipboard untouched.
    clip_setup 0 false
    printf '1\tfirst\n' > "$SCOOT_CLIP_TEST_DIR/list"
    printf '1\tfirst' > "$SCOOT_CLIP_TEST_DIR/pick"
    printf '0' > "$SCOOT_CLIP_TEST_DIR/pick-code"
    : > "$SCOOT_CLIP_TEST_DIR/decode-bytes"
    printf '1' > "$SCOOT_CLIP_TEST_DIR/decode-code"
    ${clipPicker}
    [ ! -e "$SCOOT_CLIP_TEST_DIR/pasted" ] || { echo "wiped pick pasted"; exit 1; }
    echo "ok: a pick wiped mid-flight pastes nothing"

    # 17i. Locked pick: refused naming the lock, exit 1, the clipboard
    #      untouched (the compositor suppresses the bind already; this
    #      covers a manual run).
    clip_setup 0 true
    printf '1\tfirst\n' > "$SCOOT_CLIP_TEST_DIR/list"
    printf '1\tfirst' > "$SCOOT_CLIP_TEST_DIR/pick"
    printf '0' > "$SCOOT_CLIP_TEST_DIR/pick-code"
    if ${clipPicker} 2>"$SCOOT_CLIP_TEST_DIR/stderr"; then echo "locked pick succeeded" >&2; exit 1; fi
    grep -q "locked" "$SCOOT_CLIP_TEST_DIR/stderr"
    [ ! -e "$SCOOT_CLIP_TEST_DIR/pasted" ] || { echo "locked pick pasted"; exit 1; }
    echo "ok: a locked pick is refused"

    # 18. The documented standalone desktop (site/desktop/index.md's
    #     home.nix snippet) carries no look values in its compositor
    #     file (the declared default renders at build time into the
    #     catalog, pinned at evaluation above).
    python3 -c '
    import sys,tomllib
    got = tomllib.load(open(sys.argv[1],"rb"))
    assert "appearance" not in got, got
    assert "wallpaper" not in got, got
    ' ${hmDocsDesktopToml}
    echo "ok: documented home-manager desktop leaves the compositor config alone"

    # 19. Launcher slot content on the fuzzel escape hatch: the wrapper
    #     script runs that fuzzel by absolute store path (the one fuzzel the
    #     picker themes: same derivation, no second copy), on the
    #     `overlay` layer (above fullscreen -- fuzzel's own default is
    #     `top`, which the compositor hides under a fullscreen window),
    #     themed by the look (linen roles as fuzzel colors, opaque
    #     -- the same seven leaves the picker carries, one menu one
    #     palette), passing extra args through (which is what carries
    #     the run bind's `--list-executables-in-path`).
    grep -F -q -- "${pkgs.fuzzel}/bin/fuzzel --layer=overlay" ${launchThemed}
    grep -F -q -- "--background-color=f5f1f4ff" ${launchThemed}
    grep -F -q -- "--text-color=241f33ff" ${launchThemed}
    grep -F -q -- "--border-color=4b4588ff" ${launchThemed}
    grep -F -q -- "--selection-color=4b4588ff" ${launchThemed}
    grep -F -q -- "--selection-text-color=f5f1f4ff" ${launchThemed}
    grep -F -q -- "--match-color=3d3875ff" ${launchThemed}
    grep -F -q -- "--prompt-color=241f33ff" ${launchThemed}
    grep -F -q -- '"$@"' ${launchThemed}
    grep -F -q 'look/fuzzel.ini' ${launchThemed}
    grep -q '^scoot_fuzzel_look_flags()' ${launchThemed}
    grep -F -q 'scoot_fuzzel_look_flags "$look_ini"' ${launchThemed}
    if grep -F -q -- '--config "$look_ini"' ${launchThemed}; then echo "--config in the launcher (the user's config would be replaced)" >&2; exit 1; fi
    if grep -q -- "--dmenu" ${launchThemed}; then echo "dmenu flag in the launcher script" >&2; exit 1; fi
    if grep -q "clipboard_unlocked" ${launchThemed}; then echo "lock probe in the launcher script" >&2; exit 1; fi
    echo "ok: the launcher runs fuzzel on overlay, themed, passing args through"

    # 19b. Every look themes it (linen above; afterglow here: each
    #      background role as its opaque flag).
    grep -F -q -- "--background-color=15131aff" ${launchBurst}
    grep -F -q -- "--text-color=f1efeaff" ${launchBurst}
    grep -F -q -- "--match-color=f8cd8eff" ${launchBurst}
    echo "ok: both shipped looks theme the launcher"

    # 19c. Lookless (or opted out): no themed flag at all -- the
    #      layer and the passthrough stay (behavior, not theme), and
    #      fuzzel's own colors stand.
    if grep -q -- "--background-color=" ${launchNoLook}; then echo "themed flag present with no look" >&2; exit 1; fi
    grep -F -q -- "${pkgs.fuzzel}/bin/fuzzel --layer=overlay" ${launchNoLook}
    grep -F -q -- '"$@"' ${launchNoLook}
    if grep -q -- "--background-color=" ${launchTargetOff}; then echo "themed flag present with theming off" >&2; exit 1; fi
    grep -F -q -- "${pkgs.fuzzel}/bin/fuzzel --layer=overlay" ${launchTargetOff}
    echo "ok: opting out (or no look) leaves fuzzel unthemed but layered"

    # 19e. The default (`desktop.launcher.daemon = "scootlaunch"`,
    #      spelled out or not): the wrapper execs scootlaunch on the
    #      overlay layer with no color flags (the look arrives through
    #      the layer), passing extra args through for the run bind --
    #      and no fuzzel remains. The profile default renders
    #      byte-identical to the explicit switch (the same store path
    #      out of `slotScriptBin`, not just the same shape).
    grep -F -q -- "${fakeLaunchScoot}/bin/scootlaunch --layer=overlay" ${launchScoot}
    grep -F -q -- '"$@"' ${launchScoot}
    if grep -q -- "--background-color=" ${launchScoot}; then echo "color flag in the scootlaunch wrapper" >&2; exit 1; fi
    if grep -q "scoot_fuzzel_look_flags" ${launchScoot}; then echo "fuzzel look helper in the scootlaunch wrapper" >&2; exit 1; fi
    if grep -q "fuzzel" ${launchScoot}; then echo "fuzzel in the scootlaunch wrapper" >&2; exit 1; fi
    # The clipboard picker through scootlaunch's dmenu, the lock guard
    # staying, with no color flags either way.
    grep -F -q -- "${fakeLaunchScoot}/bin/scootlaunch --dmenu --prompt='clipboard: ' --no-run-if-empty --only-match" ${clipPickerScoot}
    grep -q "clipboard_unlocked" ${clipPickerScoot}
    if grep -q -- "--background-color=" ${clipPickerScoot}; then echo "color flag in the scootlaunch picker" >&2; exit 1; fi
    if grep -q "scoot_fuzzel_look_flags" ${clipPickerScoot}; then echo "fuzzel look helper in the scootlaunch picker" >&2; exit 1; fi
    # Both pickers through scootlaunch's dmenu (the SCOOTLAUNCH branch
    # of the shared menu helper, no color flags), naming the same
    # binary the launcher runs.
    grep -F -q -- "SCOOTLAUNCH=1" ${netPickScoot}
    grep -F -q -- "SCOOTLAUNCH=1" ${bluePickScoot}
    grep -F -q -- "${fakeLaunchScoot}/bin/scootlaunch" ${netPickScoot}
    grep -F -q -- "${fakeLaunchScoot}/bin/scootlaunch" ${bluePickScoot}
    grep -F -q -- '"$MENU" "$@"' ${netPickScoot}
    grep -F -q -- '"$MENU" "$@"' ${bluePickScoot}
    grep -F -q -- '[ "$SCOOTLAUNCH" = "1" ]' ${netPickScoot}
    grep -F -q -- '[ "$SCOOTLAUNCH" = "1" ]' ${bluePickScoot}
    grep -F -q -- "THEME='''" ${netPickScoot}
    grep -F -q -- "THEME='''" ${bluePickScoot}
    echo "ok: the switch runs the launcher and every menu through scootlaunch, unflagged"
    # The profile default renders the same scripts (byte-identical
    # store paths: the same derivation text, not just the same shape).
    [ "${slotScriptBin hmLaunch "scoot-launcher"}" = "${launchScoot}" ]
    [ "${slotScriptBin hmLaunch "scoot-clipboard-pick"}" = "${clipPickerScoot}" ]
    [ "${slotScriptBin hmApps "scoot-network-pick"}" = "${netPickScoot}" ]
    [ "${slotScriptBin hmApps "scoot-bluetooth-pick"}" = "${bluePickScoot}" ]
    [ "${hmCapture.config.xdg.configFile."xdg-desktop-portal-wlr/scoot".source}" = "${captureScoot}" ]
    echo "ok: the profile default renders byte-identical to the explicit switch"

    ${lib.optionalString isLinux ''
      # 19d. The user's own fuzzel config survives a swap: with a live
      #      look applied no call site passes a config-file flag (that
      #      flag replaces the user's config -- pinned above per script),
      #      and the live colors travel as CLI flags read out of the look
      #      file at launch. The one shared helper, extracted here from
      #      the launcher itself, over a fixture user config the real
      #      fuzzel validates: the file fuzzel will read at launch, since
      #      nothing redirects it elsewhere.
      export FZ_T="$PWD/fuzz-test"
      rm -rf "$FZ_T"
      mkdir -p "$FZ_T/home/.config/fuzzel" "$FZ_T/state/scoot/look"
      printf '%s\n' "[main]" "font=DejaVu Sans:size=11" "lines=20" "width=45" "launch-prefix=footclient --" "terminal=footclient" "" "[colors]" "background=111111ff" > "$FZ_T/home/.config/fuzzel/fuzzel.ini"
      printf '%s\n' "[colors]" "background=1f1f28ff" "text=dcd7baff" "prompt=dcd7baff" "match=c0a36eff" "selection=c0a36eff" "selection-text=1f1f28ff" "border=c0a36eff" > "$FZ_T/state/scoot/look/fuzzel.ini"
      sed -n '/^scoot_fuzzel_look_flags()/,/^}/p' ${launchThemed} > "$FZ_T/flags.sh"
      . "$FZ_T/flags.sh"
      flags=$(scoot_fuzzel_look_flags "$FZ_T/state/scoot/look/fuzzel.ini")
      want=" --background-color=1f1f28ff --text-color=dcd7baff --prompt-color=dcd7baff --match-color=c0a36eff --selection-color=c0a36eff --selection-text-color=1f1f28ff --border-color=c0a36eff"
      [ "$flags" = "$want" ] || { echo "helper gave '$flags', want '$want' (19d)" >&2; exit 1; }
      # Nothing usable without a look file: the eval-time flags stand.
      [ -z "$(scoot_fuzzel_look_flags "$FZ_T/state/scoot/look/missing")" ] || { echo "flags without a look file (19d)" >&2; exit 1; }
      printf '%s\n' "[colors]" "background=ZZZZZZZZ" > "$FZ_T/state/scoot/look/broken.ini"
      [ -z "$(scoot_fuzzel_look_flags "$FZ_T/state/scoot/look/broken.ini")" ] || { echo "flags from a broken look file (19d)" >&2; exit 1; }
      export HOME="$FZ_T/home" XDG_CONFIG_HOME="$FZ_T/home/.config"
      ${pkgs.fuzzel}/bin/fuzzel --check-config --config "$HOME/.config/fuzzel/fuzzel.ini" || { echo "the user config does not validate (19d)" >&2; exit 1; }
      # Without any flag fuzzel finds the same file by search: the
      # user's [main] is what a launch reads.
      ${pkgs.fuzzel}/bin/fuzzel --check-config || { echo "the user config is not what fuzzel finds (19d)" >&2; exit 1; }
      # ...and a broken user file fails the same check: the file is
      # really consulted, not bypassed.
      printf '%s\n' "[main]" "font=DejaVu Sans:size=11" "" "[colors]" "background=ZZZZZZZZ" > "$HOME/.config/fuzzel/fuzzel.ini"
      if ${pkgs.fuzzel}/bin/fuzzel --check-config 2>/dev/null; then echo "a broken user config validates (19d)" >&2; exit 1; fi
      echo "ok: the user's [main] survives a swap, the live colors arrive as flags"
    ''}

    # 20. Capture slot content on the fuzzel escape hatch: the per-desktop
    #     chooser file xdpw reads first -- a dmenu ask through a wrapper
    #     script (a bare store path: xdpw's inih config reader cuts 200+
    #     character lines mid-flag, so the theme travels inside the
    #     script, where no line limit applies), capped at 30 fps, with
    #     no fixed output beside a picker. The script runs that fuzzel
    #     by absolute store path, themed by the look
    #     (linen roles as fuzzel colors, opaque -- the same
    #     seven leaves the launcher carries, one menu one palette).
    grep -F -q -- "[screencast]" ${captureThemed}
    grep -F -q -- "chooser_type=dmenu" ${captureThemed}
    grep -F -q -- "chooser_cmd=" ${captureThemed}
    grep -F -q -- "max_fps=30" ${captureThemed}
    if grep -q -- "output_name" ${captureThemed}; then echo "output_name present beside a chooser" >&2; exit 1; fi
    chooserScript=$(grep '^chooser_cmd=' ${captureThemed} | cut -d= -f2-)
    grep -F -q -- "${pkgs.fuzzel}/bin/fuzzel --dmenu --prompt='Share: '" "''${chooserScript}"
    grep -F -q -- "--background-color=f5f1f4ff" "''${chooserScript}"
    grep -F -q -- "--text-color=241f33ff" "''${chooserScript}"
    grep -F -q -- "--selection-color=4b4588ff" "''${chooserScript}"
    grep -F -q 'look/fuzzel.ini' "''${chooserScript}"
    grep -q '^scoot_fuzzel_look_flags()' "''${chooserScript}"
    grep -F -q 'scoot_fuzzel_look_flags "$look_ini"' "''${chooserScript}"
    if grep -F -q -- '--config "$look_ini"' "''${chooserScript}"; then echo "--config in the chooser (the user's config would be replaced)" >&2; exit 1; fi
    echo "ok: the chooser is a themed dmenu list at 30 fps"

    # 20b. Lookless (or opted out): the menu and the behavior stay,
    #      the theme leaves -- and the slurp pickers stay unthemed
    #      there too (no look to theme from: the region script
    #      carries no color flags).
    if grep -q -- "--background-color=" ${captureNoLook}; then echo "themed flag present with no look" >&2; exit 1; fi
    grep -F -q -- "chooser_type=dmenu" ${captureNoLook}
    chooserNoLook=$(grep '^chooser_cmd=' ${captureNoLook} | cut -d= -f2-)
    grep -F -q -- "${pkgs.fuzzel}/bin/fuzzel --dmenu" "''${chooserNoLook}"
    if grep -q -- "--background-color=" "''${chooserNoLook}"; then echo "themed flag present with no look" >&2; exit 1; fi
    if grep -q -- "--background-color=" ${captureTargetOff}; then echo "themed flag present with theming off" >&2; exit 1; fi
    grep -F -q -- "chooser_type=dmenu" ${captureTargetOff}
    if grep -q -- " -c '" ${captureRegionNoLook}; then echo "slurp color flag present with no look" >&2; exit 1; fi
    grep -F -q -- "${pkgs.slurp}/bin/slurp" ${captureRegionNoLook}
    echo "ok: opting out (or no look) leaves the chooser and the region picker unthemed"

    # 20e. The default: the chooser through scootlaunch's dmenu with no
    #      color flags (the look arrives through the layer), still
    #      capped at 30 fps with no fixed output beside the picker.
    grep -F -q -- "[screencast]" ${captureScoot}
    grep -F -q -- "chooser_type=dmenu" ${captureScoot}
    grep -F -q -- "max_fps=30" ${captureScoot}
    if grep -q -- "output_name" ${captureScoot}; then echo "output_name present beside a chooser" >&2; exit 1; fi
    chooserScoot=$(grep '^chooser_cmd=' ${captureScoot} | cut -d= -f2-)
    grep -F -q -- "${fakeLaunchScoot}/bin/scootlaunch --dmenu --prompt='Share: '" "''${chooserScoot}"
    if grep -q -- "--background-color=" "''${chooserScoot}"; then echo "color flag in the scootlaunch chooser" >&2; exit 1; fi
    if grep -q "scoot_fuzzel_look_flags" "''${chooserScoot}"; then echo "fuzzel look helper in the scootlaunch chooser" >&2; exit 1; fi
    if grep -q "fuzzel" "''${chooserScoot}"; then echo "fuzzel in the scootlaunch chooser" >&2; exit 1; fi
    echo "ok: the default chooser is a scootlaunch dmenu list at 30 fps"

    # 20c. The slurp picker instead: xdpw's own click-to-pick shape
    #      (its man page's example line), the look on its border and
    #      selection.
    grep -F -q -- "chooser_type=simple" ${captureSlurp}
    grep -F -q -- "${pkgs.slurp}/bin/slurp -f 'Monitor: %o' -or" ${captureSlurp}
    grep -F -q -- " -c '#4b4588ff'" ${captureSlurp}
    grep -F -q -- " -s '#4b4588ff'" ${captureSlurp}
    echo "ok: the slurp chooser clicks a screen, themed"

    # 20d. No picker: the fixed output, or any output -- and no
    #      chooser command beside `none`.
    grep -F -q -- "chooser_type=none" ${captureNoneNamed}
    grep -F -q -- "output_name=DP-1" ${captureNoneNamed}
    if grep -q -- "chooser_cmd" ${captureNoneNamed}; then echo "chooser_cmd present with chooser none" >&2; exit 1; fi
    grep -F -q -- "chooser_type=none" ${captureNoneAny}
    if grep -q -- "output_name" ${captureNoneAny}; then echo "output_name present for any output" >&2; exit 1; fi
    if grep -q -- "chooser_cmd" ${captureNoneAny}; then echo "chooser_cmd present with chooser none" >&2; exit 1; fi
    echo "ok: chooser none casts the fixed output, or any"

    # 20e. The screenshot scripts run the slot's tools by absolute
    #      store path: every output to a dated file under
    #      `~/Pictures`, a slurp-picked region beside it (the look on
    #      its border and selection), a picked region into the
    #      clipboard.
    grep -F -q -- "${pkgs.grim}/bin/grim" ${captureOutputScript}
    grep -F -q -- '"$HOME/Pictures"' ${captureOutputScript}
    grep -F -q -- "${pkgs.grim}/bin/grim -g" ${captureRegionScript}
    grep -F -q -- '$(${pkgs.slurp}/bin/slurp' ${captureRegionScript}
    grep -F -q -- " -c '#4b4588ff'" ${captureRegionScript}
    grep -F -q -- " -s '#4b4588ff'" ${captureRegionScript}
    grep -F -q -- "| ${pkgs.wl-clipboard}/bin/wl-copy" ${captureClipboardScript}
    # The confirmation is best-effort and only after a real capture: a
    # cancelled picker (slurp fails, or empty) and a failed grim must
    # not toast. `wl-copy` exits 0 on empty stdin, hence pipefail and the
    # explicit selection check.
    grep -F -q -- "set -o pipefail" ${captureClipboardScript}
    grep -F -q -- 'sel="$(${pkgs.slurp}/bin/slurp' ${captureClipboardScript}
    grep -F -q -- '[ -n "$sel" ] || exit 0' ${captureClipboardScript}
    grep -F -q -- "msg toast clipboard" ${captureClipboardScript}
    grep -F -q -- "msg toast screenshot" ${captureOutputScript}
    grep -F -q -- "msg toast screenshot" ${captureRegionScript}
    # Behavior: a cancelled picker, an empty selection and a failed grim
    # leave wl-copy with empty stdin (which exits 0) but must not toast.
    toastlog=$(mktemp)
    : > "$toastlog"
    SCOOT_TOAST_LOG=$toastlog SLURP_CANCEL=1 ${captureToastClipboard} || true
    if [ -s "$toastlog" ]; then echo "a cancelled picker toasted" >&2; exit 1; fi
    : > "$toastlog"
    SCOOT_TOAST_LOG=$toastlog SLURP_OUT= ${captureToastClipboard}
    if [ -s "$toastlog" ]; then echo "an empty selection toasted" >&2; exit 1; fi
    : > "$toastlog"
    SCOOT_TOAST_LOG=$toastlog GRIM_FAIL=1 ${captureToastClipboard} || true
    if [ -s "$toastlog" ]; then echo "a failed grim toasted" >&2; exit 1; fi
    : > "$toastlog"
    SCOOT_TOAST_LOG=$toastlog ${captureToastClipboard}
    grep -q -- "msg toast clipboard" "$toastlog"
    rm -f "$toastlog"
    echo "ok: the clipboard capture toasts only after a real copy"

    # 20f. Session identity for screen sharing: every login -- greeter
    #      or console -- exports the Wayland session type (the
    #      launcher's harness T15 proves it past an inherited `tty`),
    #      so Chrome picks its portal capturer instead of X11 and Meet
    #      shares out of the box. The export (set, not defaulted: the
    #      session being started is always Wayland), the scoped
    #      manager+bus import, and the exit-time restore.
    grep -F -q -- "export XDG_SESSION_TYPE=wayland" ${../resources/scoot-session}
    grep -F -q -- "dbus-update-activation-environment --systemd WAYLAND_DISPLAY XDG_CURRENT_DESKTOP XDG_SESSION_TYPE" ${../resources/scoot-session}
    grep -F -q -- "import-environment WAYLAND_DISPLAY XDG_CURRENT_DESKTOP XDG_SESSION_TYPE" ${../resources/scoot-session}
    grep -F -q -- "unset-environment XDG_SESSION_TYPE" ${../resources/scoot-session}
    echo "ok: the launcher exports the Wayland session type to the manager and the bus"

    # 20g. The login-screen entry is a Wayland session naming scoot:
    #      the directory is what tells the greeter the session type
    #      (greetd derives `XDG_SESSION_TYPE=wayland` from
    #      `wayland-sessions`), and `DesktopNames` is what names the
    #      desktop for the bus and the portal lookup.
    grep -F -q -- "share/wayland-sessions/scoot.desktop" ${../nix/modules/nixos.nix}
    grep -F -q -- "DesktopNames=scoot" ${../nix/modules/nixos.nix}
    echo "ok: the session entry is a wayland-sessions entry for scoot"
    # 21. Power policy content: the switch script wraps this
    #     profile's powerprofilesctl by absolute store path and
    #     rotates in PPD's canonical order (power-saver, balanced,
    #     performance), skipping whatever the daemon does not list;
    #     the keymap's profile bind is the twenty-second
    #     bind with the policy on (a plain string: fire once, never
    #     while locked, like the other slot binds).
    grep -F -q -- "${pkgs.power-profiles-daemon}/bin/powerprofilesctl" ${powerSwitchScript}
    grep -F -q -- 'power-saver) order="balanced performance power-saver"' ${powerSwitchScript}
    grep -F -q -- 'balanced) order="performance power-saver balanced"' ${powerSwitchScript}
    grep -F -q -- 'performance) order="power-saver balanced performance"' ${powerSwitchScript}
    grep -F -q -- '"$ctl" list' ${powerSwitchScript}
    grep -F -q -- 'power-saver\|balanced\|performance' ${powerSwitchScript}
    echo "ok: the switch wraps powerprofilesctl and rotates"
    python3 -c '
    import sys,tomllib
    got = tomllib.load(open(sys.argv[1],"rb"))["binds"]
    assert len(got) == 24, got.keys()
    assert isinstance(got["super+p"], str), got["super+p"]
    assert got["super+p"].endswith("/bin/scoot-power-profile cycle"), got["super+p"]
    ' ${keysPowerToml}
    echo "ok: the profile bind cycles the daemon on super+p"

    # 21b. The charge service, timer and udev rules: the unit runs
    #      `scoot-charge sync` as a oneshot; the timer re-syncs five
    #      minutes after boot and activity; tmpfiles owns the state
    #      dir for the users group; udev re-applies the group write
    #      on whatever supply owns a threshold node and re-runs the
    #      policy on every AC change (no per-machine kernel names in
    #      the rules -- the timer catches a missed event either way).
    grep -F -q -- "/bin/scoot-charge sync" <<<'${chargeService.serviceConfig.ExecStart}'
    test "${chargeService.serviceConfig.Type}" = oneshot
    test "${chargeTimer.timerConfig.OnBootSec}" = 1min
    test "${chargeTimer.timerConfig.OnUnitActiveSec}" = 5min
    grep -F -q -- "d /var/lib/scoot-charge 2775 root users -" <<<'${lib.concatStringsSep "\n" chargeTmpfiles}'
    grep -F -q -- 'TEST=="charge_control_end_threshold"' <<<'${chargeUdev}'
    grep -F -q -- 'ENV{POWER_SUPPLY_TYPE}=="Mains"' <<<'${chargeUdev}'
    echo "ok: the charge service, timer and udev rules"

    # 21c. The opt-in auto-switch: each set half adds its udev rule
    #      (AC online selects the AC profile, offline the battery
    #      one); without either half no rule selects a profile.
    grep -F -q -- 'POWER_SUPPLY_ONLINE}=="1"' <<<'${chargeAutoUdev}'
    grep -F -q -- "set performance" <<<'${chargeAutoUdev}'
    grep -F -q -- 'POWER_SUPPLY_ONLINE}=="0"' <<<'${chargeAutoUdev}'
    grep -F -q -- "set power-saver" <<<'${chargeAutoUdev}'
    if grep -F -q -- "powerprofilesctl set" <<<'${chargeUdev}'; then echo "auto-switch rule without opt-in (21c)" >&2; exit 1; fi
    echo "ok: auto-switch is opt-in per power state"

    # 21d. The switch, against stub powerprofilesctl (the REAL script
    #      from the keymap; scenario files below -- `current` is what
    #      `get` prints until a `set` lands, `sets` what `set` was
    #      asked, both codes how it answers, `list` the profiles the
    #      daemon offers in its own format, which `cycle` steps
    #      between).
    export SCOOT_POWER_TEST_DIR="$PWD/power-test"
    mkdir -p "$SCOOT_POWER_TEST_DIR"
    # All three (driver hardware), or the placeholder's two
    # (power-saver + balanced -- Apple silicon, no driver).
    printf '%s\n' '* balanced:' '    Driver: placeholder' '  power-saver:' '    Driver: placeholder' '  performance:' '    Driver: placeholder' > "$SCOOT_POWER_TEST_DIR/list-all"
    printf '%s\n' '* balanced:' '    Driver: placeholder' '  power-saver:' '    Driver: placeholder' > "$SCOOT_POWER_TEST_DIR/list-placeholder"
    power_setup() {
      # $1 current, $2 get-code, $3 set-code, $4 list file (all three
      # by default)
      printf '%s' "$1" > "$SCOOT_POWER_TEST_DIR/current"
      printf '%s' "$2" > "$SCOOT_POWER_TEST_DIR/get-code"
      printf '%s' "$3" > "$SCOOT_POWER_TEST_DIR/set-code"
      cp "''${4:-$SCOOT_POWER_TEST_DIR/list-all}" "$SCOOT_POWER_TEST_DIR/list"
      : > "$SCOOT_POWER_TEST_DIR/sets"
    }
    # balanced cycles to performance, printing it...
    power_setup 'balanced' 0 0
    switched="$(${powerSwitch} cycle)"; test "$switched" = performance
    grep -q -F -x performance "$SCOOT_POWER_TEST_DIR/sets"
    echo "ok: balanced cycles to performance"
    # ...performance to power-saver, power-saver to balanced, an
    # unknown answer back to balanced...
    power_setup 'performance' 0 0
    switched="$(${powerSwitch} cycle)"; test "$switched" = power-saver
    power_setup 'power-saver' 0 0
    switched="$(${powerSwitch} cycle)"; test "$switched" = balanced
    power_setup 'quiet' 0 0
    switched="$(${powerSwitch} cycle)"; test "$switched" = balanced
    grep -q -F -x balanced "$SCOOT_POWER_TEST_DIR/sets"
    echo "ok: the rotation covers every state"
    # ...a daemon listing two profiles cycles between those two
    # (the placeholder: stepping to performance would fail, and
    # from the keybind that failure would be silent)...
    power_setup 'balanced' 0 0 "$SCOOT_POWER_TEST_DIR/list-placeholder"
    switched="$(${powerSwitch} cycle)"; test "$switched" = power-saver
    test "$(cat "$SCOOT_POWER_TEST_DIR/sets")" = power-saver
    echo "ok: the cycle skips profiles the daemon does not list"
    power_setup 'power-saver' 0 0 "$SCOOT_POWER_TEST_DIR/list-placeholder"
    switched="$(${powerSwitch} cycle)"; test "$switched" = balanced
    echo "ok: the placeholder cycles power-saver to balanced"
    # ...an unreadable list falls back to the full rotation (loud,
    # like before)...
    power_setup 'balanced' 0 0 /dev/null
    switched="$(${powerSwitch} cycle)"; test "$switched" = performance
    grep -q -F -x performance "$SCOOT_POWER_TEST_DIR/sets"
    echo "ok: no list falls back to the full rotation"
    # ...a failed set fails the cycle (no silent landing)...
    power_setup 'balanced' 0 1
    if switched="$(${powerSwitch} cycle)"; then echo "failed set cycled (21d)" >&2; exit 1; fi
    echo "ok: a failed set fails the cycle"
    # ...status prints the daemon's answer, set takes exactly the
    # three, anything else is usage (exit 2).
    power_setup 'power-saver' 0 0
    switched="$(${powerSwitch})"; test "$switched" = power-saver
    switched="$(${powerSwitch} status)"; test "$switched" = power-saver
    ${powerSwitch} set balanced
    grep -q -F -x balanced "$SCOOT_POWER_TEST_DIR/sets"
    if ${powerSwitch} set turbo; then echo "bogus profile accepted (21d)" >&2; exit 1; fi
    if ${powerSwitch} frobnicate; then echo "bogus verb accepted (21d)" >&2; exit 1; fi
    echo "ok: status prints, set refuses the rest"

    # 21e. The charge policy, against a fake sysfs (the REAL script
    #      from the service -- `SCOOT_CHARGE_*` override the battery,
    #      the AC file and the state dir, so the check needs no
    #      hardware).
    export SCOOT_CHARGE_STATE="$PWD/charge-test/state"
    BAT="$PWD/charge-test/sys/class/power_supply/macsmc-battery"
    mkdir -p "$BAT" "$SCOOT_CHARGE_STATE"
    export SCOOT_CHARGE_BATTERY="$BAT"
    export SCOOT_CHARGE_AC="$PWD/charge-test/sys/class/power_supply/macsmc-ac/online"
    mkdir -p "$(dirname "$SCOOT_CHARGE_AC")"
    echo 80 > "$BAT/charge_control_end_threshold"
    echo 75 > "$BAT/capacity"
    echo 1 > "$SCOOT_CHARGE_AC"
    # the limit holds on AC (the first sync baselines, changing
    # nothing)...
    ${chargeScript} sync
    test "$(cat "$BAT/charge_control_end_threshold")" = 80
    test "$(cat "$SCOOT_CHARGE_STATE/last_ac")" = 1
    echo "ok: the limit holds on AC"
    # ...toggle charges full once...
    ${chargeScript} toggle
    test "$(cat "$SCOOT_CHARGE_STATE/mode")" = once
    test "$(cat "$BAT/charge_control_end_threshold")" = 100
    echo "ok: toggle charges full once"
    # ...unplug ends the once (back to the limit in the same sync)...
    echo 0 > "$SCOOT_CHARGE_AC"
    ${chargeScript} sync
    test "$(cat "$SCOOT_CHARGE_STATE/mode")" = limit
    test "$(cat "$BAT/charge_control_end_threshold")" = 80
    echo "ok: unplug ends full-once"
    # ...thirty minutes on battery trips the refill on replug...
    echo $(( $(date +%s) - 2000 )) > "$SCOOT_CHARGE_STATE/unplugged_at"
    echo 1 > "$SCOOT_CHARGE_AC"
    ${chargeScript} sync
    test "$(cat "$SCOOT_CHARGE_STATE/mode")" = trip
    test "$(cat "$BAT/charge_control_end_threshold")" = 100
    echo "ok: time on battery trips the refill"
    # ...a day on the charger ends the trip...
    echo $(( $(date +%s) - 90000 )) > "$SCOOT_CHARGE_STATE/plugged_at"
    ${chargeScript} sync
    test "$(cat "$SCOOT_CHARGE_STATE/mode")" = limit
    test "$(cat "$BAT/charge_control_end_threshold")" = 80
    echo "ok: a day on the charger ends the trip"
    # ...without the trip (fullAfter = 0) the refill never comes...
    export SCOOT_CHARGE_STATE="$PWD/charge-test/state-no-trip"
    mkdir -p "$SCOOT_CHARGE_STATE"
    echo 0 > "$SCOOT_CHARGE_AC"
    ${chargeScriptNoTrip}/bin/scoot-charge sync
    echo $(( $(date +%s) - 2000 )) > "$SCOOT_CHARGE_STATE/unplugged_at"
    echo 1 > "$SCOOT_CHARGE_AC"
    ${chargeScriptNoTrip}/bin/scoot-charge sync
    # never written: the implicit default is the limit (no trip was
    # armed, so there is no mode to persist)
    test "$(cat "$SCOOT_CHARGE_STATE/mode" 2>/dev/null || echo limit)" = limit
    test "$(cat "$BAT/charge_control_end_threshold")" = 80
    echo "ok: fullAfter = 0 disables the trip"
    # ...status reports the whole state on one line...
    export SCOOT_CHARGE_STATE="$PWD/charge-test/state"
    ${chargeScript} status > "$PWD/charge-test/status"
    grep -F -x -q "mode=limit threshold=80 ac=1 capacity=75%" "$PWD/charge-test/status"
    echo "ok: status reports the state"
    # ...without the sysfs node the service is inert, never
    # refused...
    export SCOOT_CHARGE_BATTERY="$PWD/charge-test/empty-battery"
    mkdir -p "$SCOOT_CHARGE_BATTERY"
    ${chargeScript} sync
    ${chargeScript} status > "$PWD/charge-test/status-empty"
    grep -F -q "threshold=unsupported" "$PWD/charge-test/status-empty"
    echo "ok: no node is inert, not refused"
    # ...and anything else is usage (exit 2).
    if ${chargeScript} frobnicate; then echo "bogus charge verb accepted (21e)" >&2; exit 1; fi
    echo "ok: usage refuses unknown verbs"

    # 21f. Display profiles, against a stub `scoot` (the REAL watcher
    #      from the slot; the stub answers `msg outputs` from a
    #      fixture, records `output-scale` and `output-power` -- the
    #      only calls the watcher may make; anything else, `reload`
    #      included, is exit 99 -- refuses the one call named in
    #      $SCOOT_DISPLAYS_TEST_DIR/refuse the way scoot refuses (its
    #      reason on stderr, exit 1), and replays one event stream for
    #      `subscribe`. The evaluation leaves `package` null, so the
    #      watcher calls the bare name this stub shadows on PATH).
    mkdir -p "$PWD/displays-test/bin" "$PWD/displays-test/home/scoot" "$PWD/displays-test/run" "$PWD/displays-test/store"
    cat > "$PWD/displays-test/bin/scoot" <<'EOF'
    #!${pkgs.runtimeShell}
    d="$SCOOT_DISPLAYS_TEST_DIR"
    case "$1 $2" in
      "msg outputs") cat "$d/outputs.json" ;;
      "msg output-scale" | "msg output-power")
        # Scales recorded in their shortest form (`2`, not `2.0`), so
        # the expectations below do not pin jq's float printing.
        value="$4"
        case "$value" in reset | on | off) ;; *) value="$(printf '%g' "$value")" ;; esac
        call="$2 $3 $value"
        if [ -f "$d/refuse" ] && [ "$call" = "$(cat "$d/refuse")" ]; then
          echo "refused: the test refuses $call" >&2; exit 1
        fi
        printf '%s\n' "$call" >> "$d/calls"; printf '{"type":"ok","locked":false}\n' ;;
      "msg subscribe")
        # With `plug` present, a real dock: answer `subscribed`, wait
        # (at most 10 s) until the watcher's start-up apply has made a
        # call past the count `plug` holds, then plug DP-1 in -- the
        # set becomes the docked one -- and send the add.
        if [ -f "$d/plug" ]; then
          printf '%s\n' '{"type":"subscribed","events":["output"]}'
          for _ in $(seq 100); do
            [ "$(wc -l < "$d/calls")" -gt "$(cat "$d/plug")" ] && break
            sleep 0.1
          done
          cp "$d/outputs-docked.json" "$d/outputs.json"
          printf '%s\n' '{"type":"output_added","output":2,"name":"DP-1","width":3840,"height":2160,"scale":1.0}'
        else
          cat "$d/events"
        fi ;;
      *) echo "unexpected scoot args: $*" >&2; exit 99 ;;
    esac
    EOF
    chmod +x "$PWD/displays-test/bin/scoot"
    export SCOOT_DISPLAYS_TEST_DIR="$PWD/displays-test"
    export PATH="$PWD/displays-test/bin:$PATH"
    export XDG_CONFIG_HOME="$PWD/displays-test/home"
    export XDG_RUNTIME_DIR="$PWD/displays-test/run"
    export HOME="$PWD/displays-test/home"
    # The config file as home-manager ships it: a symlink into a
    # read-only "store" file. The watcher must leave both alone.
    printf '[layout]\ngap = 8\n' > "$SCOOT_DISPLAYS_TEST_DIR/store/config.toml"
    chmod 444 "$SCOOT_DISPLAYS_TEST_DIR/store/config.toml"
    ln -s "$SCOOT_DISPLAYS_TEST_DIR/store/config.toml" "$SCOOT_DISPLAYS_TEST_DIR/home/scoot/config.toml"
    config_sum="$(sha256sum < "$SCOOT_DISPLAYS_TEST_DIR/store/config.toml")"
    : > "$SCOOT_DISPLAYS_TEST_DIR/calls"
    cat > "$SCOOT_DISPLAYS_TEST_DIR/outputs-docked.json" <<'EOF'
    {"type":"outputs","outputs":[
      {"id":1,"name":"eDP-1","rect":{"x":0,"y":0,"width":1476,"height":830},"scale":2.0,"powered":true},
      {"id":2,"name":"DP-1","rect":{"x":1476,"y":0,"width":3840,"height":2160},"scale":1.0,"powered":true}]}
    EOF
    cat > "$SCOOT_DISPLAYS_TEST_DIR/outputs-undocked.json" <<'EOF'
    {"type":"outputs","outputs":[
      {"id":1,"name":"eDP-1","rect":{"x":0,"y":0,"width":1476,"height":830},"scale":2.0,"powered":true}]}
    EOF
    cat > "$SCOOT_DISPLAYS_TEST_DIR/outputs-presenting.json" <<'EOF'
    {"type":"outputs","outputs":[
      {"id":1,"name":"eDP-1","rect":{"x":0,"y":0,"width":1476,"height":830},"scale":2.0,"powered":true},
      {"id":3,"name":"HDMI-A-1","rect":{"x":1476,"y":0,"width":1920,"height":1080},"scale":1.0,"powered":true}]}
    EOF
    cat > "$SCOOT_DISPLAYS_TEST_DIR/outputs-unknown.json" <<'EOF'
    {"type":"outputs","outputs":[
      {"id":4,"name":"DP-2","rect":{"x":0,"y":0,"width":1920,"height":1080},"scale":1.0,"powered":true}]}
    EOF
    calls_since() { tail -n "+$(( $1 + 1 ))" "$SCOOT_DISPLAYS_TEST_DIR/calls"; }
    ncalls() { wc -l < "$SCOOT_DISPLAYS_TEST_DIR/calls"; }
    held_file="$XDG_RUNTIME_DIR/scoot-displays.off"
    held() { if [ -f "$held_file" ]; then ${pkgs.jq}/bin/jq -c '[.[] | .name] | sort' "$held_file"; else echo '[]'; fi; }
    # docked matches (first match wins: the docked profile names both)...
    cp "$SCOOT_DISPLAYS_TEST_DIR/outputs-docked.json" "$SCOOT_DISPLAYS_TEST_DIR/outputs.json"
    status="$(${displaysWatcher} status)"; test "$status" = 'docked (connected: ["DP-1","eDP-1"])'
    echo "ok: status names the matched profile"
    # ...apply sets each scale by connector name, then powers off what
    # the profile disables by live id, recording it as its own -- and
    # powers nothing on (nothing of its own was off), over IPC only...
    ${displaysWatcher} apply 2> "$SCOOT_DISPLAYS_TEST_DIR/stderr"
    test "$(cat "$SCOOT_DISPLAYS_TEST_DIR/calls")" = "$(printf 'output-scale eDP-1 2\noutput-scale DP-1 1\noutput-power 1 off')"
    grep -F -q "profile 'docked' applied" "$SCOOT_DISPLAYS_TEST_DIR/stderr"
    test "$(${pkgs.jq}/bin/jq -c . "$held_file")" = '[{"name":"eDP-1","id":1}]'
    echo "ok: apply sets scales by name and power by id, over IPC only, recording its off"
    # ...and touches no config file: the read-only symlinked config is
    # still a symlink, byte-identical, with nothing written beside it
    # (its one record lives in the runtime dir)...
    test -L "$SCOOT_DISPLAYS_TEST_DIR/home/scoot/config.toml"
    test "$(sha256sum < "$SCOOT_DISPLAYS_TEST_DIR/home/scoot/config.toml")" = "$config_sum"
    test "$(find "$SCOOT_DISPLAYS_TEST_DIR/home" -mindepth 1 | sort)" = "$(printf '%s\n%s' "$SCOOT_DISPLAYS_TEST_DIR/home/scoot" "$SCOOT_DISPLAYS_TEST_DIR/home/scoot/config.toml")"
    echo "ok: apply leaves the read-only symlinked config alone"
    # ...a second apply re-asserts the same calls (each a no-op
    # server-side; the off again, since an idle resume may have lit
    # it) and still reports applied...
    before="$(ncalls)"
    ${displaysWatcher} apply 2> "$SCOOT_DISPLAYS_TEST_DIR/stderr"
    test "$(calls_since "$before")" = "$(printf 'output-scale eDP-1 2\noutput-scale DP-1 1\noutput-power 1 off')"
    grep -F -q "profile 'docked' applied" "$SCOOT_DISPLAYS_TEST_DIR/stderr"
    test "$(held)" = '["eDP-1"]'
    echo "ok: a repeated apply re-asserts the same calls"
    # ...undocked matches the other profile: the panel the watcher
    # darkened comes back on first, then rescales...
    cp "$SCOOT_DISPLAYS_TEST_DIR/outputs-undocked.json" "$SCOOT_DISPLAYS_TEST_DIR/outputs.json"
    status="$(${displaysWatcher} status)"; test "$status" = 'undocked (connected: ["eDP-1"])'
    before="$(ncalls)"
    ${displaysWatcher} apply 2>/dev/null
    test "$(calls_since "$before")" = "$(printf 'output-power 1 on\noutput-scale eDP-1 2')"
    test "$(held)" = '[]'
    echo "ok: undocked powers back on the panel it darkened, then rescales"
    # ...an output the profile does not scale is reset to the config
    # file's scale, so another profile's scale never lingers -- and
    # nothing the watcher did not darken is powered on...
    cp "$SCOOT_DISPLAYS_TEST_DIR/outputs-presenting.json" "$SCOOT_DISPLAYS_TEST_DIR/outputs.json"
    before="$(ncalls)"
    ${displaysWatcher} apply 2>/dev/null
    test "$(calls_since "$before")" = "$(printf 'output-scale eDP-1 1.5\noutput-scale HDMI-A-1 reset')"
    echo "ok: an unscaled member of the set goes back to the config's scale, and no power call"
    # ...an unknown set resets every connected output's scale and
    # leaves power alone...
    cp "$SCOOT_DISPLAYS_TEST_DIR/outputs-unknown.json" "$SCOOT_DISPLAYS_TEST_DIR/outputs.json"
    status="$(${displaysWatcher} status)"; test "$status" = 'none (connected: ["DP-2"])'
    before="$(ncalls)"
    ${displaysWatcher} apply 2> "$SCOOT_DISPLAYS_TEST_DIR/stderr"
    test "$(calls_since "$before")" = "output-scale DP-2 reset"
    grep -F -q "no profile for" "$SCOOT_DISPLAYS_TEST_DIR/stderr"
    echo "ok: no match resets scales to the config's and touches no power it does not hold"
    # ...a refused call fails the apply loud: non-zero, the call named,
    # no "applied" -- while the other calls still run (the rest of the
    # set still converges)...
    cp "$SCOOT_DISPLAYS_TEST_DIR/outputs-docked.json" "$SCOOT_DISPLAYS_TEST_DIR/outputs.json"
    printf 'output-scale DP-1 1' > "$SCOOT_DISPLAYS_TEST_DIR/refuse"
    before="$(ncalls)"
    if ${displaysWatcher} apply 2> "$SCOOT_DISPLAYS_TEST_DIR/stderr"; then echo "apply exited 0 past a refused call (21f)" >&2; exit 1; fi
    grep -F -q "refused: the test refuses output-scale DP-1 1" "$SCOOT_DISPLAYS_TEST_DIR/stderr"
    grep -E -q 'scoot msg output-scale DP-1 1(\.0*)?` failed' "$SCOOT_DISPLAYS_TEST_DIR/stderr"
    grep -F -q "NOT fully applied" "$SCOOT_DISPLAYS_TEST_DIR/stderr"
    if grep -F -q "' applied" "$SCOOT_DISPLAYS_TEST_DIR/stderr"; then echo "a failed apply claimed applied (21f)" >&2; exit 1; fi
    test "$(calls_since "$before")" = "$(printf 'output-scale eDP-1 2\noutput-power 1 off')"
    rm "$SCOOT_DISPLAYS_TEST_DIR/refuse"
    echo "ok: a refused call exits non-zero, named, never claiming applied"
    # ...a refused off is not recorded (the output is not the
    # watcher's to light later)...
    rm -f "$held_file"
    printf 'output-power 1 off' > "$SCOOT_DISPLAYS_TEST_DIR/refuse"
    if ${displaysWatcher} apply 2>/dev/null; then echo "apply exited 0 past a refused off (21f)" >&2; exit 1; fi
    test "$(held)" = '[]'
    rm "$SCOOT_DISPLAYS_TEST_DIR/refuse"
    echo "ok: a refused off is not recorded as the watcher's"
    # ...an off the watcher cannot record is never made (it could not
    # undo it later): exit non-zero, no off call...
    rm -f "$held_file"
    mkdir "$held_file"
    before="$(ncalls)"
    if ${displaysWatcher} apply 2> "$SCOOT_DISPLAYS_TEST_DIR/stderr"; then echo "apply exited 0 with no record (21f)" >&2; exit 1; fi
    grep -F -q "could not record power state" "$SCOOT_DISPLAYS_TEST_DIR/stderr"
    if grep -F -q "output-power 1 off" <<<"$(calls_since "$before")"; then echo "an unrecordable off was made (21f)" >&2; exit 1; fi
    rmdir "$held_file"
    echo "ok: an off it cannot record is never made"
    # ...applies are serialized: while another holder has the lock, an
    # apply waits (here: is killed while waiting, having made no call),
    # and runs once the lock is free...
    exec 8>>"$XDG_RUNTIME_DIR/scoot-displays.lock"
    ${pkgs.util-linux}/bin/flock 8
    before="$(ncalls)"
    if timeout 2 ${displaysWatcher} apply 2>/dev/null; then echo "apply ran past a held lock (21f)" >&2; exit 1; fi
    test "$(ncalls)" = "$before"
    exec 8>&-
    ${displaysWatcher} apply 2>/dev/null
    test "$(ncalls)" -gt "$before"
    echo "ok: one apply at a time"
    # ...watch applies once subscribed (not before, so a plug between
    # the two is an event, never a miss), then a first plug of DP-1 --
    # an `output_added` that no restore follows -- turns undocked into
    # docked: the stub plugs it in only after the start-up apply, and
    # the add alone drives the docked apply (the panel recorded and
    # off). The stream then ends, and watch exits 1 (so the unit
    # resubscribes instead of idling unsubscribed)...
    rm -f "$held_file"
    cp "$SCOOT_DISPLAYS_TEST_DIR/outputs-undocked.json" "$SCOOT_DISPLAYS_TEST_DIR/outputs.json"
    before="$(ncalls)"
    printf '%s' "$before" > "$SCOOT_DISPLAYS_TEST_DIR/plug"
    if ${displaysWatcher} watch 2> "$SCOOT_DISPLAYS_TEST_DIR/stderr"; then echo "watch exited 0 on stream end (21f)" >&2; exit 1; fi
    rm "$SCOOT_DISPLAYS_TEST_DIR/plug"
    test "$(calls_since "$before")" = "$(printf 'output-scale eDP-1 2\noutput-scale eDP-1 2\noutput-scale DP-1 1\noutput-power 1 off')"
    grep -F -q "profile 'undocked' applied" "$SCOOT_DISPLAYS_TEST_DIR/stderr"
    grep -F -q "profile 'docked' applied" "$SCOOT_DISPLAYS_TEST_DIR/stderr"
    test "$(held)" = '["eDP-1"]'
    echo "ok: a first plug (output_added) under watch turns undocked into docked"
    # ...other lines (another kind's event) apply nothing beyond the
    # start-up apply, and an empty stream applies nothing at all...
    printf '%s\n' \
      '{"type":"subscribed","events":["output"]}' \
      '{"type":"keyboard_changed","name":"English (US)","index":0}' \
      > "$SCOOT_DISPLAYS_TEST_DIR/events"
    before="$(ncalls)"
    if ${displaysWatcher} watch 2>/dev/null; then echo "watch exited 0 on stream end (21f)" >&2; exit 1; fi
    test "$(calls_since "$before" | grep -c -F -x "output-scale DP-1 1")" = 1
    : > "$SCOOT_DISPLAYS_TEST_DIR/events"
    before="$(ncalls)"
    if ${displaysWatcher} watch 2>/dev/null; then echo "watch exited 0 on an empty stream (21f)" >&2; exit 1; fi
    test "$(ncalls)" = "$before"
    echo "ok: watch applies once subscribed, ignores other lines, and fails on stream end"
    # ...the clamshell undock: a docked profile darkens the panel, the
    # dock leaves, and with no profile for the panel alone the panel
    # still comes back on (an off the watcher made, so one it undoes),
    # before its scale resets...
    rm -f "$held_file"
    cp "$SCOOT_DISPLAYS_TEST_DIR/outputs-docked.json" "$SCOOT_DISPLAYS_TEST_DIR/outputs.json"
    before="$(ncalls)"
    ${displaysWatcherClamshell} apply 2>/dev/null
    test "$(calls_since "$before")" = "$(printf 'output-scale eDP-1 reset\noutput-scale DP-1 1.5\noutput-power 1 off')"
    cp "$SCOOT_DISPLAYS_TEST_DIR/outputs-undocked.json" "$SCOOT_DISPLAYS_TEST_DIR/outputs.json"
    before="$(ncalls)"
    ${displaysWatcherClamshell} apply 2> "$SCOOT_DISPLAYS_TEST_DIR/stderr"
    test "$(calls_since "$before")" = "$(printf 'output-power 1 on\noutput-scale eDP-1 reset')"
    grep -F -q "no profile for" "$SCOOT_DISPLAYS_TEST_DIR/stderr"
    test "$(held)" = '[]'
    echo "ok: undocking from a clamshell profile with no match lights the panel"
    # ...while a panel something else blanked (the idle policy's
    # screens-off: off, but not in the record) stays off, matched or
    # not...
    ${pkgs.jq}/bin/jq -c '.outputs[0].powered = false' "$SCOOT_DISPLAYS_TEST_DIR/outputs-undocked.json" > "$SCOOT_DISPLAYS_TEST_DIR/outputs.json"
    before="$(ncalls)"
    ${displaysWatcherClamshell} apply 2>/dev/null
    test "$(calls_since "$before")" = "output-scale eDP-1 reset"
    before="$(ncalls)"
    ${displaysWatcher} apply 2>/dev/null
    test "$(calls_since "$before")" = "output-scale eDP-1 2"
    echo "ok: an output the watcher did not darken is never powered on"
    # ...a held output that came back under a fresh id (unplugged and
    # replugged: scoot forgot its off, and it is on again) is released
    # without a call...
    printf '%s\n' '[{"name":"eDP-1","id":9}]' > "$held_file"
    cp "$SCOOT_DISPLAYS_TEST_DIR/outputs-undocked.json" "$SCOOT_DISPLAYS_TEST_DIR/outputs.json"
    before="$(ncalls)"
    ${displaysWatcherClamshell} apply 2>/dev/null
    test "$(calls_since "$before")" = "output-scale eDP-1 reset"
    test "$(held)" = '[]'
    echo "ok: a held output under a fresh id is released without a call"
    # ...with no profiles the watcher makes no call at all (scales
    # someone else set stay theirs)...
    rm -f "$held_file"
    before="$(ncalls)"
    ${displaysWatcherIdle} apply 2>/dev/null
    test "$(ncalls)" = "$before"
    echo "ok: no profiles, no calls"
    # ...except to undo its own offs: removing the profile that
    # darkened the panel must not leave it dark.
    printf '%s\n' '[{"name":"eDP-1","id":1}]' > "$held_file"
    before="$(ncalls)"
    ${displaysWatcherIdle} apply 2>/dev/null
    test "$(calls_since "$before")" = "output-power 1 on"
    test "$(held)" = '[]'
    echo "ok: no profiles still undoes its own offs"
    # ...the config is still untouched after all of the above...
    test -L "$SCOOT_DISPLAYS_TEST_DIR/home/scoot/config.toml"
    test "$(sha256sum < "$SCOOT_DISPLAYS_TEST_DIR/home/scoot/config.toml")" = "$config_sum"
    echo "ok: the config file is never written"
    # ...with no session every verb fails loud (exit 1, naming the
    # call)...
    cat > "$PWD/displays-test/bin/scoot" <<'EOF'
    #!${pkgs.runtimeShell}
    echo "connection refused" >&2; exit 1
    EOF
    chmod +x "$PWD/displays-test/bin/scoot"
    if ${displaysWatcher} status 2>/dev/null; then echo "status succeeded with no session (21f)" >&2; exit 1; fi
    if ${displaysWatcher} apply 2>/dev/null; then echo "apply succeeded with no session (21f)" >&2; exit 1; fi
    if ${displaysWatcher} watch 2>/dev/null; then echo "watch succeeded with no session (21f)" >&2; exit 1; fi
    if ${displaysWatcher} frobnicate 2>/dev/null; then echo "bogus verb accepted (21f)" >&2; exit 1; fi
    echo "ok: usage refuses unknown verbs and a missing session"

    # 22. Audio slot content, themed: the wob config is a link into the
    #     live look state (the colors render at apply time through
    #     `scoot-look`'s wob renderer, pinned byte-exact by the `shipped`
    #     Rust gate, linen included). The daemon assembles its
    #     runtime config from the fragment -- or the static file before
    #     the first apply -- with the hide timeout prepended (never
    #     appended: past a `[style.*]` header a bare key belongs to that
    #     style).
    [ "$(readlink ${audioThemed})" = "/home/testuser/.local/state/scoot/look/wob.ini" ]
    grep -F -q "scoot/look/wob.ini" ${audioOsdScript}
    grep -F -q "printf 'timeout = %s" ${audioOsdScript}
    grep -F -q '"1500"' ${audioOsdScript}
    grep -F -q 'no applied look, using the static config' ${audioOsdScript}
    grep -F -q -- '-c "$assembled"' ${audioOsdScript}
    echo "ok: the OSD follows the live look fragment, timeout prepended"

    # 22b. Lookless (or opted out): geometry and the timeout stay, the
    #      look's colors leave (wob's own stand), the muted style still
    #      defined so mute never names a missing style. The daemon never
    #      reads the live fragment there, even after `scoot look apply`.
    grep -F -x "timeout = 1500" ${audioNoLook}
    if grep -q "f5f1f4ff" ${audioNoLook}; then echo "look color present with no look (22b)" >&2; exit 1; fi
    grep -F -q -- "[style.muted]" ${audioNoLook}
    grep -F -x "bar_color = 888888ff" ${audioNoLook}
    if grep -q "f5f1f4ff" ${audioTargetOff}; then echo "look color present with theming off (22b)" >&2; exit 1; fi
    grep -F -q -- "[style.muted]" ${audioTargetOff}
    if grep -q "scoot/look/wob.ini" ${audioNoLookOsd}; then echo "fragment read with no look (22b)" >&2; exit 1; fi
    if grep -q "scoot/look/wob.ini" ${audioTargetOffOsd}; then echo "fragment read with theming off (22b)" >&2; exit 1; fi
    grep -F -q "printf 'timeout = %s" ${audioTargetOffOsd}
    grep -F -q -- '-c "$assembled"' ${audioTargetOffOsd}
    echo "ok: opting out (or no look) leaves wob unthemed but mute-safe"

    # 22c. Retimed: the override prepends onto whatever config the
    #      daemon assembles.
    grep -F -q '"2500"' ${audioTimeoutOsd}
    echo "ok: the retimed OSD renders its override"

    # 22d. The control scripts name the slot's tools by absolute store
    #      path and show through the one OSD script.
    grep -F -q -- "bin/wpctl set-volume" ${audioBehaviorVolume}
    grep -F -q -- "bin/wpctl set-mute" ${audioBehaviorVolume}
    grep -F -q -- "bin/wpctl get-volume" ${audioBehaviorVolume}
    grep -F -q -- 'msg toast "$source" "$vol" $muted' ${audioBehaviorVolume}
    grep -F -q -- "bin/scoot-osd show" ${audioBehaviorVolume}
    grep -F -q -- "bin/brightnessctl" ${audioBehaviorBrightness}
    grep -F -q -- "msg toast brightness" ${audioBehaviorBrightness}
    grep -F -q -- "bin/scoot-osd show" ${audioBehaviorBrightness}
    grep -F -q -- "bin/pw-dump" ${audioBehaviorSink}
    grep -F -q -- "bin/wpctl set-default" ${audioBehaviorSink}
    grep -F -q -- "bin/scoot-volume sink-show" ${audioBehaviorSink}
    echo "ok: the control scripts name the slot's tools absolutely"

    # 22e. Volume, brightness and sink behavior, against stub tools
    #      (scripted through files under `$SCOOT_AUDIO_TEST_DIR`, one
    #      evaluation covering every scenario: the stub `wpctl`
    #      answers `get-volume` from `vol` (exit `vol-code`),
    #      records `set-volume`/`set-mute` in `calls`
    #      (exit `set-code`), answers `inspect` from `inspect` and
    #      records `set-default` in `calls` plus `default-id`; the
    #      stub `brightnessctl` lists `devs` and records sets; the
    #      stub `pw-dump` prints `dump`).
    export SCOOT_AUDIO_TEST_DIR="$PWD/audio-test"
    mkdir -p "$SCOOT_AUDIO_TEST_DIR"
    audio_setup() {
      printf '%s' "$1" > "$SCOOT_AUDIO_TEST_DIR/vol"
      printf '%s' "$2" > "$SCOOT_AUDIO_TEST_DIR/vol-code"
      printf '%s' "$3" > "$SCOOT_AUDIO_TEST_DIR/set-code"
      printf '%s' "$4" > "$SCOOT_AUDIO_TEST_DIR/devs"
      printf '%s' "$5" > "$SCOOT_AUDIO_TEST_DIR/dump"
      printf '%s' "$6" > "$SCOOT_AUDIO_TEST_DIR/dump-code"
      printf '%s' "$7" > "$SCOOT_AUDIO_TEST_DIR/inspect"
      : > "$SCOOT_AUDIO_TEST_DIR/calls"
    }
    audio_fifo() {
      export XDG_RUNTIME_DIR="$SCOOT_AUDIO_TEST_DIR/rt"
      mkdir -p "$XDG_RUNTIME_DIR"
      rm -f "$XDG_RUNTIME_DIR/scoot-osd.fifo"
      mkfifo "$XDG_RUNTIME_DIR/scoot-osd.fifo"
    }
    audio_shown() {
      # Drain one OSD line. The fifo stays held open read-write for
      # the whole exchange (opening either end never blocks while the
      # other end is held): without the hold, a writer that finishes
      # before the reader's read-only open leaves that open blocking
      # forever, hanging the check under load. The reader's own
      # status is meaningless (only the writer's is reported), and it
      # runs under a timeout so even a stuck reader fails the
      # assertion loudly instead of hanging the suite.
      exec 3<>"$XDG_RUNTIME_DIR/scoot-osd.fifo"
      timeout 10 cat <&3 > "$SCOOT_AUDIO_TEST_DIR/shown" &
      reader=$!
      "$@"
      status=$?
      exec 3>&-
      wait "$reader" || true
      printf '%s:' "$status"
      cat "$SCOOT_AUDIO_TEST_DIR/shown"
      echo
    }

    # 22e1. Volume up: the step runs, the level shows (percent form).
    audio_setup 'Volume: 80%' 0 0 "" "" 0 ""
    audio_fifo
    got=$(audio_shown ${audioBehaviorVolume} sink-up)
    [ "$got" = "0:80" ] || { echo "volume up showed '$got', want '0:80' (22e1)" >&2; exit 1; }
    grep -q "set-volume @DEFAULT_AUDIO_SINK@ 5%+" "$SCOOT_AUDIO_TEST_DIR/calls"
    echo "ok: volume up steps and shows the level"

    # 22e2. Fraction form and mute: `1.5 [MUTED]` shows `150 muted`
    #      (past full: wob clamps it into the urgent overflow style).
    audio_setup 'Volume: 1.5 [MUTED]' 0 0 "" "" 0 ""
    audio_fifo
    got=$(audio_shown ${audioBehaviorVolume} sink-mute)
    [ "$got" = "0:150 muted" ] || { echo "mute showed '$got', want '0:150 muted' (22e2)" >&2; exit 1; }
    echo "ok: mute shows the level washed out, past full overflows urgent"

    # 22e3. No device: the step fails -- loud (exit 1), nothing
    #      shown. Both halves fail loud: the step itself...
    audio_setup 'Volume: 80%' 0 1 "" "" 0 ""
    audio_fifo
    if ${audioBehaviorVolume} sink-up 2>"$SCOOT_AUDIO_TEST_DIR/stderr"; then echo "silent success on a failed step (22e3)" >&2; exit 1; fi
    # ...and the read-back.
    audio_setup 'Error: no such device' 1 0 "" "" 0 ""
    audio_fifo
    if ${audioBehaviorVolume} sink-up 2>"$SCOOT_AUDIO_TEST_DIR/stderr"; then echo "silent success with no device (22e3)" >&2; exit 1; fi
    grep -q "no audio device" "$SCOOT_AUDIO_TEST_DIR/stderr"
    # ...and an unparsable level (no digits at all).
    audio_setup 'Volume: --' 0 0 "" "" 0 ""
    audio_fifo
    if ${audioBehaviorVolume} sink-up 2>"$SCOOT_AUDIO_TEST_DIR/stderr"; then echo "silent success on garbage level (21e3)" >&2; exit 1; fi
    grep -q "cannot parse" "$SCOOT_AUDIO_TEST_DIR/stderr"
    echo "ok: no device fails loud per entry"

    # 22e4. Mic mute toggles the source and shows its level.
    audio_setup 'Volume: 0.5' 0 0 "" "" 0 ""
    audio_fifo
    got=$(audio_shown ${audioBehaviorVolume} mic-mute)
    [ "$got" = "0:50" ] || { echo "mic mute showed '$got', want '0:50' (22e4)" >&2; exit 1; }
    grep -q "set-mute @DEFAULT_AUDIO_SOURCE@ toggle" "$SCOOT_AUDIO_TEST_DIR/calls"
    echo "ok: mic mute toggles the source and shows it"

    # 22e5. Brightness: every backlight device steps the same amount
    #      (keyboard LEDs excluded: class `leds`), the OSD shows the
    #      rounded average.
    audio_setup "" 0 0 "$(printf '%b' 'panel,backlight,400,40%,1000\next,backlight,600,60%,1000\nkbd,leds,0,0%,255\n')" "" 0 ""
    audio_fifo
    got=$(audio_shown ${audioBehaviorBrightness} up)
    [ "$got" = "0:50" ] || { echo "brightness showed '$got', want '0:50' (22e5)"; echo "--- devs:"; cat "$SCOOT_AUDIO_TEST_DIR/devs"; echo "--- calls:"; cat "$SCOOT_AUDIO_TEST_DIR/calls"; exit 1; } >&2
    grep -q "brightness-set -e -d panel set +5%" "$SCOOT_AUDIO_TEST_DIR/calls" || { echo "panel step missing (22e5)"; cat "$SCOOT_AUDIO_TEST_DIR/calls"; exit 1; } >&2
    grep -q "brightness-set -e -d ext set +5%" "$SCOOT_AUDIO_TEST_DIR/calls" || { echo "ext step missing (22e5)"; echo "--- devs:"; od -c "$SCOOT_AUDIO_TEST_DIR/devs" | head -8; echo "--- calls:"; cat "$SCOOT_AUDIO_TEST_DIR/calls"; echo "--- probe:"; printf '%b' 'A\neB\n' | od -c | head -3; exit 1; } >&2
    if grep -q "kbd" "$SCOOT_AUDIO_TEST_DIR/calls"; then echo "keyboard LED stepped (22e5)" >&2; exit 1; fi
    echo "ok: brightness steps every panel and shows the average"

    # 22e6. No backlight: loud, naming it.
    audio_setup "" 0 0 "" "" 0 ""
    if ${audioBehaviorBrightness} up 2>"$SCOOT_AUDIO_TEST_DIR/stderr"; then echo "silent success with no backlight (22e6)" >&2; exit 1; fi
    grep -q "no backlight devices" "$SCOOT_AUDIO_TEST_DIR/stderr"
    echo "ok: no backlight fails loud per entry"

    # 22e7. Sink list: id plus description, sources excluded.
    audio_setup "" 0 0 "" '[{"id":42,"info":{"props":{"media.class":"Audio/Sink","node.description":"Dummy Output"}}},{"id":43,"info":{"props":{"media.class":"Audio/Sink","node.name":"alsa_out"}}},{"id":99,"info":{"props":{"media.class":"Audio/Source"}}}]' 0 ""
    got=$(${audioBehaviorSink} list)
    want=$(printf '42 Dummy Output\n43 alsa_out')
    [ "$got" = "$want" ] || { echo "sink list showed '$got' (22e7)" >&2; exit 1; }
    echo "ok: sink list names id plus description"

    # 22e8. Sink set by name moves the default and shows its level
    #      (the confirmation on stderr: `list` owns stdout).
    audio_setup 'Volume: 0.5' 0 0 "" '[{"id":42,"info":{"props":{"media.class":"Audio/Sink","node.description":"Dummy Output"}}},{"id":43,"info":{"props":{"media.class":"Audio/Sink","node.name":"alsa_out"}}}]' 0 ""
    audio_fifo
    got=$(audio_shown ${audioBehaviorSink} set alsa_out 2>"$SCOOT_AUDIO_TEST_DIR/stderr")
    [ "$got" = "0:50" ] || { echo "sink set showed '$got', want '0:50' (22e8)" >&2; exit 1; }
    grep -q "Default sink: alsa_out" "$SCOOT_AUDIO_TEST_DIR/stderr"
    grep -q "set-default 43" "$SCOOT_AUDIO_TEST_DIR/calls"
    echo "ok: sink set moves the default and shows it"

    # 22e9. Sink set with no (or an ambiguous) match: loud.
    if ${audioBehaviorSink} set nope 2>"$SCOOT_AUDIO_TEST_DIR/stderr"; then echo "silent success on no match (22e9)" >&2; exit 1; fi
    grep -q "no single sink matches" "$SCOOT_AUDIO_TEST_DIR/stderr"
    audio_setup "" 0 0 "" '[{"id":42,"info":{"props":{"media.class":"Audio/Sink","node.description":"Same"}}},{"id":43,"info":{"props":{"media.class":"Audio/Sink","node.description":"Same"}}}]' 0 ""
    if ${audioBehaviorSink} set Same 2>"$SCOOT_AUDIO_TEST_DIR/stderr"; then echo "silent success on ambiguity (22e9)" >&2; exit 1; fi
    grep -q "no single sink matches" "$SCOOT_AUDIO_TEST_DIR/stderr"
    echo "ok: sink set refuses no and ambiguous matches"

    # 22f0. Cycle: next after the current default, wrapping past the end.
    audio_setup 'Volume: 0.5' 0 0 "" '[{"id":42,"info":{"props":{"media.class":"Audio/Sink","node.description":"Dummy Output"}}},{"id":43,"info":{"props":{"media.class":"Audio/Sink","node.name":"alsa_out"}}}]' 0 'id 42, type PipeWire:Interface:Node'
    audio_fifo
    audio_shown ${audioBehaviorSink} cycle > /dev/null
    grep -q "set-default 43" "$SCOOT_AUDIO_TEST_DIR/calls"
    printf '%s' 'id 43, type PipeWire:Interface:Node' > "$SCOOT_AUDIO_TEST_DIR/inspect"
    : > "$SCOOT_AUDIO_TEST_DIR/calls"
    audio_fifo
    audio_shown ${audioBehaviorSink} cycle > /dev/null
    grep -q "set-default 42" "$SCOOT_AUDIO_TEST_DIR/calls"
    # ...and with a single sink it stays, saying so.
    audio_setup 'Volume: 0.5' 0 0 "" '[{"id":42,"info":{"props":{"media.class":"Audio/Sink","node.description":"Only"}}}]' 0 'id 42, type PipeWire:Interface:Node'
    audio_fifo
    got=$(audio_shown ${audioBehaviorSink} cycle 2>"$SCOOT_AUDIO_TEST_DIR/stderr")
    grep -q "only one sink, staying" "$SCOOT_AUDIO_TEST_DIR/stderr"
    if grep -q "set-default" "$SCOOT_AUDIO_TEST_DIR/calls"; then echo "cycle moved a single sink (22f0)" >&2; exit 1; fi
    [ "$got" = "0:50" ] || { echo "single-sink cycle showed '$got' (22f0)" >&2; exit 1; }
    echo "ok: sink cycle moves to the next sink and wraps"

    # 22f1. No sinks (or no server): loud.
    audio_setup "" 0 0 "" '[]' 0 ""
    if ${audioBehaviorSink} list 2>"$SCOOT_AUDIO_TEST_DIR/stderr"; then echo "silent success with no sinks (22f1)" >&2; exit 1; fi
    grep -q "no audio sinks" "$SCOOT_AUDIO_TEST_DIR/stderr"
    audio_setup "" 0 0 "" "" 1 ""
    if ${audioBehaviorSink} list 2>"$SCOOT_AUDIO_TEST_DIR/stderr"; then echo "silent success with no server (22f1)" >&2; exit 1; fi
    grep -q "no audio sinks" "$SCOOT_AUDIO_TEST_DIR/stderr"
    echo "ok: no sinks fails loud per entry"

    # 22f2. `show` validates its percent and lands byte-exact; with no
    #      daemon it fails loud instead of wedging.
    if ${audioBehaviorOsd} show 2>"$SCOOT_AUDIO_TEST_DIR/stderr"; then echo "silent success on missing percent (22f2)" >&2; exit 1; fi
    if ${audioBehaviorOsd} show abc 2>"$SCOOT_AUDIO_TEST_DIR/stderr"; then echo "silent success on a non-number (22f2)" >&2; exit 1; fi
    if ${audioBehaviorOsd} frobnicate 2>/dev/null; then echo "silent success on a bogus command (22f2)" >&2; exit 1; fi
    audio_fifo
    got=$(audio_shown ${audioBehaviorOsd} show 42 muted)
    [ "$got" = "0:42 muted" ] || { echo "show landed '$got', want '0:42 muted' (22f2)" >&2; exit 1; }
    export XDG_RUNTIME_DIR="$SCOOT_AUDIO_TEST_DIR/no-rt"
    mkdir -p "$XDG_RUNTIME_DIR"
    if ${audioBehaviorOsd} show 42 2>"$SCOOT_AUDIO_TEST_DIR/stderr"; then echo "silent success with no daemon (22f2)" >&2; exit 1; fi
    grep -q "no OSD running" "$SCOOT_AUDIO_TEST_DIR/stderr"
    echo "ok: show validates, lands byte-exact, and misses loud with no daemon"
  ''}

    ${lib.optionalString isLinux ''
      # 23. Apps slot content on the fuzzel escape hatch: the pickers
      #     carry the look (linen roles as fuzzel CLI colors,
      #     opaque), the dmenu contract flags, the keyring and the
      #     audio row (the profile turns the audio slot on); lookless
      #     and opted out carry no themed flag at all; the automounter,
      #     judged by udiskie's own matcher under the rules its unit
      #     runs with, mounts USB drives (an encrypted one's unlocked
      #     filesystem included) and leaves the machine's own disks
      #     alone.
      grep -F -q -- "--background-color=f5f1f4ff" ${appsNetPickThemed}
      grep -F -q -- "--text-color=241f33ff" ${appsNetPickThemed}
      grep -F -q -- "--border-color=4b4588ff" ${appsNetPickThemed}
      grep -F -q -- "--selection-color=4b4588ff" ${appsNetPickThemed}
      grep -F -q -- "--selection-text-color=f5f1f4ff" ${appsNetPickThemed}
      grep -F -q -- "--match-color=3d3875ff" ${appsNetPickThemed}
      grep -F -q -- "--prompt-color=241f33ff" ${appsNetPickThemed}
      grep -F -q -- "--background-color=f5f1f4ff" ${appsBluePickThemed}
      grep -F -q -- "--dmenu --prompt='wifi: ' --no-run-if-empty --only-match" ${appsNetPickThemed}
      grep -F -q -- "--dmenu --prompt='bluetooth: ' --no-run-if-empty --only-match" ${appsBluePickThemed}
      grep -F -q 'look/fuzzel.ini' ${appsNetPickThemed}
      grep -F -q 'look/fuzzel.ini' ${appsBluePickThemed}
      grep -q '^scoot_fuzzel_look_flags()' ${appsNetPickThemed}
      grep -q '^scoot_fuzzel_look_flags()' ${appsBluePickThemed}
      grep -F -q 'scoot_fuzzel_look_flags "$LOOK_INI"' ${appsNetPickThemed}
      grep -F -q 'scoot_fuzzel_look_flags "$LOOK_INI"' ${appsBluePickThemed}
      if grep -F -q -- '--config "$LOOK_INI"' ${appsNetPickThemed} ${appsBluePickThemed}; then echo "--config in a picker (the user's config would be replaced)" >&2; exit 1; fi
      grep -F -q "lookup scoot-wifi" ${appsNetPickThemed}
      grep -x -q "AUDIO=1" ${appsBluePickThemed}
      grep -F -q "scoot-audio-sink" ${appsBluePickThemed}
      grep -x -q "AUDIO=0" ${appsBluePick}
      if grep -q -- "--background-color=" ${appsNetPickNoLook}; then echo "themed flag present with no look (23)" >&2; exit 1; fi
      grep -F -q -- "--dmenu --prompt='wifi: '" ${appsNetPickNoLook}
      if grep -q -- "--background-color=" ${appsBluePickTargetOff}; then echo "themed flag present with theming off (23)" >&2; exit 1; fi
      if grep -n '@[A-Z]*@' ${appsNetPickThemed} ${appsBluePickThemed} | grep -v -F '@NAME@'; then echo "a placeholder left unreplaced (23)" >&2; exit 1; fi
      GI_TYPELIB_PATH=${pkgs.glib.out}/lib/girepository-1.0:${pkgs.gobject-introspection}/lib/girepository-1.0 \
        PYTHONPATH=${appsUdiskieModules}/${python3.sitePackages} \
        ${appsUdiskiePython}/bin/python3 ${./apps-udiskie-rules.py} ${lib.escapeShellArg appsUdiskieExec}
      echo "ok: the pickers carry the look, the dmenu contract and their wiring; udiskie mounts USB (encrypted too) and loop images, never the machine's own disks"

      # 23a-i. The WiFi picker, against stub tools (the REAL script from
      #     the module; see `appsStubs` for the files that script each
      #     tool). Every scenario asserts the exit status and what was
      #     (or was not) called.
      export SCOOT_APPS_TEST_DIR="$PWD/apps-test"
      A="$SCOOT_APPS_TEST_DIR"
      mkdir -p "$A"
      net_setup() {
        printf 'wlan0:wifi:connected\neth0:ethernet:connected\nlo:loopback:connected (externally)\n' > "$A/dev"
        printf '0' > "$A/dev-code"
        # Saved: "Home" (named apart from its SSID), WorkNet (out of
        # range), a wired profile.
        printf 'abc-uuid:802-11-wireless\ndef-uuid:802-11-wireless\nxyz-uuid:802-3-ethernet\n' > "$A/connections"
        printf 'abc-uuid\tHomeNet\ndef-uuid\tWorkNet\n' > "$A/ssids"
        printf 'Caf\xc3\xa9:WPA2\nHomeNet:WPA2\nHotel\\: Lobby:WPA1 WPA2\nOpenNet:\nHomeNet:WPA2\n:WPA2\nCorp:WPA2 802.1X\n' > "$A/scan"
        printf 'hunter22' > "$A/secret"
        printf '0' > "$A/secret-code"
        printf 'typedkey9' > "$A/psk"
        printf '0' > "$A/psk-code"
        printf '0' > "$A/connect-code"
        printf 'Error: Connection activation failed: Secrets were required, but not provided.\n' > "$A/connect-msg"
        : > "$A/calls"; : > "$A/stdin"; : > "$A/prompts"; : > "$A/menu-input"; : > "$A/pick"; : > "$A/picks"; : > "$A/reuse-uuid"
        : > "$A/connect-codes"; : > "$A/join-sids"; : > "$A/prompt-sids"; rm -f "$A/hold" "$A/joining" "$A/hold-prompt" "$A/prompt-pid"
        printf '0' > "$A/pick-code"
      }
      connects() { grep -c "device wifi connect" "$A/calls" || true; }
      # This shell's session id: every join must run in another (see
      # 23v).
      my_sid() { s=$(cat /proc/$$/stat); s=''${s##*) }; set -- $s; printf '%s\n' "$4"; }
      MY_SID=$(my_sid)
      joins_detached() { [ -s "$A/join-sids" ] && ! grep -F -x -q "$MY_SID" "$A/join-sids"; }

      # 23a. List: in range and saved first (by SSID, whatever the
      #      profile is named), then the rest in range in scan order,
      #      then saved but out of range -- each once, a colon-carrying
      #      SSID one row, hidden (empty) SSIDs and the wired profile out.
      net_setup
      got=$(${appsNetPick} list)
      want=$(printf 'HomeNet\nCaf\xc3\xa9\nHotel: Lobby\nOpenNet\nCorp\nWorkNet')
      [ "$got" = "$want" ] || { echo "list showed '$got', want '$want' (23a)" >&2; exit 1; }
      echo "ok: list orders saved-in-range, in range, saved, escapes intact"

      # 23b. No WiFi device (a VM, a headless box) -- or one whose radio
      #      is off -- fails loud, naming it.
      net_setup
      printf 'eth0:ethernet:connected\n' > "$A/dev"
      if ${appsNetPick} list 2>"$A/stderr"; then echo "silent success with no wifi device (23b)" >&2; exit 1; fi
      grep -q "no usable Wi-Fi device" "$A/stderr"
      printf 'wlan0:wifi:unavailable\n' > "$A/dev"
      if ${appsNetPick} pick 2>"$A/stderr"; then echo "silent success with the radio off (23b)" >&2; exit 1; fi
      grep -q "no usable Wi-Fi device" "$A/stderr"
      [ ! -s "$A/menu-input" ] || { echo "menu opened with no wifi device (23b)" >&2; exit 1; }
      echo "ok: no usable wifi device fails loud, no menu"

      # 23c. No NetworkManager: nmcli's own error carried, loud.
      net_setup
      printf 'Error: NetworkManager is not running.' > "$A/dev"
      printf '8' > "$A/dev-code"
      if ${appsNetPick} list 2>"$A/stderr"; then echo "silent success with no daemon (23c)" >&2; exit 1; fi
      grep -q "NetworkManager is not answering (Error: NetworkManager is not running.)" "$A/stderr"
      echo "ok: no daemon fails loud with nmcli's reason"

      # 23d. A saved network goes up by its profile's UUID, matched by
      #      SSID (no secret, no prompt).
      net_setup
      ${appsNetPick} connect HomeNet
      grep -F -x -q "nmcli connection up uuid abc-uuid" "$A/calls"
      [ "$(connects)" = 0 ] && [ ! -s "$A/prompts" ] || { echo "saved network re-joined or prompted (23d)" >&2; exit 1; }
      joins_detached || { echo "saved join ran in the caller's session (23d)" >&2; exit 1; }
      echo "ok: saved networks go up by UUID, matched by SSID"

      # 23e. An open network joins directly: no key asked, none sent.
      net_setup
      ${appsNetPick} connect OpenNet
      grep -F -x -q "nmcli device wifi connect OpenNet" "$A/calls"
      [ ! -s "$A/stdin" ] && [ ! -s "$A/prompts" ] || { echo "key asked of an open network (23e)" >&2; exit 1; }
      joins_detached || { echo "open join ran in the caller's session (23e)" >&2; exit 1; }
      echo "ok: open networks join directly"

      # 23f. A secured network with a key in the keyring joins with it
      #      -- on stdin through `--ask`, never in an argument.
      net_setup
      ${appsNetPick} connect "Caf$(printf '\xc3\xa9')"
      grep -F -x -q "nmcli --ask device wifi connect Caf$(printf '\xc3\xa9')" "$A/calls"
      [ "$(cat "$A/stdin")" = hunter22 ] || { echo "keyring key not on stdin (23f)" >&2; exit 1; }
      if grep -q hunter22 "$A/calls"; then echo "key in an argument (23f)" >&2; exit 1; fi
      [ ! -s "$A/prompts" ] || { echo "prompted with a key in the keyring (23f)" >&2; exit 1; }
      joins_detached || { echo "secured join ran in the caller's session (23f)" >&2; exit 1; }
      echo "ok: keyring keys travel on stdin; every join runs in a session of its own"

      # 23g. No key in the keyring: a masked prompt naming the network,
      #      the typed key on stdin.
      net_setup
      : > "$A/secret"; printf '1' > "$A/secret-code"
      ${appsNetPick} connect "Hotel: Lobby"
      [ "$(cat "$A/prompts")" = "key for Hotel: Lobby: " ] || { echo "prompt was '$(cat "$A/prompts")' (23g)" >&2; exit 1; }
      [ "$(cat "$A/stdin")" = typedkey9 ] || { echo "typed key not on stdin (23g)" >&2; exit 1; }
      if grep -q typedkey9 "$A/calls"; then echo "typed key in an argument (23g)" >&2; exit 1; fi
      echo "ok: no keyring key prompts, masked, and sends on stdin"

      # 23g2. A cancelled (or empty) prompt joins nothing, exit 0.
      net_setup
      : > "$A/secret"; printf '1' > "$A/secret-code"
      printf '1' > "$A/psk-code"
      ${appsNetPick} connect "Hotel: Lobby"
      : > "$A/psk"; printf '0' > "$A/psk-code"
      ${appsNetPick} connect "Hotel: Lobby"
      [ "$(connects)" = 0 ] || { echo "cancelled prompt joined (23g2)" >&2; exit 1; }
      echo "ok: a cancelled prompt joins nothing"

      # 23g3. A wrong typed key: loud with nmcli's reason, one join (a
      #       typed key is never asked for twice), and the stale profile
      #       the failed first join left is removed (the next pick asks
      #       again).
      net_setup
      : > "$A/secret"; printf '1' > "$A/secret-code"
      printf '4' > "$A/connect-code"
      if ${appsNetPick} connect "Hotel: Lobby" 2>"$A/stderr"; then echo "silent success on a wrong key (23g3)" >&2; exit 1; fi
      grep -q "Secrets were required" "$A/stderr"
      grep -F -x -q "nmcli connection delete uuid stale-uuid" "$A/calls"
      [ "$(connects)" = 1 ] && [ "$(wc -l < "$A/prompts")" = 1 ] || { echo "a wrong typed key re-prompted (23g3)" >&2; exit 1; }
      # ...the same with no saved profile at all (an empty snapshot is
      # still a snapshot: every profile after it is the join's)...
      net_setup
      : > "$A/secret"; printf '1' > "$A/secret-code"
      printf '4' > "$A/connect-code"
      : > "$A/connections"; : > "$A/ssids"
      if ${appsNetPick} connect "Hotel: Lobby" 2>/dev/null; then echo "silent success on a wrong key (23g3)" >&2; exit 1; fi
      grep -F -x -q "nmcli connection delete uuid stale-uuid" "$A/calls" || { echo "empty snapshot skipped the cleanup (23g3)" >&2; exit 1; }
      # ...but a profile that was already there is never deleted: here
      # one whose SSID the first listing missed, which the join then
      # reused (`reuse-uuid`).
      net_setup
      : > "$A/secret"; printf '1' > "$A/secret-code"
      printf '4' > "$A/connect-code"
      printf 'kept-uuid:802-11-wireless\n' >> "$A/connections"
      printf 'kept-uuid' > "$A/reuse-uuid"
      if ${appsNetPick} connect "Hotel: Lobby" 2>/dev/null; then echo "silent success on a wrong key (23g3)" >&2; exit 1; fi
      if grep -q "connection delete" "$A/calls"; then echo "deleted a profile that predated the join (23g3)" >&2; exit 1; fi
      : > "$A/reuse-uuid"
      echo "ok: a failed first join fails loud and leaves no stale profile, and keeps older ones"

      # 23g5. A keyring key the network refuses (a stale entry): the
      #       prompt at once, saying so, and the typed key joins -- the
      #       refused key's profile removed, so no pick ever retries it.
      net_setup
      printf '4\n0\n' > "$A/connect-codes"
      ${appsNetPick} connect "Hotel: Lobby"
      [ "$(cat "$A/prompts")" = "key for Hotel: Lobby (the keyring's was refused): " ] || { echo "re-prompt was '$(cat "$A/prompts")' (23g5)" >&2; exit 1; }
      [ "$(cat "$A/stdin")" = "$(printf 'hunter22\ntypedkey9')" ] || { echo "joins got '$(cat "$A/stdin")' (23g5)" >&2; exit 1; }
      grep -F -x -q "nmcli connection delete uuid stale-uuid" "$A/calls"
      if grep -q "hunter22\|typedkey9" "$A/calls"; then echo "key in an argument (23g5)" >&2; exit 1; fi
      # ...the re-prompt in the caller's own session (where the bar's
      # group kill reaches it: 23g6), both joins in another...
      [ "$(cat "$A/prompt-sids")" = "$MY_SID" ] || { echo "the re-prompt ran in session '$(cat "$A/prompt-sids")', not the caller's $MY_SID (23g5)" >&2; exit 1; }
      [ "$(wc -l < "$A/join-sids")" = 2 ] && joins_detached || { echo "joins ran in sessions '$(cat "$A/join-sids")' (23g5)" >&2; exit 1; }
      # ...a re-prompted key refused in turn is not asked for again...
      net_setup
      printf '4\n4\n' > "$A/connect-codes"
      if ${appsNetPick} connect "Hotel: Lobby" 2>"$A/stderr"; then echo "silent success on a refused re-prompted key (23g5)" >&2; exit 1; fi
      grep -q "Secrets were required" "$A/stderr"
      [ "$(connects)" = 2 ] && [ "$(wc -l < "$A/prompts")" = 1 ] || { echo "a refused re-prompted key asked again (23g5)" >&2; exit 1; }
      # ...a cancelled re-prompt joins nothing more...
      net_setup
      printf '4' > "$A/connect-code"
      printf '1' > "$A/psk-code"
      ${appsNetPick} connect "Hotel: Lobby"
      [ "$(connects)" = 1 ] || { echo "a cancelled re-prompt joined (23g5)" >&2; exit 1; }
      # ...and a refusal that is not about the key (out of range, say)
      # asks for nothing.
      net_setup
      printf '4' > "$A/connect-code"
      printf 'Error: Connection activation failed: The Wi-Fi network could not be found.\n' > "$A/connect-msg"
      if ${appsNetPick} connect "Hotel: Lobby" 2>"$A/stderr"; then echo "silent success (23g5)" >&2; exit 1; fi
      grep -q "could not be found" "$A/stderr"
      [ ! -s "$A/prompts" ] || { echo "prompted for a refusal that was not the key's (23g5)" >&2; exit 1; }
      echo "ok: a refused keyring key falls back to the prompt once, only for its secrets"

      # 23g6. The bar reopening its menu while that re-prompt is open
      #       closes it, as it closes the first prompt: left open, it
      #       would hold fuzzel's lock and every later menu (and the
      #       launcher) would fail to open. Started as the bar starts
      #       it, leading a group of its own; killed as `end_child`
      #       kills it.
      net_setup
      printf '4' > "$A/connect-code"
      printf 'Hotel: Lobby' > "$A/pick"
      printf 'Hotel: Lobby\n' > "$A/feed"
      : > "$A/hold-prompt"
      ${pkgs.util-linux}/bin/setsid ${appsNetPick} menu < "$A/feed" > /dev/null 2>&1 &
      bar_child=$!
      n=0; while [ ! -s "$A/prompt-pid" ] && [ "$n" -lt 200 ]; do sleep 0.05; n=$((n + 1)); done
      [ -s "$A/prompt-pid" ] || { echo "the re-prompt never opened (23g6)" >&2; exit 1; }
      prompt=$(cat "$A/prompt-pid")
      kill -TERM -- "-$bar_child" 2>/dev/null || true
      sleep 0.1
      kill -KILL -- "-$bar_child" 2>/dev/null || true
      wait "$bar_child" 2>/dev/null || true
      sleep 0.1
      # Alive: in the process table and not a zombie (an orphan's
      # zombie lingers until the sandbox's init reaps it).
      alive() { s=$(cat "/proc/$1/stat" 2>/dev/null) || return 1; s=''${s##*) }; set -- $s; [ "$1" != Z ]; }
      if alive "$prompt"; then
        rm -f "$A/hold-prompt"
        echo "the re-prompt outlived the bar's group kill (23g6)" >&2; exit 1
      fi
      rm -f "$A/hold-prompt"
      [ "$(connects)" = 1 ] || { echo "a killed re-prompt joined (23g6)" >&2; exit 1; }
      echo "ok: the bar's group kill closes a re-prompt too"

      # 23g4. Out of range, or enterprise: loud before any prompt.
      net_setup
      if ${appsNetPick} connect Nowhere 2>"$A/stderr"; then echo "silent success out of range (23g4)" >&2; exit 1; fi
      grep -q "is not in range" "$A/stderr"
      if ${appsNetPick} connect Corp 2>"$A/stderr"; then echo "silent success on 802.1X (23g4)" >&2; exit 1; fi
      grep -q "enterprise (802.1X)" "$A/stderr"
      [ "$(connects)" = 0 ] && [ ! -s "$A/prompts" ] || { echo "prompted or joined out of range / 802.1X (23g4)" >&2; exit 1; }
      if ${appsNetPick} connect 2>/dev/null; then echo "silent success with no SSID (23g4)" >&2; exit 1; fi
      echo "ok: out of range and enterprise fail loud before a prompt"

      # 23h. A cancelled pick exits 0 having joined nothing (the menu
      #      was offered the list).
      net_setup
      printf '1' > "$A/pick-code"
      ${appsNetPick} pick
      [ "$(connects)" = 0 ] || { echo "cancelled pick joined (23h)" >&2; exit 1; }
      grep -F -x -q "Hotel: Lobby" "$A/menu-input" || { echo "menu offered '$(cat "$A/menu-input")' (23h)" >&2; exit 1; }
      echo "ok: cancel joins nothing"

      # 23i. A picked row joins (the menu's exact bytes, colon and all).
      net_setup
      printf 'Hotel: Lobby' > "$A/pick"
      ${appsNetPick} pick
      grep -F -x -q "nmcli --ask device wifi connect Hotel: Lobby" "$A/calls"
      echo "ok: picked rows join"

      # 23i2. The bar-fed menu: stdin's SSIDs through the menu into
      #       `connect`; an empty feed (the bar's scan before its first
      #       result) shows nothing and joins nothing.
      net_setup
      printf 'HomeNet' > "$A/pick"
      printf 'HomeNet\nOpenNet\n' | ${appsNetPick} menu
      grep -F -x -q "nmcli connection up uuid abc-uuid" "$A/calls"
      [ "$(cat "$A/menu-input")" = "$(printf 'HomeNet\nOpenNet')" ] || { echo "menu fed '$(cat "$A/menu-input")' (23i2)" >&2; exit 1; }
      net_setup
      : > "$A/pick"; printf '1' > "$A/pick-code"
      printf ''' | ${appsNetPick} menu
      [ ! -s "$A/calls" ] || { echo "empty feed called nmcli (23i2)" >&2; exit 1; }
      echo "ok: the bar-fed menu joins fed rows, empty stays quiet"

      # 23i3. The theme at launch: without a live look the menu
      #      carries the eval-time flags, with one it carries the live
      #      look's colors as flags (the user's own config is read by
      #      default: no config-file flag anywhere), and the pick still
      #      joins either way. The live values differ from the eval-time
      #      theme on purpose, so the flags prove which file was read.
      net_setup
      rm -f "$A/menu-argv"
      printf 'HomeNet' > "$A/pick"
      printf 'HomeNet\nOpenNet\n' | ${appsNetPickStubThemed} menu
      grep -F -x -q "nmcli connection up uuid abc-uuid" "$A/calls"
      grep -F -q -- "--background-color=f5f1f4ff" "$A/menu-argv" || { echo "eval-time theme missing from the menu argv (23i3): '$(cat "$A/menu-argv")'" >&2; exit 1; }
      net_setup
      rm -f "$A/menu-argv"
      mkdir -p "$A/look-live/look"
      printf '%s\n' "[colors]" "background=1f1f28ff" "selection=c0a36eff" > "$A/look-live/look/fuzzel.ini"
      printf 'HomeNet' > "$A/pick"
      printf 'HomeNet\nOpenNet\n' | SCOOT_LOOK_STATE="$A/look-live" ${appsNetPickStubThemed} menu
      grep -F -x -q "nmcli connection up uuid abc-uuid" "$A/calls"
      grep -F -q -- "--background-color=1f1f28ff" "$A/menu-argv" || { echo "live background missing from the menu argv (23i3): '$(cat "$A/menu-argv")'" >&2; exit 1; }
      grep -F -q -- "--selection-color=c0a36eff" "$A/menu-argv" || { echo "live selection missing from the menu argv (23i3)" >&2; exit 1; }
      if grep -F -q -- "--background-color=f5f1f4ff" "$A/menu-argv"; then echo "stale eval-time theme beside the live look (23i3)" >&2; exit 1; fi
      if grep -F -q -- "--config" "$A/menu-argv"; then echo "a config-file flag reached the menu (23i3)" >&2; exit 1; fi
      echo "ok: the menu carries the eval-time theme, or the live look's colors as flags"

      # 23v. The bar reopening its menu (or replacing a connect) ends the
      #      old one's whole process group, SIGKILL 100 ms after SIGTERM
      #      (scootbar `end_child`): a join already under way outlives
      #      that, and its failed-join cleanup still runs. The picker is
      #      started as the bar starts it, leading a group of its own.
      net_setup
      : > "$A/secret"; printf '1' > "$A/secret-code"
      printf '4' > "$A/connect-code"
      printf 'Hotel: Lobby' > "$A/pick"
      printf 'Hotel: Lobby\n' > "$A/feed"
      : > "$A/hold"
      ${pkgs.util-linux}/bin/setsid ${appsNetPick} menu < "$A/feed" > /dev/null 2>&1 &
      bar_child=$!
      n=0; while [ ! -e "$A/joining" ] && [ "$n" -lt 200 ]; do sleep 0.05; n=$((n + 1)); done
      [ -e "$A/joining" ] || { echo "the join never started (23v)" >&2; exit 1; }
      kill -TERM -- "-$bar_child" 2>/dev/null || true
      sleep 0.1
      kill -KILL -- "-$bar_child" 2>/dev/null || true
      wait "$bar_child" 2>/dev/null || true
      rm -f "$A/hold"
      n=0; while ! grep -F -x -q "nmcli connection delete uuid stale-uuid" "$A/calls" && [ "$n" -lt 200 ]; do sleep 0.05; n=$((n + 1)); done
      grep -F -x -q "nmcli connection delete uuid stale-uuid" "$A/calls" || { echo "the group kill cut the join before its cleanup (23v)" >&2; exit 1; }
      # (The detached join ends on its own; let it finish before the
      # next scenario resets the files under it.)
      sleep 0.3
      echo "ok: a join outlives the bar's group kill, cleanup included"

      # 23j-r. The Bluetooth picker, against the same stub shape.
      blue_setup() {
        printf 'Controller AA:BB:CC:DD:EE:FF testbox [default]\n\tPowered: yes\n' > "$A/show"
        printf '0' > "$A/show-code"
        printf 'Device 11:22:33:44:55:66 Headphones\nDevice 77:88:99:AA:BB:CC Sony WH-1000XM4\nDevice 01:02:03:04:05:06 Speaker\nDevice 0A:0B:0C:0D:0E:0F 0A-0B-0C-0D-0E-0F\n' > "$A/devices-all"
        printf 'Device 11:22:33:44:55:66 Headphones\nDevice 77:88:99:AA:BB:CC Sony WH-1000XM4\n' > "$A/devices-Paired"
        printf 'Device 11:22:33:44:55:66 Headphones\n' > "$A/devices-Connected"
        printf 'Device C0:FF:EE:00:00:01 New Mouse\n' > "$A/found"
        printf '0' > "$A/call-code"
        : > "$A/calls"; : > "$A/menu-input"; : > "$A/pick"; : > "$A/picks"; : > "$A/scan-out"
        rm -f "$A"/info-* "$A"/hang-*
        printf '0' > "$A/pick-code"
      }
      bt_calls() { grep -c "^bluetoothctl" "$A/calls" || true; }

      # 23j. List: paired devices, the connected one starred, names
      #      with spaces whole.
      blue_setup
      got=$(${appsBluePick} list)
      want=$(printf '* 11:22:33:44:55:66 Headphones\n  77:88:99:AA:BB:CC Sony WH-1000XM4')
      [ "$got" = "$want" ] || { echo "list showed '$got', want '$want' (23j)" >&2; exit 1; }
      echo "ok: list stars connected devices"

      # 23k. No controller, and no BlueZ at all: each loud, naming
      #      which.
      blue_setup
      printf 'No default controller available\n' > "$A/show"
      if ${appsBluePick} pick 2>"$A/stderr"; then echo "silent success with no controller (23k)" >&2; exit 1; fi
      grep -q "no Bluetooth controller" "$A/stderr"
      : > "$A/show"; printf '1' > "$A/show-code"
      if ${appsBluePick} list 2>"$A/stderr"; then echo "silent success with no BlueZ (23k)" >&2; exit 1; fi
      grep -q "BlueZ is not answering" "$A/stderr"
      [ ! -s "$A/menu-input" ] || { echo "menu opened with no controller (23k)" >&2; exit 1; }
      # ...and a BlueZ that never answers (bluetoothctl waits forever
      # for a bluetoothd that is not on the bus) is bounded: loud
      # within the 5 s query bound (plus the 2 s SIGKILL grace), not
      # hung.
      blue_setup
      : > "$A/hang-show"
      t0=$(date +%s)
      if ${appsBluePick} list 2>"$A/stderr"; then echo "silent success with a hung BlueZ (23k)" >&2; exit 1; fi
      t1=$(date +%s)
      grep -q "BlueZ is not answering (no reply within 5 s" "$A/stderr" || { echo "a hung BlueZ said '$(cat "$A/stderr")', not its bound (23k)" >&2; exit 1; }
      [ $((t1 - t0)) -le 8 ] || { echo "a hung BlueZ held the picker $((t1 - t0)) s (23k)" >&2; exit 1; }
      echo "ok: no controller, no BlueZ and a hung BlueZ fail loud, no menu"

      # 23l. Toggle from the menu: the connected row disconnects; a
      #      paired row with a spaced name connects by its MAC.
      blue_setup
      printf '* 11:22:33:44:55:66 Headphones' > "$A/pick"
      ${appsBluePick} pick
      grep -F -x -q "bluetoothctl disconnect 11:22:33:44:55:66" "$A/calls"
      blue_setup
      printf '  77:88:99:AA:BB:CC Sony WH-1000XM4' > "$A/pick"
      ${appsBluePick} pick
      grep -F -x -q "bluetoothctl connect 77:88:99:AA:BB:CC" "$A/calls"
      want=$(printf 'Bluetooth is on (1 connected)\n* 11:22:33:44:55:66 Headphones\n  77:88:99:AA:BB:CC Sony WH-1000XM4\nPair a new device...\nTurn Bluetooth off')
      [ "$(cat "$A/menu-input")" = "$want" ] || { echo "menu offered '$(cat "$A/menu-input")' (23l)" >&2; exit 1; }
      # ...and the menu opens on its state row, which does nothing: a
      # stray Enter on Super+b toggles no device.
      blue_setup
      printf 'Bluetooth is on (1 connected)' > "$A/pick"
      ${appsBluePick} pick || { echo "picking the state row failed (23l)" >&2; exit 1; }
      [ "$(bt_calls)" = 0 ] || { echo "the state row acted: '$(cat "$A/calls")' (23l)" >&2; exit 1; }
      echo "ok: toggle connects and disconnects, the menu offers pair and power, its first row is inert"

      # 23m. connect/disconnect by name; an unpaired one says how to pair.
      blue_setup
      ${appsBluePick} connect "Sony WH-1000XM4"
      grep -F -x -q "bluetoothctl connect 77:88:99:AA:BB:CC" "$A/calls"
      if ${appsBluePick} connect Speaker 2>"$A/stderr"; then echo "silent success on unpaired (23m)" >&2; exit 1; fi
      grep -q "no paired device 'Speaker'" "$A/stderr"
      if ${appsBluePick} disconnect 2>/dev/null; then echo "silent success with no device (23m)" >&2; exit 1; fi
      echo "ok: connect by name, unpaired refused with the pairing command"

      # 23n. Power: off from the menu while on; while off the menu
      #      offers only "on"; a bogus state is usage.
      blue_setup
      printf 'Turn Bluetooth off' > "$A/pick"
      ${appsBluePick} pick
      grep -F -x -q "bluetoothctl power off" "$A/calls"
      blue_setup
      printf 'Controller AA:BB:CC:DD:EE:FF testbox [default]\n\tPowered: no\n' > "$A/show"
      printf 'Turn Bluetooth on' > "$A/pick"
      ${appsBluePick} pick
      [ "$(cat "$A/menu-input")" = "Turn Bluetooth on" ] || { echo "powered-off menu offered '$(cat "$A/menu-input")' (23n)" >&2; exit 1; }
      grep -F -x -q "bluetoothctl power on" "$A/calls"
      if ${appsBluePick} power maybe 2>/dev/null; then echo "silent success on bogus power (23n)" >&2; exit 1; fi
      echo "ok: power toggles from the menu, bogus is usage"

      # 23o. Pair from the keyboard: a scan for its full listen, then
      #      only the new devices offered, the pick paired (no agent
      #      option: bluetoothctl registers none for a one-shot
      #      command), trusted and connected.
      blue_setup
      printf 'Pair a new device...\nC0:FF:EE:00:00:01 New Mouse\n' > "$A/picks"
      ${appsBluePick} pick
      grep -F -x -q "C0:FF:EE:00:00:01 New Mouse" "$A/menu-input" || { echo "pair menu offered '$(cat "$A/menu-input")' (23o)" >&2; exit 1; }
      if grep -q "Headphones" "$A/menu-input"; then echo "pair menu offered a paired device (23o)" >&2; exit 1; fi
      want=$(printf 'bluetoothctl scan on timeout=10\nbluetoothctl pair C0:FF:EE:00:00:01\nbluetoothctl trust C0:FF:EE:00:00:01\nbluetoothctl connect C0:FF:EE:00:00:01')
      [ "$(grep '^bluetoothctl' "$A/calls")" = "$want" ] || { echo "pair ran '$(cat "$A/calls")' (23o)" >&2; exit 1; }
      # ...and a scan BlueZ refuses (an adapter not ready) says so.
      blue_setup
      printf 'Failed to start discovery: org.bluez.Error.NotReady\n' > "$A/scan-out"
      printf 'Pair a new device...\n' > "$A/picks"
      if ${appsBluePick} pick 2>"$A/stderr"; then echo "silent success on a refused scan (23o)" >&2; exit 1; fi
      grep -q "Failed to start discovery: org.bluez.Error.NotReady" "$A/stderr"
      echo "ok: a full-length scan offers only new devices; pair, trust, connect"

      # 23p. A failed pair: loud with bluetoothctl's own reason line
      #      (not the colored event line printed after it), nothing
      #      trusted or connected; a failed connect the same.
      blue_setup
      printf '1' > "$A/call-code"
      if ${appsBluePick} pair Speaker 2>"$A/stderr"; then echo "silent success on a failed pair (23p)" >&2; exit 1; fi
      grep -F -x -q "scoot-bluetooth-pick: Failed to pair: org.bluez.Error.AuthenticationFailed" "$A/stderr" || { echo "reason was '$(cat "$A/stderr")' (23p)" >&2; exit 1; }
      [ "$(bt_calls)" = 1 ] || { echo "went on after a failed pair: '$(cat "$A/calls")' (23p)" >&2; exit 1; }
      blue_setup
      printf '1' > "$A/call-code"
      if ${appsBluePick} connect "Sony WH-1000XM4" 2>"$A/stderr"; then echo "silent success on a failed connect (23p)" >&2; exit 1; fi
      grep -F -q "Failed to connect" "$A/stderr"
      # ...and an action BlueZ never answers ends at its bound, naming
      # it.
      blue_setup
      : > "$A/hang-power"
      printf 'Turn Bluetooth off' > "$A/pick"
      if ${appsBluePick} pick 2>"$A/stderr"; then echo "silent success on a hung power call (23p)" >&2; exit 1; fi
      grep -q "power got no answer within 10 s" "$A/stderr"
      echo "ok: a failed or unanswered action fails loud with its reason and stops"

      # 23q. The bar-fed menu: a fed `Name (connected)` row toggles by
      #      name; an unpaired fed name pairs; a nameless device's
      #      object-path row resolves to its MAC.
      blue_setup
      printf 'Headphones (connected)' > "$A/pick"
      printf 'Headphones (connected)\nSpeaker\n' | ${appsBluePick} menu
      grep -F -x -q "bluetoothctl disconnect 11:22:33:44:55:66" "$A/calls"
      blue_setup
      printf 'Speaker' > "$A/pick"
      printf 'Headphones (connected)\nSpeaker\n' | ${appsBluePick} menu
      grep -F -x -q "bluetoothctl pair 01:02:03:04:05:06" "$A/calls"
      blue_setup
      printf 'dev_0A_0B_0C_0D_0E_0F' > "$A/pick"
      printf 'dev_0A_0B_0C_0D_0E_0F\n' | ${appsBluePick} menu
      grep -F -x -q "bluetoothctl pair 0A:0B:0C:0D:0E:0F" "$A/calls"
      echo "ok: the bar-fed menu toggles paired rows and pairs the rest"

      # 23s. A renamed device: bluetoothctl lists its alias, the bar
      #      shows its own `Name`; both resolve to it.
      blue_setup
      printf 'Device 11:22:33:44:55:66 Headphones\nDevice 77:88:99:AA:BB:CC Desk cans\n' > "$A/devices-Paired"
      printf 'Device 11:22:33:44:55:66 Headphones\nDevice 77:88:99:AA:BB:CC Desk cans\n' > "$A/devices-all"
      printf 'Device 11:22:33:44:55:66\n\tName: Headphones\n\tAlias: Headphones\n' > "$A/info-11:22:33:44:55:66"
      printf 'Device 77:88:99:AA:BB:CC\n\tName: Sony WH-1000XM4\n\tAlias: Desk cans\n' > "$A/info-77:88:99:AA:BB:CC"
      ${appsBluePick} connect "Desk cans"
      grep -F -x -q "bluetoothctl connect 77:88:99:AA:BB:CC" "$A/calls"
      : > "$A/calls"
      printf 'Sony WH-1000XM4' > "$A/pick"
      printf 'Headphones (connected)\nSony WH-1000XM4\n' | ${appsBluePick} menu
      grep -F -x -q "bluetoothctl connect 77:88:99:AA:BB:CC" "$A/calls" || { echo "the bar's name for a renamed device ran '$(cat "$A/calls")' (23s)" >&2; exit 1; }
      echo "ok: a device resolves by its alias or its own name"

      # 23t. Two devices answering to one name: refused, never guessed.
      blue_setup
      printf 'Device 11:22:33:44:55:66 Speaker\nDevice 77:88:99:AA:BB:CC Speaker\n' > "$A/devices-Paired"
      if ${appsBluePick} connect Speaker 2>"$A/stderr"; then echo "silent success on an ambiguous name (23t)" >&2; exit 1; fi
      grep -q "more than one device is named 'Speaker'" "$A/stderr"
      [ "$(bt_calls)" = 0 ] || { echo "an ambiguous name acted: '$(cat "$A/calls")' (23t)" >&2; exit 1; }
      echo "ok: an ambiguous name is refused"

      # 23w. bluez prints a device whose last advertisement carried
      #      neither discoverable flag in bold gray, `ESC[1;30mDevice
      #      MAC alias ESC[0m`, even into a pipe (5.87 `print_device`),
      #      and keeps those flags: paired earbuds can stay gray while
      #      connected. Gray rows list, toggle and resolve like any
      #      other, the colors gone; only the pair list leaves a gray
      #      device out (not in pairing mode).
      blue_setup
      ear=$(printf '\033[1;30mDevice E4:00:00:00:00:03 Nothing Ear (3)\033[0m')
      mouse=$(printf '\033[1;30mDevice E4:00:00:00:00:04 Gray Mouse\033[0m')
      printf 'Device 11:22:33:44:55:66 Headphones\n%s\nDevice 77:88:99:AA:BB:CC Sony WH-1000XM4\n%s\n' "$ear" "$mouse" > "$A/devices-Paired"
      printf 'Device 11:22:33:44:55:66 Headphones\n%s\n' "$ear" > "$A/devices-Connected"
      cp "$A/devices-Paired" "$A/devices-all"
      got=$(${appsBluePick} list)
      want=$(printf '* 11:22:33:44:55:66 Headphones\n* E4:00:00:00:00:03 Nothing Ear (3)\n  77:88:99:AA:BB:CC Sony WH-1000XM4\n  E4:00:00:00:00:04 Gray Mouse')
      [ "$got" = "$want" ] || { echo "list showed '$got', want '$want' (23w)" >&2; exit 1; }
      # ...in the menu, where the connected gray one disconnects...
      printf '* E4:00:00:00:00:03 Nothing Ear (3)' > "$A/pick"
      ${appsBluePick} pick
      [ "$(cat "$A/menu-input")" = "$(printf 'Bluetooth is on (2 connected)\n%s\nPair a new device...\nTurn Bluetooth off' "$want")" ] || { echo "menu offered '$(cat "$A/menu-input")' (23w)" >&2; exit 1; }
      [ "$(grep '^bluetoothctl' "$A/calls")" = "bluetoothctl disconnect E4:00:00:00:00:03" ] || { echo "picking a connected gray device ran '$(cat "$A/calls")' (23w)" >&2; exit 1; }
      # ...by name from a terminal, and from the bar's row (a toggle,
      # never a pair)...
      : > "$A/calls"
      ${appsBluePick} connect "Gray Mouse"
      [ "$(grep '^bluetoothctl' "$A/calls")" = "bluetoothctl connect E4:00:00:00:00:04" ] || { echo "connect of a gray paired device ran '$(cat "$A/calls")' (23w)" >&2; exit 1; }
      : > "$A/calls"
      printf 'Nothing Ear (3) (connected)' > "$A/pick"
      printf 'Nothing Ear (3) (connected)\nGray Mouse\n' | ${appsBluePick} menu
      [ "$(grep '^bluetoothctl' "$A/calls")" = "bluetoothctl disconnect E4:00:00:00:00:03" ] || { echo "the bar's row for a gray device ran '$(cat "$A/calls")' (23w)" >&2; exit 1; }
      # ...while the pair list offers the device in pairing mode, not
      # the gray one the scan also saw.
      : > "$A/calls"
      printf 'Device C0:FF:EE:00:00:01 New Mouse\n\033[1;30mDevice 5A:00:00:00:00:09 Neighbour Buds\033[0m\n' > "$A/found"
      printf 'Pair a new device...\nC0:FF:EE:00:00:01 New Mouse\n' > "$A/picks"
      ${appsBluePick} pick
      [ "$(cat "$A/menu-input")" = "C0:FF:EE:00:00:01 New Mouse" ] || { echo "pair menu offered '$(cat "$A/menu-input")' (23w)" >&2; exit 1; }
      grep -F -x -q "bluetoothctl pair C0:FF:EE:00:00:01" "$A/calls"
      echo "ok: gray (non-discoverable) devices list, toggle and resolve; the pair list leaves them out"

      # 23x. A device whose `info` fails mid-lookup by name (BlueZ
      #      dropped it: "not available") is skipped, not the whole
      #      lookup; a BlueZ that stops answering there still fails
      #      loud at its bound.
      blue_setup
      printf 'Device DE:AD:00:00:00:01 Gone Soon\nDevice 77:88:99:AA:BB:CC Desk cans\n' > "$A/devices-Paired"
      printf 'Device 77:88:99:AA:BB:CC\n\tName: Sony WH-1000XM4\n\tAlias: Desk cans\n' > "$A/info-77:88:99:AA:BB:CC"
      ${appsBluePick} connect "Sony WH-1000XM4" 2>"$A/stderr" || { echo "one failed info sank the lookup: '$(cat "$A/stderr")' (23x)" >&2; exit 1; }
      [ "$(grep '^bluetoothctl' "$A/calls")" = "bluetoothctl connect 77:88:99:AA:BB:CC" ] || { echo "lookup past a failed info ran '$(cat "$A/calls")' (23x)" >&2; exit 1; }
      : > "$A/calls"
      : > "$A/hang-info"
      if ${appsBluePick} connect "Sony WH-1000XM4" 2>"$A/stderr"; then echo "silent success with a hung info (23x)" >&2; exit 1; fi
      grep -q "no reply within 5 s" "$A/stderr" || { echo "a hung info said '$(cat "$A/stderr")' (23x)" >&2; exit 1; }
      [ "$(bt_calls)" = 0 ] || { echo "a hung info acted: '$(cat "$A/calls")' (23x)" >&2; exit 1; }
      rm -f "$A/hang-info"
      echo "ok: a failed info skips its device; a hung one fails loud"

      # 23r. Every call above, modelled on bluez 5.87: none passed
      #      `--timeout` but the scan (with it, a finished command never
      #      quits and exits 0 whatever happened -- a wait the length of
      #      the bound, and a failure read as success), none passed
      #      `--agent` (it registers nothing for a one-shot command), and
      #      every one read /dev/null (a `connect` of a device BlueZ no
      #      longer holds reads its "Scan and connect" answer there).
      if [ -s "$A/misuse" ]; then echo "bluetoothctl misused: $(cat "$A/misuse") (23r)" >&2; exit 1; fi
      if grep -v ' /dev/null$' "$A/stdins"; then echo "bluetoothctl read a stdin other than /dev/null (23r)" >&2; exit 1; fi
      echo "ok: only the scan carries --timeout, no --agent, stdin /dev/null"
    ''}

  ${lib.optionalString isLinux ''
    # 24. Input-method slot content: the candidate theme is a link into
    #     the live look state (the colors render at apply time through
    #     `scoot-look`'s fcitx5 renderer, pinned byte-exact by the
    #     `shipped` Rust gate) and the classic UI
    #     names it on both the light and the dark path. Build-time
    #     greps, not eval asserts: an eval-time read of these
    #     derivations builds them, which breaks evaluating this
    #     system's checks from another platform (the FlakeHub
    #     `--all-systems` gate).
    [ "$(readlink ${
      hmInputMethodThemed.config.xdg.dataFile."fcitx5/themes/scoot-look/theme.conf".source
    })" = "/home/testuser/.local/state/scoot/look/fcitx5/theme.conf" ]
    grep -F -x -q "Theme=scoot-look" ${
      hmInputMethodThemed.config.xdg.configFile."fcitx5/conf/classicui.conf".source
    }
    grep -F -x -q "DarkTheme=scoot-look" ${
      hmInputMethodThemed.config.xdg.configFile."fcitx5/conf/classicui.conf".source
    }
    echo "ok: candidate window follows the live look, both classic UI paths name it"

    # 24b. Night-light wrappers: the temperature resolves at unit start
    #      from the live look fragment only when the look's own warmth is
    #      in effect (linen's 4200, falling back when the link is
    #      missing, unreadable, or out of range). An explicit nightTemp, an
    #      opted-out target, or no look bakes the value in and never reads
    #      the fragment. The manual schedule, the located mode and the
    #      gammastep spelling each carry their own baked flags around that.
    grep -F -q "scoot/look/nightlight" ${nightExec}
    grep -F -q -- "-T 6500" ${nightExec}
    grep -F -q -- "-S 07:00 -s 19:00 -d 900" ${nightExec}
    grep -F -q "temp=4200" ${nightExec}
    if grep -q "scoot/look/nightlight" ${nightLocatedExec}; then echo "fragment read without a look (24b)" >&2; exit 1; fi
    grep -F -q -- "-l 37.33" ${nightLocatedExec}
    grep -F -q -- "-L -121.89" ${nightLocatedExec}
    grep -F -q "temp=3500" ${nightLocatedExec}
    if grep -q -- "-S " ${nightLocatedExec}; then echo "manual schedule in located mode (24b)" >&2; exit 1; fi
    if grep -q "scoot/look/nightlight" ${nightGammaExec}; then echo "fragment read without a look (24b)" >&2; exit 1; fi
    grep -F -q -- "-m wayland" ${nightGammaExec}
    grep -F -q -- '-t "6500:' ${nightGammaExec}
    grep -F -q -- '"37.330000:-121.890000"' ${nightGammaExec}
    grep -F -q -- '"1.000000:1.000000:1.000000"' ${nightGammaExec}
    grep -F -q "temp=3500" ${nightGammaExec}
    if grep -q "scoot/look/nightlight" ${nightUserExec}; then echo "fragment read over an explicit nightTemp (24b)" >&2; exit 1; fi
    grep -F -q "temp=3000" ${nightUserExec}
    if grep -q "scoot/look/nightlight" ${nightTargetOffExec}; then echo "fragment read with the target off (24b)" >&2; exit 1; fi
    grep -F -q "temp=3500" ${nightTargetOffExec}
    echo "ok: night-light wrappers read the live temperature only when the look's warmth is in effect, flags baked around it"

    # 24c. The greeter backdrop is a PNG ReGreet decodes (the shipped
    #      looks' wallpapers are WebP, which neither glycin nor the
    #      greeter's GStreamer reads): its first eight bytes are the PNG
    #      signature, and ReGreet's settings name exactly that file.
    for bg in ${osThemeGreeterDark.config.programs.scoot.greeter.background} ${osThemeGreeterLight.config.programs.scoot.greeter.background}; do
      sig=$(head -c 8 "$bg" | od -An -tx1 | tr -d ' \n')
      if [ "$sig" != 89504e470d0a1a0a ]; then echo "greeter backdrop $bg is not a PNG (24c): $sig" >&2; exit 1; fi
    done
    grep -F -q 'path = "${osThemeGreeterDark.config.programs.scoot.greeter.background}"' ${
      (pkgs.formats.toml { }).generate "regreet-dark.toml"
        osThemeGreeterDark.config.services.displayManager.regreet.settings
    }
    echo "ok: the greeter backdrop is a PNG, and ReGreet's settings name it"

    # 24d. The ReGreet launcher (`greeter.softwareRendering`): the
    #      module's own "auto" launcher checks `/dev/dri/renderD*` and
    #      never overrides a set `GDK_DISABLE`; run against fake trees
    #      (a relative `dri`), "auto" exports `GDK_DISABLE=gl,vulkan`
    #      only with no render node, "on" always, a user's own value
    #      (even empty) stands, and arguments pass through.
    grep -F -q 'for node in /dev/dri/renderD*; do' ${launcherOf { }}
    grep -F -q 'export GDK_DISABLE=gl,vulkan' ${launcherOf { }}
    grep -F -q 'if [ -z "''${GDK_DISABLE+set}" ]; then' ${launcherOf { }}
    grep -F -q 'exec ${lib.getExe stubRegreet} "$@"' ${launcherOf { }}
    expect() {
      if [ "$1" != "$2" ]; then echo "regreet launcher (24d): got '$1', want '$2'" >&2; exit 1; fi
    }
    auto=${launcherOf { driDir = "dri"; }}
    on=${
      launcherOf {
        driDir = "dri";
        softwareRendering = "on";
      }
    }
    work=$(mktemp -d); cd "$work"
    # No dri directory at all (a container, a VM with no display device).
    expect "$(env -u GDK_DISABLE $auto)" "GDK_DISABLE=gl,vulkan args="
    # A dri directory with only a card node (simpledrm, vkms): no GPU.
    mkdir dri; touch dri/card0
    expect "$(env -u GDK_DISABLE $auto --x 'a b')" "GDK_DISABLE=gl,vulkan args=--x a b"
    # A render node: GTK keeps its GPU renderer.
    touch dri/renderD128
    expect "$(env -u GDK_DISABLE $auto)" "GDK_DISABLE=<unset> args="
    expect "$(env -u GDK_DISABLE $on)" "GDK_DISABLE=gl,vulkan args="
    # A user's own GDK_DISABLE stands, even empty, in both modes.
    rm dri/renderD128
    expect "$(GDK_DISABLE=vulkan $auto)" "GDK_DISABLE=vulkan args="
    expect "$(GDK_DISABLE= $auto)" "GDK_DISABLE= args="
    expect "$(GDK_DISABLE=vulkan $on)" "GDK_DISABLE=vulkan args="
    cd /; rm -rf "$work"
    echo "ok: the ReGreet launcher sets GDK_DISABLE=gl,vulkan only with no render node (or \"on\"), never over a set value"
  ''}

  touch $out
  echo "scoot-modules: all file-content checks passed"
''
# MARKER-W4-001
