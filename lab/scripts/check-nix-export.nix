# Evaluate lab-exported look.nix modules against the repository's own
# home-manager modules (nix/modules/home.nix plus the bar, launcher and
# notification home modules), with the stubs nix/tests.nix uses for the
# options home-manager itself owns. Called by check-nix-export.sh:
#
#   nix eval --impure --json --expr 'import ./check-nix-export.nix { repo = "/abs/repo"; stubs = "/abs/stubs.nix"; bundles = "dir1:dir2"; }'
#
# Per bundle it returns what it checked; any failure aborts the eval.
#
# The bundle is evaluated as a user would import it: the harness supplies
# only stub packages, never programs.scoot.enable, so look.nix must turn on
# what it needs itself. A second evaluation adds a user module that sets
# keys look.nix also sets, and checks the user's values win (look.nix sets
# every leaf with lib.mkDefault): lists replace, scalars do not conflict.
{
  repo,
  stubs,
  bundles,
}:
let
  # path:, not git+file:, so a git worktree (whose .git is a file) works too.
  flake = builtins.getFlake "path:${repo}";
  nixpkgs = flake.inputs.nixpkgs;
  system = builtins.currentSystem;
  fake =
    name:
    (pkgs0.runCommand name { } ''
      mkdir -p $out/bin
      echo '#!/bin/sh' > $out/bin/${name}
      chmod +x $out/bin/${name}
    '').overrideAttrs
      (old: {
        meta = (old.meta or { }) // {
          mainProgram = name;
        };
      });
  pkgs0 = import nixpkgs { inherit system; };
  pkgs = pkgs0.appendOverlays [
    (final: prev: {
      scootlaunch = fake "scootlaunch";
      scootnotify = fake "scootnotify";
    })
  ];
  lib = pkgs.lib;
  s = import (/. + stubs) { inherit lib pkgs; };
  check =
    dir:
    let
      bundle = /. + dir;
      manifest = builtins.fromTOML (builtins.readFile (bundle + "/look.toml"));
      name = manifest.name;
      evalWith =
        extra:
        lib.evalModules {
          modules = extra ++ [
            (/. + repo + "/nix/modules/home.nix")
            (/. + repo + "/nix/modules/scootbar-home.nix")
            (/. + repo + "/nix/modules/scootlaunch-home.nix")
            (/. + repo + "/nix/modules/scootnotify-home.nix")
            s.baseStubs
            s.homeStubs
            {
              programs.scoot = {
                package = fake "scoot";
                lookPackage = fake "scoot-look";
                wallpaper.package = fake "scootbg";
              };
              programs.scootbar.package = fake "scootbar";
            }
            (import (bundle + "/look.nix"))
          ];
          specialArgs = { inherit pkgs; };
        };
      cfg = (evalWith [ ]).config;
      # A user's own config, overlapping what look.nix sets.
      user = {
        programs.scoot.settings.layout.gap = 3;
        programs.scoot.settings.layout.column_widths = [ 0.5 ];
        programs.scoot.settings.animation.enabled = true;
        programs.scootbar.settings.left = [ "clock" ];
        programs.scootbar.settings.bar.height = 40;
        programs.scootlaunch.settings.rows = 5;
        programs.scootnotify.settings.width_px = 333;
      };
      ucfg = (evalWith [ user ]).config;
      ufailing = map (a: a.message) (lib.filter (a: !a.assertion) ucfg.assertions);
      failing = map (a: a.message) (lib.filter (a: !a.assertion) cfg.assertions);
      wallpaper = manifest.wallpaper.image or null;
    in
    assert lib.assertMsg (failing == [ ]) "${name}: failing assertions: ${builtins.toJSON failing}";
    assert lib.assertMsg (
      cfg.programs.scoot.look == name
    ) "${name}: programs.scoot.look is ${toString cfg.programs.scoot.look}";
    assert lib.assertMsg (
      cfg.xdg.configFile."scoot/look-default".text == name
    ) "${name}: look-default is not the look";
    assert lib.assertMsg (
      cfg.xdg.dataFile ? "scoot/looks/${name}"
    ) "${name}: the look directory is not linked into the catalog";
    assert lib.assertMsg cfg.programs.scoot.enable
      "${name}: look.nix does not turn on programs.scoot.enable";
    assert lib.assertMsg (
      ufailing == [ ]
    ) "${name}: failing assertions with a user override: ${builtins.toJSON ufailing}";
    assert lib.assertMsg (
      ucfg.programs.scoot.settings.layout.gap == 3
    ) "${name}: a user's layout.gap does not win";
    assert lib.assertMsg (ucfg.programs.scoot.settings.layout.column_widths == [ 0.5 ])
      "${name}: column_widths concatenated: ${builtins.toJSON ucfg.programs.scoot.settings.layout.column_widths}";
    assert lib.assertMsg (
      ucfg.programs.scoot.settings.animation.enabled == true
    ) "${name}: a user's animation.enabled does not win";
    assert lib.assertMsg (
      ucfg.programs.scootbar.settings.left == [ "clock" ]
    ) "${name}: bar left concatenated: ${builtins.toJSON ucfg.programs.scootbar.settings.left}";
    assert lib.assertMsg (
      ucfg.programs.scootbar.settings.bar.height == 40
    ) "${name}: a user's bar.height does not win";
    assert lib.assertMsg (
      ucfg.programs.scootlaunch.settings.rows == 5
    ) "${name}: a user's launcher rows do not win";
    assert lib.assertMsg (
      ucfg.programs.scootnotify.settings.width_px == 333
    ) "${name}: a user's notify width does not win";
    assert lib.assertMsg (
      ucfg.programs.scoot.settings.layout.default_column_width
      == cfg.programs.scoot.settings.layout.default_column_width
    ) "${name}: keys the user did not set are lost";
    assert lib.assertMsg (
      wallpaper == null || builtins.pathExists (bundle + "/${wallpaper}")
    ) "${name}: wallpaper ${toString wallpaper} is missing beside look.toml";
    {
      inherit name wallpaper;
      catalogSource = toString cfg.xdg.dataFile."scoot/looks/${name}".source;
      rendered = cfg.xdg.dataFile."scoot/rendered/${name}".source.name or null;
      scootLayout = cfg.programs.scoot.settings.layout;
      scootAnimation = cfg.programs.scoot.settings.animation;
      barKeys = builtins.attrNames cfg.programs.scootbar.settings;
      barTable = cfg.programs.scootbar.settings.bar;
      launch = cfg.programs.scootlaunch.settings;
      notify = cfg.programs.scootnotify.settings;
      # The rendered files (forces the TOML generation of every settings set).
      barFile = builtins.isString (toString cfg.programs.scootbar.configFile);
      launchFile = builtins.isString (toString cfg.programs.scootlaunch.configFile);
      notifyFile = builtins.isString (toString cfg.programs.scootnotify.configFile);
      userOverride = {
        gap = ucfg.programs.scoot.settings.layout.gap;
        column_widths = ucfg.programs.scoot.settings.layout.column_widths;
        barLeft = ucfg.programs.scootbar.settings.left;
        barFile = builtins.isString (toString ucfg.programs.scootbar.configFile);
      };
    };
in
map check (lib.splitString ":" bundles)
