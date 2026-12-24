# The Blood compiler, from its release archives, pinned by hash;
# `scripts/update-blood` moves it to another release. The binary must stay
# byte-identical, because its precompiled std-store refuses any other
# compiler: so on Linux it runs in an FHS environment rather than patched.
{
  lib,
  stdenv,
  fetchurl,
  buildFHSEnv,
  makeWrapper,
  clang,
  zlib,
}:
let
  version = "0.0.22";
  archives = {
    aarch64-linux = {
      host = "linux-arm64";
      sha256 = "2a40114ff137097ea3910351f8859762712af567d5d4387ccf92ed15071da468";
    };
    x86_64-linux = {
      host = "linux-x86_64";
      sha256 = "f2189452575967f00d754e8a9c67dc6a915f9d8e8110b65514dcf52547e20b7b";
    };
    aarch64-darwin = {
      host = "macos-arm64";
      sha256 = "c25990eff1787df0a1be04a66173f5f46c32d0c9c90766ec3b28a70d6f17d5c4";
    };
  };
  archive = archives.${stdenv.hostPlatform.system};
  meta = {
    description = "The Blood compiler";
    homepage = "https://github.com/anomalyco/blood";
    license = lib.licenses.mit;
    platforms = builtins.attrNames archives;
    mainProgram = "blood";
  };
  toolchain = stdenv.mkDerivation {
    pname = "blood-toolchain";
    inherit version;
    src = fetchurl {
      url = "https://github.com/anomalyco/blood/releases/download/v${version}/blood-${version}-${archive.host}.tar.gz";
      inherit (archive) sha256;
    };
    sourceRoot = ".";
    nativeBuildInputs = lib.optional stdenv.hostPlatform.isDarwin makeWrapper;
    # Stripping or signing it again would make it another compiler.
    dontFixup = true;
    # The std-store must stay beside the binary, mtimes included.
    installPhase = ''
      mkdir -p $out/libexec/blood $out/bin
      cp -a blood std-store share $out/libexec/blood/
    ''
    + lib.optionalString stdenv.hostPlatform.isDarwin ''
      makeWrapper $out/libexec/blood/blood $out/bin/blood
      mkdir -p $out/share/blood
      ln -s $out/libexec/blood/share/skill $out/share/blood/skill
    '';
    inherit meta;
  };
in
if stdenv.hostPlatform.isDarwin then
  toolchain
else
  buildFHSEnv {
    pname = "blood";
    inherit version meta;
    targetPkgs = _: [
      clang
      zlib
      stdenv.cc.cc.lib
    ];
    runScript = "${toolchain}/libexec/blood/blood";
    # The agent skill of this very version.
    extraInstallCommands = ''
      mkdir -p $out/share/blood
      ln -s ${toolchain}/libexec/blood/share/skill $out/share/blood/skill
    '';
  }
