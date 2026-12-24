# `programs.scoot.blood.enable` (nix/modules/blood.nix), as a user of the flake
# meets it: a `checks` entry that only evaluates, nothing of Blood's is built.
{
  lib,
  pkgs,
  runCommand,
  packages,
  nixosModule,
  homeModule,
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
  home =
    cfg:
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
  greeter = {
    desktop.enable = true;
    greeter.enable = true;
  };
  on.blood.enable = true;
  same = a: b: a.outPath == b.outPath;
  own = pkgs.hello;

  rust = nixos greeter;
  blood = nixos (greeter // on);
in
assert lib.assertMsg (
  !(nixos { }).programs.scoot.blood.enable && !(home { }).programs.scoot.blood.enable
) "the switch must be off until someone turns it on";
assert lib.assertMsg (
  same rust.programs.scoot.package packages.scoot
  && same rust.programs.scoot.wallpaper.package packages.scootbg
  && same rust.programs.scootgreet.package packages.scootgreet
  && same (home { }).programs.scoot.package packages.default
) "without the switch the programs are Rust's";
assert lib.assertMsg (
  same blood.programs.scoot.package packages.scoot-blood
  && same blood.programs.scoot.wallpaper.package packages.scootbg-blood
  && same blood.programs.scootgreet.package packages.scootgreet-blood
  && same (home on).programs.scoot.package packages.scoot-blood
) "with the switch each program is Blood's";
assert lib.assertMsg (
  same (nixos (on // { package = own; })).programs.scoot.package own
  && same (home (on // { package = own; })).programs.scoot.package own
) "a package that is set by hand is kept";
assert lib.assertMsg (
  lib.sort lib.lessThan (
    lib.filter (n: packages ? ${lib.removeSuffix "-blood" n}) (
      lib.filter (lib.hasSuffix "-blood") (lib.attrNames packages)
    )
  ) == lib.sort lib.lessThan (lib.filter (lib.hasSuffix "-blood") (lib.attrNames packages))
) "every package of Blood's is named after the Rust one it can replace";
runCommand "scoot-blood-switch" { } "touch $out"
