# `programs.scoot.blood`, for NixOS and home-manager alike: take the programs
# written in Blood (blood/) where this flake has them. The flake's module
# wrappers read it when they fill in the `package` options (`builtFor` in
# flake.nix); a package you set yourself is kept.
{ lib, ... }:
{
  options.programs.scoot.blood.enable = lib.mkOption {
    type = lib.types.bool;
    default = false;
    description = ''
      Run scoot and its apps as written in Blood instead of Rust. An
      experiment: not everything is there yet, and it has had little use on
      real hardware, so keep a second way into the machine. NixOS and
      home-manager each have this switch; set both the same.
    '';
  };
}
