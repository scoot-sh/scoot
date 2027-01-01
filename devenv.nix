# `devenv shell` -- the same shell as `nix develop`: both read their contents
# from nix/dev-shell.nix (the Blood compiler, libraries, smoke-test tools,
# the $XDG_RUNTIME_DIR and locale fallbacks), so the two cannot
# drift apart. flake.nix's devShell explains the library paths.
#
# `claude.code.enable` is deliberately left off: devenv would then generate
# `.claude/settings.json` and replace the hand-maintained one there.
{
  pkgs,
  lib,
  inputs,
  ...
}:
let
  dev = import ./nix/dev-shell.nix {
    inherit pkgs;
    blood = inputs.blood-nix.packages.${pkgs.stdenv.hostPlatform.system}.blood;
  };
in
{
  packages = dev.tools ++ dev.compositorDeps;

  env = lib.optionalAttrs pkgs.stdenv.hostPlatform.isLinux {
    LIBRARY_PATH = dev.libraryPath;
    LD_LIBRARY_PATH = dev.ldLibraryPath;
  };

  enterShell = dev.xdgRuntimeDirHook + dev.localeHook + dev.skillHook;

  enterTest = ''
    blood --version
  '';
}
