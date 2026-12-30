# redpen, the static site generator that builds the docs site (site/): the
# binary of its GitHub release, pinned by hash.
#
# A package here and not a flake input, so whoever takes scoot's flake as an
# input does not lock redpen and what builds it too. The binary needs only
# glibc.
#
# To move to another release, change `version` and take the `got:` hash
# from `nix build .#docs-site.redpen`, then run `redpen update-theme site`
# with the new binary: it brings the files of redpen's own theme that we left
# as they were (site/static/style.css) up to date (site/README.md).
{
  lib,
  stdenv,
  fetchurl,
  autoPatchelfHook,
}:

stdenv.mkDerivation (finalAttrs: {
  pname = "redpen";
  version = "0.14.0";

  src = fetchurl {
    url = "https://github.com/steveyackey/redpen/releases/download/v${finalAttrs.version}/redpen-linux-x86_64.tar.gz";
    hash = "sha256-j8H79P5cynLU6oMZUdJTl3szYy5AieeTG54oM31APZs=";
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
