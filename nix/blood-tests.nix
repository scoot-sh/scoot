# `programs.scoot.blood.enable` (nix/modules/blood.nix), as a user of the flake
# meets it, and the names of the packages: a `checks` entry that only evaluates.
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
  # With the option that both of theirs have for what must hold.
  told =
    cfg:
    (lib.evalModules {
      modules = [
        homeModule
        {
          options.assertions = lib.mkOption {
            type = lib.types.listOf lib.types.unspecified;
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

  # How often it is refused, however many of the flake's modules are there.
  refused =
    config:
    lib.count (
      a: !a.assertion && lib.hasInfix "programs.scoot.blood.enable = false" a.message
    ) config.assertions;
  full = nixos greeter;
in
assert lib.assertMsg (
  (nixos { }).programs.scoot.blood.enable && (home { }).programs.scoot.blood.enable
) "the programs in Blood are the default";
assert lib.assertMsg (same packages.default packages.scoot) "nix run starts scoot";
assert lib.assertMsg (
  refused (nixos (greeter // off)) == 1
  && refused full == 0
  && refused (told off) == 1
  && refused (told { }) == 0
  &&
    refused (told {
      blood.enable = true;
    }) == 0
) "with the switch off, and only then, NixOS and home-manager refuse";
assert lib.assertMsg (
  same full.programs.scoot.package packages.scoot
  && same full.programs.scoot.wallpaper.package packages.scootbg
  && same full.programs.scootgreet.package packages.scootgreet
  && same (home { }).programs.scoot.package packages.scoot
) "without a word each program is the flake's";
assert lib.assertMsg (
  same (nixos { package = own; }).programs.scoot.package own
  && same (home { package = own; }).programs.scoot.package own
) "a package that is set by hand is kept";
# On a Mac there are scoot, which is only the client there, and what renders looks.
assert lib.assertMsg (
  same darwinPackages.default darwinPackages.scoot
  && same (homeOn darwinPkgs { }).programs.scoot.package darwinPackages.scoot
  && same (homeOn darwinPkgs { }).programs.scoot.lookPackage darwinPackages.scoot-look
  &&
    lib.filter (lib.hasSuffix "-blood") (lib.attrNames darwinPackages) == [
      "scoot-blood"
      "scoot-look-blood"
    ]
) "a Mac has the client and scoot-look";
# Each app's own module by itself, also with a list of features.
assert lib.assertMsg (lib.all
  (
    name:
    let
      final = cfg: (alone name cfg).programs.${name}.finalPackage;
    in
    same (final { }) packages.${name}
    && same (final { programs.${name}.features = [ ]; }) packages.${name}
  )
  [
    "scootbar"
    "scootlaunch"
    "scootnotify"
    "scoot-globalshortcuts-portal"
  ]
) "each app's own module takes the flake's, and a list of features";
# The names that the programs had in 0.10 still name them, and none is in Rust.
assert lib.assertMsg (
  let
    old = lib.filter (lib.hasSuffix "-blood") (lib.attrNames packages);
  in
  !(lib.any (lib.hasSuffix "-rust") (lib.attrNames packages))
  && lib.length old == 9
  && lib.all (n: same packages.${n} packages.${lib.removeSuffix "-blood" n}) old
) "each name that ends in -blood is the program without it";
# A package that is missing `override` fails here too, but no `tryEval` catches it.
assert lib.assertMsg (lib.all
  (name: !(builtins.tryEval (packages.${name}.override { buildFeatures = [ ]; })).success)
  [
    "scoot"
    "scootbar"
    "scootbar-blood"
  ]
) "an override from the days of Rust is told why it fails";
# The package only gathers the programs, so a patch has to get to where each is compiled.
assert lib.assertMsg
  (
    let
      all = packages.scoot-blood-all;
      changed = change: all.overrideAttrs (_: change);
    in
    (changed { }).drvPath == all.drvPath
    && lib.all (change: (changed change).buildPhase != all.buildPhase) [
      { src = pkgs.emptyDirectory; }
      { patches = [ ./blood-tests.nix ]; }
      { patchFlags = [ "-p0" ]; }
      { prePatch = "true"; }
      { postPatch = "true"; }
    ]
  )
  "a user's own source and patches reach the programs, and without any the package is the cached one";
runCommand "scoot-blood-switch" { } "touch $out"
