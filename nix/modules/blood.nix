# `programs.scoot.blood`, for NixOS and home-manager alike: the switch that 0.10
# had between scoot and its apps in Blood and those in Rust. Only Blood's are
# left. The option stays so that a config that says `true` goes on working and
# one that says `false` is told what became of it.
{ config, lib, ... }:
{
  options.programs.scoot.blood.enable = lib.mkOption {
    type = lib.types.bool;
    default = true;
    description = ''
      Has one value, `true`: scoot and its apps are the ones written in Blood.
      `false` gave those in Rust up to 0.10, and is refused.
    '';
  };
  config.assertions = [
    {
      assertion = config.programs.scoot.blood.enable;
      message = ''
        programs.scoot.blood.enable = false: scoot's programs in Rust are gone.
        Remove the setting. To stay with them, pin the flake to its last
        release that has them, github:scoot-sh/scoot/v0.10.0.
      '';
    }
  ];
}
