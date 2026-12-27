# `programs.scoot.blood`, for NixOS and home-manager alike: scoot and its apps
# as written in Blood (blood/), where this flake has them, or in Rust. The
# flake's module wrappers read it when they fill in the `package` options
# (`builtFor` in flake.nix); a package you set yourself is kept.
{ lib, ... }:
{
  options.programs.scoot.blood.enable = lib.mkOption {
    type = lib.types.bool;
    default = true;
    description = ''
      Run scoot and its apps as written in Blood. Turn it off for the ones in
      Rust. NixOS and home-manager each have this switch; set both the same.
      On a Mac, where scoot is only its client, the one in Blood needs
      macOS 15: turn this off on macOS 14.
    '';
  };
}
