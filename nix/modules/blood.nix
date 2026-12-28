# `programs.scoot.blood`, for NixOS and home-manager alike: whether scoot and its
# apps are the ones written in Blood (blood/), or in Rust as before. The flake's
# module wrappers read it when they fill in the `package` options (`builtFor` in
# flake.nix); a package you set yourself is kept.
{ config, lib, ... }:
{
  options.programs.scoot.blood.enable = lib.mkOption {
    type = lib.types.bool;
    default = true;
    description = ''
      Run scoot and its apps as written in Blood. Turned off, they are the ones
      in Rust, with a warning: the next release has those no more, and refuses
      `false`. NixOS and home-manager each have this switch; set both the same.
      On a Mac, where scoot is only its client, the one in Blood needs macOS 15.
    '';
  };
  config.warnings = lib.optional (!config.programs.scoot.blood.enable) ''
    programs.scoot.blood.enable = false: scoot's programs in Rust are in this
    release for the last time, and the next one refuses this setting. Remove it,
    and tell us at https://github.com/scoot-sh/scoot/issues what made you need it.
  '';
}
