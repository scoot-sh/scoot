# The Blood compiler, from its release archives, pinned by hash. The Linux
# binary must stay byte-identical, because its precompiled std-store refuses
# any other compiler: so it runs in an FHS environment rather than patched.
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
  version = "0.0.20";
  archives = {
    aarch64-linux = {
      host = "linux-arm64";
      sha256 = "0a743a752bc9577bb88f3b4a73ca159025f5397d893754c868adaec1799b280c";
    };
    x86_64-linux = {
      host = "linux-x86_64";
      sha256 = "84c56ebaf9043debfb346ecb1e1463bfe58f95ad533884f2b26b890d7d7d91c7";
    };
    aarch64-darwin = {
      host = "macos-arm64";
      sha256 = "37dc883a2d77a5331526331da3afc10ed796ebaae739c5d676e05614f3cd4d92";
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
    dontFixup = stdenv.hostPlatform.isLinux;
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
