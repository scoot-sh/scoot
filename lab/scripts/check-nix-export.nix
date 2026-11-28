# Evaluate lab-exported look.nix modules against the repository's own
# home-manager modules (nix/modules/home.nix plus the bar, launcher and
# notification home modules), with the stubs nix/tests.nix uses for the
# options home-manager itself owns. Called by check-nix-export.sh:
#
#   nix eval --impure --json --expr 'import ./check-nix-export.nix { repo = "/abs/repo"; stubs = "/abs/stubs.nix"; bundles = "dir1:dir2"; }'
#
# Per bundle it returns what it checked; any failure aborts the eval.
{
  repo,
  stubs,
  bundles,
}:
let
  flake = builtins.getFlake "git+file://${repo}";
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
      eval = lib.evalModules {
        modules = [
          (/. + repo + "/nix/modules/home.nix")
          (/. + repo + "/nix/modules/scootbar-home.nix")
          (/. + repo + "/nix/modules/scootlaunch-home.nix")
          (/. + repo + "/nix/modules/scootnotify-home.nix")
          s.baseStubs
          s.homeStubs
          {
            programs.scoot = {
              enable = true;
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
      cfg = eval.config;
      failing = map (a: a.message) (lib.filter (a: !a.assertion) cfg.assertions);
      wallpaper = manifest.wallpaper.image or null;
    in
    assert lib.assertMsg (failing == [ ]) "${name}: failing assertions: ${builtins.toJSON failing}";
    assert lib.assertMsg (cfg.programs.scoot.look == name) "${name}: programs.scoot.look is ${toString cfg.programs.scoot.look}";
    assert lib.assertMsg (cfg.xdg.configFile."scoot/look-default".text == name) "${name}: look-default is not the look";
    assert lib.assertMsg (cfg.xdg.dataFile ? "scoot/looks/${name}") "${name}: the look directory is not linked into the catalog";
    assert lib.assertMsg (wallpaper == null || builtins.pathExists (bundle + "/${wallpaper}")) "${name}: wallpaper ${toString wallpaper} is missing beside look.toml";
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
    };
in
map check (lib.splitString ":" bundles)
