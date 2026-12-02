# The screen locker, `packages.<system>.scootlock` (crates/scootlock).
# Its own file, called with `callPackage` from flake.nix, as the other
# shell apps are.
#
# One build: the crate has no Cargo features. In particular it has no
# test authenticator to enable: the tests bring their own, compiled into
# the test executables only, and the binary checks passwords through PAM
# alone (see crates/scootlock/src/auth/mod.rs).
#
# Two C libraries past std's: libxkbcommon (the seat keyboard, through
# scootui) and libpam (the password check). Both in `buildInputs`, so the
# binary's RUNPATH finds them.
#
# PAM needs a service: `security.pam.services.scootlock = { };` on NixOS,
# `/etc/pam.d/scootlock` elsewhere. Without one PAM falls back to its
# `other` service, which usually refuses every password. The scoot NixOS
# module declares the service whenever it is enabled (nix/modules/nixos.nix);
# `desktop.idle.lock.daemon = "scootlock"` makes this package the locker.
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
  # `crates/scootlock/Cargo.toml`'s own description, read by flake.nix.
  description,
}:

craneLib.buildPackage {
  pname = "scootlock";
  inherit
    version
    src
    cargoLock
    outputHashes
    strictDeps
    doCheck
    cargoArtifacts
    ;

  cargoExtraArgs = "--locked -p scootlock";

  nativeBuildInputs = [ pkgs.pkg-config ];
  buildInputs = lib.optionals pkgs.stdenv.hostPlatform.isLinux [
    pkgs.libxkbcommon
    pkgs.linux-pam
  ];

  # Same strip backstop and no-test reasons as the packages in flake.nix;
  # CI's scootlock job runs the suite.
  stripAllList = [ "bin" ];

  meta = {
    inherit description;
    homepage = "https://github.com/scoot-sh/scoot";
    license = lib.licenses.mit;
    mainProgram = "scootlock";
    platforms = lib.platforms.linux;
  };
}
