{
  # On Linux this flake builds the whole compositor; on macOS the same
  # `scoot` is client-only (the compositor is left out, `scoot msg` is the
  # remote-control client) -- so the top level names both.
  description = "scoot: a scrolling-tiling Wayland compositor that runs without a GPU (on macOS, client-only: the scoot msg remote-control client)";

  # Prebuilt binaries of this flake's own packages, pushed by CI
  # (.github/workflows/nix-build.yml) on every merge to main. A flake's
  # `nixConfig` is *not* silently trusted: Nix asks whether to accept it on
  # first use (unless `accept-flake-config` is set), and substituter
  # settings from it apply only to trusted users -- see site/content/docs/start/binary-cache.md#use-it, which
  # shows the explicit `nix.settings` / `nix.conf` form that needs no
  # prompt and works for untrusted users too.
  nixConfig = {
    extra-substituters = [ "https://scoot-sh.cachix.org" ];
    extra-trusted-public-keys = [
      "scoot-sh.cachix.org-1:QMj7CMw8uqZxrvqqm6SggdxTHz6Q4prt30ydDcXJXCo="
    ];
  };

  # Pinned by rev (bumped on purpose; devenv.yaml carries the same rev). vm/
  # follows nixos-unstable through its own lock and may differ.
  inputs.nixpkgs.url = "github:NixOS/nixpkgs/78cc855faf4382e44b781c23bf9f456b924ef0e2";

  # Picks the tests that an edit can reach, for `nix develop` only.
  # Pinned by rev like the others.
  inputs.bloodtest = {
    url = "github:steveyackey/bloodtest/afb25194ff091a139b91d52bce9032b68ffb2e48";
    inputs.nixpkgs.follows = "nixpkgs";
  };

  # The Blood compiler, by blood-nix's commit: what it mends between two releases of
  # Blood has no tag. `scripts/update-blood` moves this.
  inputs.blood-nix = {
    url = "github:steveyackey/blood-nix/c835aec6768852f281dde5bf1c963b04c26b1f81";
    inputs.nixpkgs.follows = "nixpkgs";
  };

  outputs =
    {
      self,
      nixpkgs,
      bloodtest,
      blood-nix,
    }:
    let
      systems = [
        "aarch64-linux"
        "x86_64-linux"
        "aarch64-darwin"
        # No `x86_64-darwin`: nixpkgs dropped that platform in 26.11, and
        # in the pinned rev `legacyPackages.x86_64-darwin` throws at
        # eval, so no per-system definition can even be reached. Keeping
        # it would mean repinning the whole tree (and vm/ with it) to
        # 26.05, whose security fixes end with 2026, for a platform Apple
        # itself discontinued.
      ];
      forEach = f: nixpkgs.lib.genAttrs systems (system: f nixpkgs.legacyPackages.${system});
      # The repository's one version (docs/versioning.md).
      repoVersion = nixpkgs.lib.trim (builtins.readFile ./VERSION);
      # The compiler for these packages' system.
      bloodFor = pkgs: blood-nix.packages.${pkgs.stdenv.hostPlatform.system}.blood;
      # What builds with it.
      bloodLibFor = pkgs: blood-nix.lib.${pkgs.stdenv.hostPlatform.system};
      # scoot and its apps, built from src/.
      bloodApps =
        pkgs:
        pkgs.callPackage ./nix/blood-apps.nix {
          version = repoVersion;
          blood = bloodFor pkgs;
          bloodLib = bloodLibFor pkgs;
        };
      # What the module wrappers below fill the `package` options from.
      builtFor = pkgs: self.packages.${pkgs.stdenv.hostPlatform.system} or { };
    in
    {
      # `nix build` / `nix run`, for getting the binaries without a dev shell.
      # Each program is written in Blood and comes from nix/blood-apps.nix
      # (docs/PACKAGE.md). `scoot` is the whole compositor and the `scoot msg`
      # client; Linux builds append nixpkgs' Xwayland to its `PATH` (X11 apps
      # under `--xwayland` -- see site/content/docs/scoot/xwayland.md). On
      # Darwin it is the client (`scoot msg` drives a compositor running
      # elsewhere, e.g. in a VM), and `scoot --headless` there exits with a
      # message saying exactly that.
      packages = forEach (
        pkgs:
        let
          blood = (bloodApps pkgs).packages;
        in
        {
          # On Linux the compositor, on Darwin the client-only build (`scoot
          # msg` drives a compositor elsewhere).
          default = blood.scoot;
        }
        # Each program, and beside it the name it had in 0.10: `scoot-blood` is
        # `scoot`. On Darwin scoot and scoot-look alone.
        // blood
        // pkgs.lib.mapAttrs' (name: pkgs.lib.nameValuePair "${name}-blood") blood
        // pkgs.lib.optionalAttrs (pkgs.stdenv.hostPlatform.system == "x86_64-linux") {
          # The docs site (site/, nix/docs-site.nix): Markdown built by
          # redpen (nix/redpen.nix). x86_64-linux only: the lab's pnpm deps
          # hash is that system's, and fetchPnpmDeps vendors a different tree
          # on aarch64 and Darwin, so the package declares that one platform
          # and is not offered elsewhere.
          # It serves the design lab (lab/, nix/design-lab.nix, its own
          # derivation) at /lab/; `.#docs-site.lab` builds the lab alone.
          # It declares the Unsplash License of the evergreen screenshots
          # it shows (NOTICE), which nixpkgs counts unfree, so it is built
          # from a package set that allows that one licence and nothing
          # else (nix/lib/allow-unsplash-only.nix): `nix build .#docs-site`
          # and `nix flake check` need no `allowUnfree`. Every other output
          # stays on `pkgs`, nixpkgs' default config.
          docs-site =
            let
              docsPkgs = import nixpkgs {
                localSystem = pkgs.stdenv.hostPlatform.system;
                overlays = [ ];
                config.allowUnfreePredicate = import ./nix/lib/allow-unsplash-only.nix {
                  inherit (pkgs) lib;
                };
              };
            in
            docsPkgs.callPackage ./nix/docs-site.nix {
              design-lab = docsPkgs.callPackage ./nix/design-lab.nix { };
              redpen = docsPkgs.callPackage ./nix/redpen.nix { };
            };
        }
        // pkgs.lib.optionalAttrs pkgs.stdenv.hostPlatform.isLinux {
          # The desktop profile's default cursor theme (Mocu white plus
          # Mocu-Black), built from the vendored SVGs scoot also draws
          # as its built-in cursors (see nix/mocu-cursor-theme.nix).
          mocu-cursor-theme = pkgs.callPackage ./nix/mocu-cursor-theme.nix { };
          # scootbar with a nixpkgs font as its default `--font`, so
          # `nix run .#scootbar-demo` shows a clock on a box with no font
          # where the bar looks; a separate output so `scootbar` never
          # carries one (see nix/scootbar-demo.nix).
          scootbar-demo = pkgs.callPackage ./nix/scootbar-demo.nix { inherit (blood) scootbar; };
          # `nix run .#promo`: the promo screenshots and clips, shot in a
          # NixOS VM (see nix/promo.nix).
          promo = pkgs.callPackage ./nix/promo.nix {
            binaries = [
              blood.scoot
              blood.scoot-look
              blood.scootbg
              blood.scootbar
              blood.scootnotify
              blood.scootlaunch
              blood.scootlock
            ];
          };
          # Every program under one roof.
          scoot-blood-all = (bloodApps pkgs).all;
        }
      );

      # So `nix run . -- --headless -- foot` and `nix run . -- msg windows`
      # work, `nix run .#scoot -- --headless --xwayland -- xterm` the XWayland
      # one (Linux only, Xwayland on `PATH` via the wrapper),
      # `nix run .#scootbar -- daemon --font
      # F` the bar and `nix run .#scootbar-demo` the bar with a font (Linux
      # only). Each `mainProgram` would resolve
      # without the explicit naming; keeping it explicit rather than implied.
      apps = forEach (
        pkgs:
        {
          default = {
            type = "app";
            program = pkgs.lib.getExe self.packages.${pkgs.stdenv.hostPlatform.system}.default;
          };
        }
        # `nix run .#scootbg-blood`: each program under its name in 0.10.
        //
          nixpkgs.lib.mapAttrs
            (_: p: {
              type = "app";
              program = pkgs.lib.getExe p;
            })
            (
              nixpkgs.lib.filterAttrs (
                name: _: nixpkgs.lib.hasSuffix "-blood" name
              ) self.packages.${pkgs.stdenv.hostPlatform.system}
            )
        // nixpkgs.lib.optionalAttrs pkgs.stdenv.hostPlatform.isLinux {
          scootbar = {
            type = "app";
            program = pkgs.lib.getExe self.packages.${pkgs.stdenv.hostPlatform.system}.scootbar;
          };
          scootbar-demo = {
            type = "app";
            program = pkgs.lib.getExe self.packages.${pkgs.stdenv.hostPlatform.system}.scootbar-demo;
          };
          promo = {
            type = "app";
            program = pkgs.lib.getExe self.packages.${pkgs.stdenv.hostPlatform.system}.promo;
          };
        }
      );

      # The contents live in nix/dev-shell.nix, shared with devenv.nix, so
      # `nix develop` and `devenv shell` cannot drift apart: the Blood
      # compiler, the libraries the programs open, the smoke test's tools, and
      # an `$XDG_RUNTIME_DIR` and a UTF-8 `LANG` for boxes that set neither.
      # `scripts/update-blood` moves the compiler to a newer release.
      devShells = forEach (
        pkgs:
        let
          dev = import ./nix/dev-shell.nix {
            inherit pkgs;
            blood = bloodFor pkgs;
          };
        in
        rec {
          default = pkgs.mkShell {
            nativeBuildInputs = dev.tools ++ [
              bloodtest.packages.${pkgs.stdenv.hostPlatform.system}.default
            ];
            # The compositor's C libraries exist only on Linux; the client
            # builds anywhere.
            buildInputs = dev.compositorDeps;
            SCOOT_TEST_FONTS = (bloodApps pkgs).testFonts;
            # What Blood compiled is shared by all checkouts, and Blood keeps it
            # to this many GB. Each checkout's store is trimmed by the script.
            BLOOD_CACHE_MAX_GB = "2";
            # LIBRARY_PATH is for the linker. On LD_LIBRARY_PATH goes libglvnd
            # alone: libEGL.so.1 is opened by name, NixOS has no global one, and
            # it finds the host's own driver. Mesa there would hide that driver.
            #
            # /tmp, as a socket's path has 107 bytes at most: nix develop's own
            # folder is too long for the tests'.
            shellHook =
              pkgs.lib.optionalString pkgs.stdenv.hostPlatform.isLinux ''
                export LIBRARY_PATH="''${LIBRARY_PATH:+$LIBRARY_PATH:}${dev.libraryPath}"
                export LD_LIBRARY_PATH="''${LD_LIBRARY_PATH:+$LD_LIBRARY_PATH:}${dev.ldLibraryPath}"
                ${dev.xdgRuntimeDirHook}
                ${dev.localeHook}
              ''
              + ''
                export TMPDIR=/tmp
                bash ${./scripts/blood-trim} > /dev/null 2>&1 || true
                ${dev.skillHook}
              '';
          };
          # The name it had while there was one for Rust.
          blood = default;
        }
        # Only what Blood's programs and their tests take, for CI's blood job:
        # a tenth of the shell above.
        // pkgs.lib.optionalAttrs pkgs.stdenv.hostPlatform.isLinux {
          blood-ci = (bloodApps pkgs).shell;
        }
      );

      # Look packs: a directory whose subdirectories are source looks,
      # for `programs.scoot.looks` (see nix/look-catalog.nix). A plain
      # path, so a pack evaluates nothing. `nix flake check` prints
      # `unknown flake output 'lookPacks'` for it: expected (Nix has no
      # schema for the name) and harmless. `shipped` is scoot's own looks,
      # also the in-repo example of the layout.
      lookPacks.shipped = ./looks;

      # `pkgs.scoot` and (Linux only, where they build)
      # `pkgs.scootbg` and `pkgs.scootbar`: this flake's own builds, the
      # same derivations as `packages`, so an overlay user runs exactly
      # what the flake ships -- scoot and scootbg from one revision, the
      # `apply-config` pair matched -- and builds nothing twice. Not rebuilt
      # against the consumer's nixpkgs, which would split the pinned pair. With
      # it applied, the
      # modules below default `package` and `wallpaper.package` to these,
      # so a direct-module user needs no hand-set package. A system this
      # flake does not build for gets nothing rather than an eval error.
      overlays.default =
        final: prev:
        let
          built = self.packages.${prev.stdenv.hostPlatform.system} or { };
        in
        nixpkgs.lib.getAttrs (builtins.filter (name: built ? ${name}) [
          "scoot"
          "scoot-look"
          "scootbg"
          "mocu-cursor-theme"
          # Not `scootbar-demo`: a demo to run, not a package to build on
          # (it is scootbar plus a font a system's own font setup provides).
          "scootbar"
          "scootlaunch"
          "scootnotify"
          "scootlock"
          "scootgreet"
          "scoot-globalshortcuts-portal"
        ]) built
        # `pkgs.scoot-blood` and so on: the names these programs had before.
        // nixpkgs.lib.filterAttrs (name: _: nixpkgs.lib.hasSuffix "-blood" name) built
        # The add-on looks (addons/looks/, nix/look-addon.nix): looks whose
        # wallpaper is not free, outside scoot's own catalog. Built from the
        # consumer's package set, so their `allowUnfree` decides; never in
        # `packages` (see nix/look-addon.nix). Nothing installs one unless
        # asked to.
        // {
          scoot-look-evergreen = final.callPackage ./nix/look-addon.nix { look = "evergreen"; };
        };

      # `programs.scoot`: a home-manager module (per-user config file,
      # session script hook, portals.conf install) and a NixOS module
      # (system package + opt-in login-screen session entry). Split the
      # way they are because the config file is per-user while session
      # wiring is system-level -- most compositors ship both, thin.
      # Each wrapper below is `mkDefault`s for `package` and
      # `wallpaper.package` over the pure module in `nix/modules/`: the
      # flake's own builds (the same per-system defaults as `packages`)
      # are injected here, whether or not the overlay is applied, and an
      # explicit setting still wins -- except on Darwin on the HM side
      # (see below). See site/content/docs/desktop/index.md.
      homeModules =
        let
          hmWrapper =
            { pkgs, config, ... }:
            let
              built = builtFor pkgs;
              # The launcher's menu behind `desktop.launcher.daemon`,
              # but only while it names scootlaunch (the default): the
              # flake's own build on every menu default that follows the
              # daemon, null where it does not build (Darwin). With
              # `daemon = "fuzzel"` no definition lands here and the pure
              # module's nixpkgs fuzzel stands -- the one-line escape
              # hatch keeps working for flake consumers too. Without
              # either the slots refuse loudly naming the fix, the way
              # every Linux-only tool does.
              scootlaunchMenu = nixpkgs.lib.mkIf (
                config.programs.scoot.desktop.launcher.daemon == "scootlaunch"
              ) (nixpkgs.lib.mkDefault (built.scootlaunch or null));
              # The notification daemon behind
              # `desktop.notifications.daemon`, but only while it names
              # scootnotify (the default): the flake's own build,
              # null where it does not build (Darwin). With
              # `daemon = "mako"` no definition lands here and the pure
              # module's lean mako stands -- the one-line escape hatch
              # keeps working for flake consumers too. Without either
              # the slot refuses loudly naming the fix, the way every
              # Linux-only tool does.
              scootnotifyDaemon = nixpkgs.lib.mkIf (
                config.programs.scoot.desktop.notifications.daemon == "scootnotify"
              ) (nixpkgs.lib.mkDefault (built.scootnotify or null));
              # The locker behind `desktop.idle.lock.daemon`, but only
              # while it names scootlock (the default): the flake's own
              # build, null where it does not build (Darwin). With a
              # swaylock daemon no definition lands here and the pure
              # module's nixpkgs swaylock stands.
              scootlockLocker = nixpkgs.lib.mkIf (config.programs.scoot.desktop.idle.lock.daemon == "scootlock") (
                nixpkgs.lib.mkDefault (built.scootlock or null)
              );
            in
            {
              imports = [
                ./nix/modules/home.nix
                ./nix/modules/blood.nix
              ];
              # The flake's own `scoot` build: on Darwin that package is
              # client-only (`scoot msg` drives a remote session), so the
              # default is honest there too. The macOS use in
              # site/content/docs/start/install.md is config management
              # (the config edited here deploys to a Linux box), which a
              # files-only setup also serves -- but the default now installs
              # the client rather than nothing.
              programs.scoot.package = nixpkgs.lib.mkDefault (built.default or null);
              # The look catalog's render binary: the flake's own
              # `scoot-look` build, beside `package` above.
              programs.scoot.lookPackage = nixpkgs.lib.mkDefault (built.scoot-look or null);
              # scootbg is Linux-only: null elsewhere (and on Darwin a
              # `[wallpaper]` renders as written, for the Linux box).
              programs.scoot.wallpaper.package = nixpkgs.lib.mkDefault (built.scootbg or null);
              programs.scoot.desktop.launcher.package = scootlaunchMenu;
              programs.scoot.desktop.clipboard.menuPackage = scootlaunchMenu;
              programs.scoot.desktop.apps.network.menuPackage = scootlaunchMenu;
              programs.scoot.desktop.apps.bluetooth.menuPackage = scootlaunchMenu;
              programs.scoot.desktop.capture.menuPackage = scootlaunchMenu;
              programs.scoot.desktop.notifications.package = scootnotifyDaemon;
              programs.scootnotify.package = nixpkgs.lib.mkDefault (built.scootnotify or null);
              programs.scoot.desktop.idle.lock.package = scootlockLocker;
            };
        in
        {
          default = hmWrapper;
          scoot = hmWrapper;
          # `programs.scootbar` (nix/modules/scootbar-home.nix): its own
          # module, not part of `default`, so importing scoot's changes
          # nothing about the bar. The flake's build is `mkDefault`, as
          # above; null where it does not build (Darwin), where enabling
          # the option is then refused by name.
          scootbar =
            { pkgs, config, ... }:
            {
              imports = [
                ./nix/modules/scootbar-home.nix
                ./nix/modules/blood.nix
              ];
              programs.scootbar.package = nixpkgs.lib.mkDefault ((builtFor pkgs).scootbar or null);
            };
          # `programs.scootlaunch` (nix/modules/scootlaunch-home.nix):
          # its own module, not part of `default`, so importing scoot's
          # changes nothing about the launcher. The flake's build is
          # `mkDefault`, as above; null where it does not build
          # (Darwin), where enabling the option is then refused by name.
          scootlaunch =
            { pkgs, config, ... }:
            {
              imports = [
                ./nix/modules/scootlaunch-home.nix
                ./nix/modules/blood.nix
              ];
              programs.scootlaunch.package = nixpkgs.lib.mkDefault ((builtFor pkgs).scootlaunch or null);
            };
          # `programs.scootnotify` (nix/modules/scootnotify-home.nix):
          # also imported by the profile (`default`), so an explicit
          # import beside it merges harmlessly (same file). The flake's
          # build is `mkDefault`, as above; null where it does not
          # build (Darwin), where enabling the option is then refused
          # by name.
          scootnotify =
            { pkgs, config, ... }:
            {
              imports = [
                ./nix/modules/scootnotify-home.nix
                ./nix/modules/blood.nix
              ];
              programs.scootnotify.package = nixpkgs.lib.mkDefault ((builtFor pkgs).scootnotify or null);
            };
          # `programs.scoot-globalshortcuts-portal`
          # (nix/modules/scoot-globalshortcuts-portal-home.nix): its own
          # module, not part of `default`. The flake's build is
          # `mkDefault`, as above; null where it does not build
          # (Darwin), where enabling the option is then refused by name.
          scoot-globalshortcuts-portal =
            { pkgs, config, ... }:
            {
              imports = [
                ./nix/modules/scoot-globalshortcuts-portal-home.nix
                ./nix/modules/blood.nix
              ];
              programs.scoot-globalshortcuts-portal.package = nixpkgs.lib.mkDefault (
                (builtFor pkgs).scoot-globalshortcuts-portal or null
              );
            };
        };

      # Home-manager modules (`homeModules.*`): the only spelling. There is
      # no `homeManagerModules` alias: it was removed clean in 2026-10-06
      # (breaking), per the sole-user-no-compat rule.
      nixosModules =
        let
          osWrapper =
            { pkgs, config, ... }:
            let
              built = builtFor pkgs;
              # The launcher's menu behind `desktop.launcher.daemon`,
              # but only while it names scootlaunch (the default): the
              # flake's own build on every menu default that follows the
              # daemon. With `daemon = "fuzzel"` no definition lands here
              # and the pure module's nixpkgs fuzzel stands.
              scootlaunchMenu = nixpkgs.lib.mkIf (
                config.programs.scoot.desktop.launcher.daemon == "scootlaunch"
              ) (nixpkgs.lib.mkDefault (built.scootlaunch or null));
              # The notification daemon behind
              # `desktop.notifications.daemon`, but only while it names
              # scootnotify (the default): the flake's own build. With
              # `daemon = "mako"` no definition lands here and the pure
              # module's lean mako stands.
              scootnotifyDaemon = nixpkgs.lib.mkIf (
                config.programs.scoot.desktop.notifications.daemon == "scootnotify"
              ) (nixpkgs.lib.mkDefault (built.scootnotify or null));
              # The locker behind `desktop.idle.lock.daemon`, only while
              # it names scootlock: the flake's own build.
              scootlockLocker = nixpkgs.lib.mkIf (config.programs.scoot.desktop.idle.lock.daemon == "scootlock") (
                nixpkgs.lib.mkDefault (built.scootlock or null)
              );
            in
            {
              imports = [
                ./nix/modules/nixos.nix
                ./nix/modules/blood.nix
              ];
              programs.scoot.package = nixpkgs.lib.mkDefault (built.default or null);
              # The login screen behind `greeter.enable` (the profile
              # imports `programs.scootgreet`): the flake's
              # own build.
              programs.scootgreet.package = nixpkgs.lib.mkDefault (built.scootgreet or null);
              # The look catalog's render binary: the flake's own
              # `scoot-look` build, beside `package` above.
              programs.scoot.lookPackage = nixpkgs.lib.mkDefault (built.scoot-look or null);
              programs.scoot.wallpaper.package = nixpkgs.lib.mkDefault (built.scootbg or null);
              programs.scoot.desktop.launcher.package = scootlaunchMenu;
              programs.scoot.desktop.clipboard.menuPackage = scootlaunchMenu;
              programs.scoot.desktop.apps.network.menuPackage = scootlaunchMenu;
              programs.scoot.desktop.apps.bluetooth.menuPackage = scootlaunchMenu;
              programs.scoot.desktop.capture.menuPackage = scootlaunchMenu;
              programs.scoot.desktop.notifications.package = scootnotifyDaemon;
              programs.scootnotify.package = nixpkgs.lib.mkDefault (built.scootnotify or null);
              programs.scoot.desktop.idle.lock.package = scootlockLocker;
            };
        in
        {
          default = osWrapper;
          scoot = osWrapper;
          # `programs.scootbar` (nix/modules/scootbar-nixos.nix), as the
          # home-manager one: separate from `default`.
          scootbar =
            { pkgs, config, ... }:
            {
              imports = [
                ./nix/modules/scootbar-nixos.nix
                ./nix/modules/blood.nix
              ];
              programs.scootbar.package = nixpkgs.lib.mkDefault ((builtFor pkgs).scootbar or null);
            };
          # `programs.scootlaunch` (nix/modules/scootlaunch-nixos.nix),
          # as the home-manager one: separate from `default`.
          scootlaunch =
            { pkgs, config, ... }:
            {
              imports = [
                ./nix/modules/scootlaunch-nixos.nix
                ./nix/modules/blood.nix
              ];
              programs.scootlaunch.package = nixpkgs.lib.mkDefault ((builtFor pkgs).scootlaunch or null);
            };
          # `programs.scootnotify` (nix/modules/scootnotify-nixos.nix),
          # as the home-manager one: also imported by the profile.
          scootnotify =
            { pkgs, config, ... }:
            {
              imports = [
                ./nix/modules/scootnotify-nixos.nix
                ./nix/modules/blood.nix
              ];
              programs.scootnotify.package = nixpkgs.lib.mkDefault ((builtFor pkgs).scootnotify or null);
            };
          # `programs.scootgreet` (nix/modules/scootgreet-nixos.nix): the
          # greeter on its own, without the scoot profile (which imports
          # it too). NixOS only: a login screen is system-wide.
          scootgreet =
            { pkgs, config, ... }:
            {
              imports = [
                ./nix/modules/scootgreet-nixos.nix
                ./nix/modules/blood.nix
              ];
              programs.scootgreet.package = nixpkgs.lib.mkDefault ((builtFor pkgs).scootgreet or null);
            };
          # `programs.scoot-globalshortcuts-portal`
          # (nix/modules/scoot-globalshortcuts-portal-nixos.nix), as the
          # home-manager one: separate from `default`.
          scoot-globalshortcuts-portal =
            { pkgs, config, ... }:
            {
              imports = [
                ./nix/modules/scoot-globalshortcuts-portal-nixos.nix
                ./nix/modules/blood.nix
              ];
              programs.scoot-globalshortcuts-portal.package = nixpkgs.lib.mkDefault (
                (builtFor pkgs).scoot-globalshortcuts-portal or null
              );
            };
        };

      # Hermetic module checks (see nix/tests.nix): standalone
      # evalModules + rendered-file content assertions. Eval-time Nix,
      # so no benchmark applies -- nothing here runs per-event or
      # per-frame; it runs once per `nix flake check`.
      checks = forEach (
        pkgs:
        {
          scoot-modules = pkgs.callPackage ./nix/tests.nix {
            # The flake's own wrappers, overlay and packages, so the checks
            # cover what a flake consumer imports, not just the pure modules;
            # and aarch64-darwin's package set, evaluated (never built) to
            # prove a macOS home-manager config with a `[wallpaper]` table
            # evaluates (the Linux-only idle tools stay null there, refused
            # loudly if the policy is enabled).
            flake = {
              inherit (self)
                overlays
                packages
                homeModules
                nixosModules
                ;
              homeModule = self.homeModules.scoot;
              nixosModule = self.nixosModules.scoot;
            };
            darwinPkgs = nixpkgs.legacyPackages.aarch64-darwin;
          };
        }
        // nixpkgs.lib.optionalAttrs pkgs.stdenv.hostPlatform.isLinux {
          # What nix-build.yml puts into the public cache for whoever installs the desktop.
          desktop-packages = pkgs.callPackage ./nix/desktop-packages.nix { };
          # The scootbar modules (nix/scootbar-tests.nix): evaluated with and
          # without Stylix, and the rendered file run through the real bar.
          scootbar-modules = pkgs.callPackage ./nix/scootbar-tests.nix {
            inherit (self.packages.${pkgs.stdenv.hostPlatform.system}) scootbar;
            scootLook = self.packages.${pkgs.stdenv.hostPlatform.system}.scoot-look;
            homeModule = self.homeModules.scootbar;
            nixosModule = self.nixosModules.scootbar;
          };
          # The switch to the programs in Blood (nix/blood-tests.nix), evaluated,
          # also as a Mac has it.
          blood-switch = pkgs.callPackage ./nix/blood-tests.nix {
            darwinPkgs = nixpkgs.legacyPackages.aarch64-darwin;
            darwinPackages = self.packages.aarch64-darwin;
            packages = self.packages.${pkgs.stdenv.hostPlatform.system};
            nixosModule = self.nixosModules.scoot;
            homeModule = self.homeModules.scoot;
            inherit (self) homeModules;
          };
          # A stock NixOS's fonts, found with no `--font` and no look
          # (nix/scootui-nixos-fonts-check.nix): the real bar's font check
          # against the /etc/fonts a NixOS evaluation builds.
          scootui-nixos-fonts = pkgs.callPackage ./nix/scootui-nixos-fonts-check.nix {
            inherit (self.packages.${pkgs.stdenv.hostPlatform.system}) scootbar;
          };
          # The scootlaunch modules (nix/scootlaunch-tests.nix): the
          # rendered file holds only the user's settings, and the real
          # launcher validates every rendered file with `--check`.
          scootlaunch-modules = pkgs.callPackage ./nix/scootlaunch-tests.nix {
            inherit (self.packages.${pkgs.stdenv.hostPlatform.system}) scootlaunch;
            homeModule = self.homeModules.scootlaunch;
            nixosModule = self.nixosModules.scootlaunch;
          };
          # The scootnotify modules (nix/scootnotify-tests.nix): the
          # rendered file holds only the user's settings, the unit
          # reloads (never restarts) on a config change, the profile
          # runs the daemon by default on both sides with mako one line
          # away, and the real daemon validates every
          # rendered file with `daemon --check`.
          scootnotify-modules = pkgs.callPackage ./nix/scootnotify-tests.nix {
            inherit (self.packages.${pkgs.stdenv.hostPlatform.system}) scootnotify;
            homeModule = self.homeModules.scootnotify;
            nixosModule = self.nixosModules.scootnotify;
          };
          # The scootgreet modules (nix/scootgreet-tests.nix): real NixOS
          # evaluations of `programs.scootgreet` and the profile's
          # `greeter.enable`, and the filled-in scripts run
          # against stand-ins.
          scootgreet-modules = pkgs.callPackage ./nix/scootgreet-tests.nix {
            nixosModule = self.nixosModules.scoot;
            scootgreetModule = self.nixosModules.scootgreet;
          };
          # The portal backend modules
          # (nix/scoot-globalshortcuts-portal-tests.nix): the unit is a
          # `Type=dbus` service owning the backend bus name with the
          # D-Bus activation file and the `.portal` file beside it, on
          # both sides.
          portal-modules = pkgs.callPackage ./nix/scoot-globalshortcuts-portal-tests.nix {
            portal = self.packages.${pkgs.stdenv.hostPlatform.system}.scoot-globalshortcuts-portal;
            homeModule = self.homeModules.scoot-globalshortcuts-portal;
            nixosModule = self.nixosModules.scoot-globalshortcuts-portal;
          };
        }
      );

      # scootgreet as greetd's greeter in NixOS VMs
      # (nix/scootgreet-vm-test.nix): the real login screen on the scoot
      # desktop in both shipped looks, up past its deadline, with a typed
      # login through it; a failing, an aborting and a missing one falling
      # back to the text login; and one with no font. Not a `checks`
      # entry: it boots seven VMs, so CI builds it in its own job
      # (scootgreet-nixos, on the greeter-vm gate), never in every
      # `nix flake check`. x86_64 only: it needs
      # KVM, which CI's x86_64 runners have. Run it with
      # `nix build -L .#legacyPackages.x86_64-linux.scootgreet-vm`.
      legacyPackages.x86_64-linux.scootgreet-vm =
        nixpkgs.legacyPackages.x86_64-linux.callPackage ./nix/scootgreet-vm-test.nix
          {
            nixosModule = self.nixosModules.scoot;
            scootgreetModule = self.nixosModules.scootgreet;
            inherit (self.legacyPackages.x86_64-linux.scoot-alone) scootgreet;
            scootLook = self.legacyPackages.x86_64-linux.scoot-alone.scootlook;
          };

      # Each program built without the nine others (nix/blood-apps.nix,
      # `alone`), for the jobs of CI that run only one: these VMs and the
      # lab. nix-build.yml puts what they take into the public cache.
      legacyPackages.x86_64-linux.scoot-alone = (bloodApps nixpkgs.legacyPackages.x86_64-linux).alone;

      # scootlock and the session's own screen reader in a NixOS VM
      # (nix/scootlock-vm-test.nix): a headless scoot as a user's
      # compositor, the real at-spi bus and registry, a libatspi listener
      # and Orca, then a lock and an unlock through PAM. Not a `checks`
      # entry (it needs KVM): CI builds it in the job
      # blood-packages. Run it with
      # `nix build -L .#legacyPackages.x86_64-linux.scootlock-vm`.
      legacyPackages.x86_64-linux.scootlock-vm =
        nixpkgs.legacyPackages.x86_64-linux.callPackage ./nix/scootlock-vm-test.nix
          {
            inherit (self.packages.x86_64-linux) scoot scootlock;
          };

      # A whole login with the programs written in Blood
      # (nix/blood-vm-test.nix): greetd, PAM, logind, the session, the lock.
      # The `-slow` one is for a host without KVM. Run it with
      # `nix build -L .#legacyPackages.x86_64-linux.scoot-blood-vm`.
      legacyPackages.x86_64-linux.scoot-blood-vm =
        nixpkgs.legacyPackages.x86_64-linux.callPackage ./nix/blood-vm-test.nix
          { inherit (self) nixosModules packages; };
      legacyPackages.aarch64-linux.scoot-blood-vm =
        nixpkgs.legacyPackages.aarch64-linux.callPackage ./nix/blood-vm-test.nix
          { inherit (self) nixosModules packages; };
      legacyPackages.aarch64-linux.scoot-blood-vm-slow =
        nixpkgs.legacyPackages.aarch64-linux.callPackage ./nix/blood-vm-test.nix
          {
            inherit (self) nixosModules packages;
            slow = true;
          };

      # To another terminal and back while typing
      # (nix/vt-switch-vm-test.nix). By hand:
      # `nix build -L .#legacyPackages.x86_64-linux.scoot-vt-switch-vm`.
      legacyPackages.x86_64-linux.scoot-vt-switch-vm =
        nixpkgs.legacyPackages.x86_64-linux.callPackage ./nix/vt-switch-vm-test.nix
          { inherit (self) packages; };

      # The programs in Blood as packages for Debian, Fedora, openSUSE and Arch
      # (nix/blood-distro.nix, docs/DISTRO.md); either machine builds both:
      # `nix build .#legacyPackages.x86_64-linux.scoot-blood-distro.amd64`.
      legacyPackages.x86_64-linux.scoot-blood-distro =
        nixpkgs.legacyPackages.x86_64-linux.callPackage ./nix/blood-distro.nix
          {
            blood = bloodFor nixpkgs.legacyPackages.x86_64-linux;
            bloodLib = bloodLibFor nixpkgs.legacyPackages.x86_64-linux;
            version = repoVersion;
            date = self.lastModified or 315532800;
          };
      legacyPackages.aarch64-linux.scoot-blood-distro =
        nixpkgs.legacyPackages.aarch64-linux.callPackage ./nix/blood-distro.nix
          {
            blood = bloodFor nixpkgs.legacyPackages.aarch64-linux;
            bloodLib = bloodLibFor nixpkgs.legacyPackages.aarch64-linux;
            version = repoVersion;
            date = self.lastModified or 315532800;
          };

      formatter = forEach (pkgs: pkgs.nixfmt);
    };
}
