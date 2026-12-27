# What the modules of this flake offer, for options.py: each option of programs.scoot* by its
# name, its usual value as it is written and, on the NixOS side, its value with the desktop
# profile; the first with the programs in Rust, the second with those in Blood.
{ tree }:
let
  flake = builtins.getFlake "git+file://${tree}";
  inherit (flake.inputs.nixpkgs) lib;
  pkgs = flake.inputs.nixpkgs.legacyPackages.${builtins.currentSystem};
  # Only what is plain to say: a package or a function would be built or fail.
  plain =
    value:
    if builtins.isAttrs value then
      (if value ? name then value.name else null)
    else if builtins.isFunction value || builtins.isList value then
      null
    else
      value;
  told =
    config: options:
    map
      (o: {
        inherit (o) name;
        default = o.default.text or null;
        now =
          if config == null then
            null
          else
            let
              got = builtins.tryEval (plain (lib.attrByPath o.loc null config));
            in
            if got.success then got.value else null;
      })
      (
        builtins.filter (o: (o.visible or true) != false && !(o.internal or false)) (
          lib.optionAttrSetToDocList options
        )
      );
  ours = lib.filterAttrs (name: _: lib.hasPrefix "scoot" name);
  side =
    blood:
    let
      # Its values need home-manager, which this flake does not have; its options do not.
      home = lib.evalModules {
        specialArgs = { inherit pkgs; };
        modules = [
          flake.homeModules.scoot
          { _module.check = false; }
        ];
      };
      machine = lib.nixosSystem {
        modules = [
          flake.nixosModules.scoot
          {
            nixpkgs.hostPlatform = "aarch64-linux";
            programs.scoot = {
              enable = true;
              desktop.enable = true;
              greeter.enable = true;
              blood.enable = blood;
            };
          }
        ];
      };
      apps =
        map
          (
            name:
            (lib.evalModules {
              specialArgs = { inherit pkgs; };
              modules = [
                flake.homeModules.${name}
                { _module.check = false; }
              ];
            }).options.programs
          )
          [
            "scootbar"
            "scootlaunch"
            "scootnotify"
          ];
    in
    told null { programs = lib.foldl lib.recursiveUpdate { } (map ours apps); }
    ++ told null { programs = ours home.options.programs; }
    ++ told machine.config { programs = ours machine.options.programs; };
in
[
  (side false)
  (side true)
]
