# redpen, the static site generator that builds the docs site (site/): the
# binary of its GitHub release, pinned by hash.
#
# A package here and not a flake input, so whoever takes scoot's flake as an
# input does not lock redpen and what builds it too. The binary needs only
# glibc.
#
# To move to another release, change `version`, take the `got:` hash from
# `nix build .#docs-site.redpen`, and read "Update redpen" in site/README.md.
{
  lib,
  stdenv,
  fetchurl,
  autoPatchelfHook,
}:

stdenv.mkDerivation (finalAttrs: {
  pname = "redpen";
  version = "0.16.0";

  src = fetchurl {
    url = "https://github.com/steveyackey/redpen/releases/download/v${finalAttrs.version}/redpen-linux-x86_64.tar.gz";
    hash = "sha256-tlEP976aF0IDsbidn6ptSSxOPzhfjOKRefyflbFbLMI=";
  };
  sourceRoot = ".";

  nativeBuildInputs = [ autoPatchelfHook ];
  dontConfigure = true;
  dontBuild = true;

  installPhase = ''
    runHook preInstall
    install -Dm755 redpen $out/bin/redpen
    runHook postInstall
  '';

  doInstallCheck = true;
  installCheckPhase = ''
    runHook preInstallCheck
    $out/bin/redpen --version
    runHook postInstallCheck
  '';

  meta = {
    description = "Static site generator, one binary";
    homepage = "https://use-redpen.dev/";
    license = lib.licenses.mit;
    sourceProvenance = [ lib.sourceTypes.binaryNativeCode ];
    mainProgram = "redpen";
    platforms = [ "x86_64-linux" ];
  };
})
