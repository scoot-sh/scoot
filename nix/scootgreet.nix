# The greeter, `packages.<system>.scootgreet` (crates/scootgreet). Its own
# file, called with `callPackage` from flake.nix, as the other shell apps
# are.
#
# One build, without features (`test-support` is only for CI's tests).
# One C library past std's: libxkbcommon (the seat keyboard, through
# scootui), in `buildInputs` so the binary's RUNPATH finds it. It talks
# to greetd over its socket and to logind over D-Bus in pure Rust, so it
# links no PAM.
#
# Only the binary: the two scripts greetd runs
# (crates/scootgreet/scripts) are filled in by whoever installs them. On
# NixOS that is `programs.scootgreet` (nix/modules/scootgreet-nixos.nix),
# which writes them with this package's absolute path.
{
  lib,
  pkgs,
  version,
  src,
  cargoLock,
  outputHashes,
  strictDeps,
  doCheck,
  craneLib,
  cargoArtifacts,
  # `crates/scootgreet/Cargo.toml`'s own description, read by flake.nix.
  description,
}:

craneLib.buildPackage {
  pname = "scootgreet";
  inherit
    version
    src
    cargoLock
    outputHashes
    strictDeps
    doCheck
    cargoArtifacts
    ;

  cargoExtraArgs = "--locked -p scootgreet";

  nativeBuildInputs = [ pkgs.pkg-config ];
  buildInputs = lib.optionals pkgs.stdenv.hostPlatform.isLinux [ pkgs.libxkbcommon ];

  # Same strip backstop and no-test reasons as the packages in flake.nix;
  # CI's scootgreet job runs the suite.
  stripAllList = [ "bin" ];

  meta = {
    inherit description;
    homepage = "https://github.com/scoot-sh/scoot";
    license = lib.licenses.mit;
    mainProgram = "scootgreet";
    platforms = lib.platforms.linux;
  };
}
