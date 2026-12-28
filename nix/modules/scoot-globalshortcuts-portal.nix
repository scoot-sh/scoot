# The part of `programs.scoot-globalshortcuts-portal` that home-manager
# and NixOS share: the options and the package.
# `scoot-globalshortcuts-portal-home.nix` and
# `scoot-globalshortcuts-portal-nixos.nix` import it and add only what
# their side has (the unit, the D-Bus activation file, the `.portal`
# file). The backend reads no config file of its own: assignment lives
# in the compositor's `[global_shortcuts]` (see
# https://linear.app/yackey-labs/document/global-shortcuts-design-stage-1-compositor-side-c7be6e47935b), so there is no `settings` here.
{
  config,
  lib,
  pkgs,
  ...
}:

let
  cfg = config.programs.scoot-globalshortcuts-portal;
in
{
  options.programs.scoot-globalshortcuts-portal = {
    enable = lib.mkEnableOption "scoot-globalshortcuts-portal, the GlobalShortcuts portal backend";

    # `pkgs.scoot-globalshortcuts-portal` with the flake's overlay, else
    # null; the flake's wrappers (`homeModules` /
    # `nixosModules.scoot-globalshortcuts-portal`) fill it with the
    # flake's own build. Null with `enable` is refused: the unit would
    # have nothing to run.
    package = lib.mkOption {
      type = lib.types.nullOr lib.types.package;
      default = pkgs.scoot-globalshortcuts-portal or null;
      defaultText = lib.literalExpression "pkgs.scoot-globalshortcuts-portal or null";
      example = lib.literalExpression "inputs.scoot.packages.\${pkgs.stdenv.hostPlatform.system}.scoot-globalshortcuts-portal";
      description = ''
        The portal backend package.
      '';
    };

    # Up to 0.10 the Rust backend was built with these. Everything is built in now.
    features = lib.mkOption {
      type = lib.types.nullOr (lib.types.listOf lib.types.str);
      default = null;
      visible = false;
      description = "Does nothing: every module is built in.";
    };

    # Run the backend as a systemd user service. On to run it
    # (`scoot-globalshortcuts-portal.service`, wanted by the session
    # scope and restarted when it fails). Off installs the package and
    # the files, and starts the backend some other way (D-Bus activation
    # starts it on the first portal call either way).
    systemd.enable = lib.mkOption {
      type = lib.types.bool;
      default = true;
      description = ''
        Run the backend as a systemd user service,
        `scoot-globalshortcuts-portal.service`, wanted by the session
        scope (`scoot-session.target` under the desktop profile,
        `graphical-session.target` standalone). Turn it off to start
        `scoot-globalshortcuts-portal daemon` some other way.
      '';
    };

    # Read-only result the two sides use.
    finalPackage = lib.mkOption {
      type = lib.types.nullOr lib.types.package;
      readOnly = true;
      internal = true;
      description = "The same as `package`.";
    };
  };

  config = lib.mkMerge [
    {
      programs.scoot-globalshortcuts-portal = {
        finalPackage = cfg.package;
      };
    }

    (lib.mkIf (cfg.enable && cfg.features != null) {
      warnings = [
        "programs.scoot-globalshortcuts-portal.features does nothing: every module of scoot-globalshortcuts-portal is built in. Remove the setting."
      ];
    })

    (lib.mkIf cfg.enable {
      assertions = [
        {
          assertion = cfg.package != null;
          message = ''
            programs.scoot-globalshortcuts-portal.package is null: apply the flake's overlay
            (inputs.scoot.overlays.default), import the flake's module
            (inputs.scoot.homeModules.scoot-globalshortcuts-portal / nixosModules.scoot-globalshortcuts-portal) or set
            the option, so the service has a backend to run.
          '';
        }
      ];
    })
  ];
}
