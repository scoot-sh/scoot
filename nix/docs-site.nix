# The docs site (site/): Markdown built by redpen (nix/redpen.nix).
#
# `site/scripts/build.sh --check` is the whole build: redpen renders the
# pages, `finish.mjs` writes the Markdown twins and the llms sets, the design
# lab's prebuilt bundle (nix/design-lab.nix, `passthru.lab`) is copied to
# `dist/lab/`, and then every gate runs over the result (site/README.md says
# what each one fails on). The lab is copied in after the build, so the search
# index and llms.txt never see it, and before the gates, so `check-assets`
# also resolves every asset its page and stylesheet name.
#
# `$out` is the static `dist/` tree, ready for GitHub Pages.
{
  lib,
  stdenvNoCC,
  nodejs-slim,
  python3,
  nix,
  redpen,
  design-lab,
}:

let
  # The add-on look whose screenshots the site shows (NOTICE).
  evergreenCredits = builtins.fromJSON (builtins.readFile ../addons/looks/evergreen/credits.json);
in
stdenvNoCC.mkDerivation {
  pname = "scoot-docs-site";
  version = "0.2.0";

  # The site tree only, never a developer's stale root `dist/`. The `dist` exclusion is the site root only:
  # `test-check-assets`'s fixtures carry miniature `dist/` trees of their
  # own (`site/scripts/fixtures/`), which must reach the sandbox.
  src = builtins.path {
    path = ../site;
    name = "scoot-docs-site-src";
    filter = path: type: path != toString ../site + "/dist";
  };

  nativeBuildInputs = [
    redpen
    nodejs-slim
    python3
    nix
  ];

  buildPhase = ''
    runHook preBuild
    # nix-instantiate (check-nix) writes under $HOME.
    export HOME=$TMPDIR
    LAB=${design-lab} sh scripts/build.sh --check
    runHook postBuild
  '';

  installPhase = ''
    runHook preInstall

    cp -r dist $out

    runHook postInstall
  '';

  passthru = {
    inherit redpen;
    lab = design-lab;
  };

  meta = {
    description = "scoot documentation site (redpen, with llms.txt)";
    homepage = "https://github.com/scoot-sh/scoot";
    # MIT, plus the licenses of the third-party wallpapers it carries
    # (afterglow's and linen's, NOTICE), plus the licence of the photo two
    # of its screenshots show (evergreen's, read from its credits.json:
    # the Unsplash License, which nixpkgs counts unfree but
    # redistributable). The flake builds this package from a package set
    # that allows that one licence (nix/lib/allow-unsplash-only.nix);
    # from any other package set, nixpkgs refuses it unless allowed.
    license = [
      lib.licenses.mit
    ]
    ++ import ./lib/look-wallpaper-licenses.nix { inherit lib; }
    ++ [
      (import ./lib/look-addon-licenses.nix { inherit lib; } evergreenCredits.license)
    ];
    # The lab's pnpm deps hash is x86_64-linux's (nix/design-lab.nix), and
    # nix/redpen.nix pins that system's binary.
    platforms = [ "x86_64-linux" ];
  };
}
