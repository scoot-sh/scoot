# `programs.scoot.blood.enable` (nix/modules/blood.nix), as a user of the flake
# meets it: a `checks` entry that only evaluates, nothing of Blood's is built.
{
  lib,
  pkgs,
  runCommand,
  # The package set of a Mac, and what the flake has for one.
  darwinPkgs,
  darwinPackages,
  packages,
  nixosModule,
  homeModule,
  homeModules,
}:

let
  # Everything a real NixOS has, as in nix/tests.nix.
  nixos =
    cfg:
    (import "${pkgs.path}/nixos/lib/eval-config.nix" {
      system = null;
      modules = [
        nixosModule
        {
          nixpkgs.hostPlatform = pkgs.stdenv.hostPlatform.system;
          programs.scoot = lib.mkMerge [
            { enable = true; }
            cfg
          ];
        }
      ];
    }).config;
  # home-manager's own options are not here, so what sets them goes unchecked.
  home = homeOn pkgs;
  homeOn =
    pkgs: cfg:
    (lib.evalModules {
      modules = [
        homeModule
        {
          _module.check = false;
          programs.scoot = cfg;
        }
      ];
      specialArgs = { inherit pkgs; };
    }).config;
  alone =
    name: cfg:
    (lib.evalModules {
      modules = [
        homeModules.${name}
        { _module.check = false; }
        cfg
      ];
      specialArgs = { inherit pkgs; };
    }).config;
  greeter = {
    desktop.enable = true;
    greeter.enable = true;
  };
  off.blood.enable = false;
  same = a: b: a.outPath == b.outPath;
  own = pkgs.hello;

  rust = nixos (greeter // off);
  blood = nixos greeter;
in
assert lib.assertMsg (
  (nixos { }).programs.scoot.blood.enable && (home { }).programs.scoot.blood.enable
) "the programs in Blood are the default";
assert lib.assertMsg (same packages.default packages.scoot-blood) "nix run starts Blood's scoot";
assert lib.assertMsg (
  same rust.programs.scoot.package packages.scoot
  && same rust.programs.scoot.wallpaper.package packages.scootbg
  && same rust.programs.scootgreet.package packages.scootgreet
  && same (home off).programs.scoot.package packages.scoot
) "with the switch off the programs are Rust's";
assert lib.assertMsg (
  same blood.programs.scoot.package packages.scoot-blood
  && same blood.programs.scoot.wallpaper.package packages.scootbg-blood
  && same blood.programs.scootgreet.package packages.scootgreet-blood
  && same (home { }).programs.scoot.package packages.scoot-blood
) "without a word each program is Blood's";
assert lib.assertMsg (
  same (nixos { package = own; }).programs.scoot.package own
  && same (home { package = own; }).programs.scoot.package own
) "a package that is set by hand is kept";
# On a Mac there is scoot alone, which is only the client there.
assert lib.assertMsg (
  same darwinPackages.default darwinPackages.scoot-blood
  && same (homeOn darwinPkgs { }).programs.scoot.package darwinPackages.scoot-blood
  && same (homeOn darwinPkgs off).programs.scoot.package darwinPackages.scoot
  && !(same darwinPackages.scoot darwinPackages.scoot-blood)
  && lib.filter (lib.hasSuffix "-blood") (lib.attrNames darwinPackages) == [ "scoot-blood" ]
) "a Mac has the client in Blood, or in Rust with the switch off";
# Each app's own module by itself, with the switch and with a list of features.
assert lib.assertMsg (lib.all
  (
    name:
    let
      final = cfg: (alone name cfg).programs.${name}.finalPackage;
    in
    same (final { }) packages."${name}-blood"
    && same (final { programs.scoot.blood.enable = false; }) packages.${name}
    && same (final { programs.${name}.features = [ ]; }) packages."${name}-blood"
    && !(same (final {
      programs.scoot.blood.enable = false;
      programs.${name}.features = [ ];
    }) packages."${name}-blood")
  )
  [
    "scootbar"
    "scootlaunch"
    "scootnotify"
    "scoot-globalshortcuts-portal"
  ]
) "each app's own module follows the switch and takes features";
assert lib.assertMsg (
  lib.sort lib.lessThan (
    lib.filter (n: packages ? ${lib.removeSuffix "-blood" n}) (
      lib.filter (lib.hasSuffix "-blood") (lib.attrNames packages)
    )
  ) == lib.sort lib.lessThan (lib.filter (lib.hasSuffix "-blood") (lib.attrNames packages))
) "every package of Blood's is named after the Rust one it can replace";
runCommand "scoot-blood-switch" { } "touch $out"
