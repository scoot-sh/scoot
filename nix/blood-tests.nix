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
  # With the option that both of theirs have for warnings.
  warned =
    cfg:
    (lib.evalModules {
      modules = [
        homeModule
        {
          options.warnings = lib.mkOption {
            type = lib.types.listOf lib.types.str;
            default = [ ];
          };
          config = {
            _module.check = false;
            programs.scoot = cfg;
          };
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
  same rust.programs.scoot.package packages.scoot-rust
  && same rust.programs.scoot.wallpaper.package packages.scootbg-rust
  && same rust.programs.scootgreet.package packages.scootgreet-rust
  && same (home off).programs.scoot.package packages.scoot-rust
) "with the switch off the programs are Rust's";
# Once, however many of the flake's modules are there.
assert lib.assertMsg (
  let
    told = all: lib.length (lib.filter (lib.hasInfix "programs.scoot.blood.enable = false") all);
  in
  told rust.warnings == 1
  && told blood.warnings == 0
  && told (warned off).warnings == 1
  && told (warned { }).warnings == 0
) "with the switch off, and only then, NixOS and home-manager warn";
assert lib.assertMsg (
  same blood.programs.scoot.package packages.scoot
  && same blood.programs.scoot.wallpaper.package packages.scootbg
  && same blood.programs.scootgreet.package packages.scootgreet
  && same (home { }).programs.scoot.package packages.scoot
) "without a word each program is Blood's";
assert lib.assertMsg (
  same (nixos { package = own; }).programs.scoot.package own
  && same (home { package = own; }).programs.scoot.package own
) "a package that is set by hand is kept";
# On a Mac there are scoot, which is only the client there, and what renders looks.
assert lib.assertMsg (
  same darwinPackages.default darwinPackages.scoot
  && same (homeOn darwinPkgs { }).programs.scoot.package darwinPackages.scoot
  && same (homeOn darwinPkgs { }).programs.scoot.lookPackage darwinPackages.scoot-look
  && same (homeOn darwinPkgs off).programs.scoot.package darwinPackages.scoot-rust
  && !(same darwinPackages.scoot darwinPackages.scoot-rust)
  &&
    lib.filter (lib.hasSuffix "-blood") (lib.attrNames darwinPackages) == [
      "scoot-blood"
      "scoot-look-blood"
    ]
) "a Mac has the client in Blood, or in Rust with the switch off";
# Each app's own module by itself, with the switch and with a list of features.
assert lib.assertMsg (lib.all
  (
    name:
    let
      final = cfg: (alone name cfg).programs.${name}.finalPackage;
    in
    same (final { }) packages.${name}
    && same (final { programs.scoot.blood.enable = false; }) packages."${name}-rust"
    && same (final { programs.${name}.features = [ ]; }) packages.${name}
    && !(same (final {
      programs.scoot.blood.enable = false;
      programs.${name}.features = [ ];
    }) packages.${name})
  )
  [
    "scootbar"
    "scootlaunch"
    "scootnotify"
    "scoot-globalshortcuts-portal"
  ]
) "each app's own module follows the switch and takes features";
# What the programs were called before still names them.
assert lib.assertMsg (
  let
    old = lib.filter (lib.hasSuffix "-blood") (lib.attrNames packages);
  in
  lib.length old == 9 && lib.all (n: same packages.${n} packages.${lib.removeSuffix "-blood" n}) old
) "each name that ends in -blood is the program without it";
runCommand "scoot-blood-switch" { } "touch $out"
