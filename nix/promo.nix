# `packages.<system>.promo`, run as `nix run .#promo`: the promo screenshots
# and clips (scripts/promo-shots.sh), shot inside a NixOS VM with this
# flake's binaries, so the NixOS that fastfetch shows is the one it runs on.
# How to run it: dev/promo-shots.md. scripts/promo-nixos.sh is the host's
# half.
#
# The VM is a NixOS test machine, run by its driver outside the Nix sandbox.
# It has no network and reads the host's store, so the packages the script
# would fetch (scripts/promo-packages) are handed to it as store paths.
#
# `nix flake check` evaluates this, the whole VM included, and builds none of
# it.
{
  lib,
  pkgs,
  # The packages holding the seven binaries promo-shots.sh needs.
  binaries,
}:

let
  names = lib.filter (line: line != "" && !lib.hasPrefix "#" line) (
    lib.splitString "\n" (builtins.readFile ../scripts/promo-packages)
  );
  package =
    name:
    lib.attrByPath (lib.splitString "." name)
      (throw "scripts/promo-packages: nixpkgs has no package '${name}'")
      pkgs;
  # The outputs `nix build nixpkgs#NAME` would print.
  outputs = p: map (output: lib.getOutput output p) (p.meta.outputsToInstall or [ "out" ]);
  apps = lib.concatMap (name: outputs (package name)) names;

  # The programs themselves, not the wrappers that append Xwayland or curl to
  # PATH: the session uses neither, and btop would list `.scoot-wrapped`.
  # In release/, which is how promo-shots.sh knows a release build.
  bin = pkgs.runCommand "scoot-promo-binaries" { } (
    "mkdir -p $out/release\n"
    + lib.concatMapStrings (p: ''
      name=${p.meta.mainProgram}
      program=${p}/bin/.$name-wrapped
      [ -e "$program" ] || program=${p}/bin/$name
      cp "$program" "$out/release/$name"
    '') binaries
  );

  shoot = pkgs.writeShellScript "shoot" ''
    set -eu
    mkdir "$HOME/input" "$HOME/promo"
    tar -C "$HOME/input" -xf /tmp/input.tar
    export BIN=${bin}/release PROMO_APPS="${toString apps}"
    . "$HOME/input/arguments"
    exec "$HOME/input/repo/scripts/promo-shots.sh" "''${args[@]}" "$HOME/promo"
  '';

  vm = pkgs.testers.runNixOSTest {
    name = "scoot-promo";
    globalTimeout = 2 * 60 * 60;
    # The host name is the node's name, `scoot`.
    nodes.scoot = {
      users.users.scoot.isNormalUser = true;
      # `scoot look apply` checks the bar's part of a look before the look's
      # own font is in place, so the bar needs its usual one, as anywhere.
      fonts.fontDir.enable = true;
      fonts.packages = [ pkgs.dejavu_fonts ];
      # The bar's placeholder link (see promo-shots.sh).
      boot.kernelModules = [ "dummy" ];
      virtualisation = {
        cores = 4;
        memorySize = 8192;
        diskSize = 16384;
      };
    };
    testScript = ''
      import os

      scoot.wait_for_unit("multi-user.target")
      scoot.copy_from_host(os.environ["PROMO_INPUT"], "/tmp/input.tar")
      scoot.succeed("chmod 644 /tmp/input.tar")
      try:
          scoot.succeed("runuser -l scoot -c ${shoot} 2>&1 | tee /dev/console")
      finally:
          scoot.succeed("tar -C /home/scoot -cf /tmp/promo.tar promo")
          scoot.copy_from_machine("/tmp/promo.tar")
    '';
  };
in
pkgs.writeShellApplication {
  name = "scoot-promo";
  runtimeInputs = [
    pkgs.coreutils
    pkgs.git
    pkgs.gnutar
  ];
  text = ''
    export PROMO_VM=${lib.getExe vm.driver}
    exec bash ${../scripts/promo-nixos.sh} "$@"
  '';
  meta = {
    description = "Promo screenshots and clips of scoot, shot in a NixOS VM";
    homepage = "https://github.com/scoot-sh/scoot";
    license = lib.licenses.mit;
    platforms = lib.platforms.linux;
  };
}
