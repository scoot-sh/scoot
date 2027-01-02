# The design lab (lab/) as a static bundle, for the docs site's /lab/
# (nix/docs-site.nix copies `$out` into its own `$out/lab/`).
#
# Its own derivation, so a docs-only change reuses it and a lab change does
# not rebuild the site's dependencies. `fetchPnpmDeps` vendors
# lab/pnpm-lock.yaml (hash-pinned), `pnpmConfigHook` installs it offline,
# then `vite build` writes the bundle. Vite's `base: "./"` makes every URL
# in it relative, so it works under any prefix. Type checking and the tests
# stay in the CI `lab` job; this builds what ships.
#
# The bundle is published, so `lab/scripts/check-bundle.mjs` fails the build
# on any file outside its allowlist (a `.md`, a reference image, a photo that
# is neither a shipped look's or lab proposal's wallpaper nor a music-player
# cover credited in lab/src/scene/clients/covers/credits.json, an image
# inlined as base64, ...). The bundle carries
# THIRD-PARTY-LICENSES.txt (lab/vite-licenses.ts) for the code and fonts it
# includes, the covers' photo credits, and the credits of the third-party
# images two shipped looks wear (looks/<look>/credits.json, which
# check-bundle.mjs holds each of those wallpaper files to).
#
# Updating the `pnpmDeps.hash` below after `lab/pnpm-lock.yaml` changes: run
# `scripts/update-pnpm-deps-hash` on x86_64 Linux (dev/pnpm-deps-hash.md). By hand:
# set it to `""`, run `nix build .#docs-site.lab.pnpmDeps`, copy the `got:
# sha256-…` value back here, and set the `# pnpm-lock sha256:` line above
# it to `sha256sum lab/pnpm-lock.yaml` (scripts/check-repo-rules checks it).
{
  lib,
  stdenv,
  nodejs-slim,
  pnpm,
  pnpmConfigHook,
  fetchPnpmDeps,
}:

let
  fs = lib.fileset;
  # What `vite build` reads, so a test-, script- or notes-only change does
  # not rebuild the bundle: lab/ without its tests, scripts (but the bundle
  # gate), Markdown and local build state, plus what
  # lab/src/tokens/presets.ts and default-bar.ts import from outside lab/
  # (the shipped looks, their example desktops, the add-on looks' tokens
  # and desktops, scootbar's built-in bar), and the letters scoot draws
  # itself (lab/src/tokens/strokes.ts). Keep `looks`, `examples` and
  # `addons` in step with those `import.meta.glob`s.
  lab = fs.unions [
    (fs.difference ../lab (
      fs.unions [
        ../lab/tests
        ../lab/scripts
        (fs.maybeMissing ../lab/node_modules)
        (fs.maybeMissing ../lab/dist)
        (fs.fileFilter (f: f.hasExt "md") ../lab)
      ]
    ))
    ../lab/scripts/check-bundle.mjs
  ];
  looks = fs.fileFilter (
    f:
    f.name == "look.toml"
    || f.name == "wallpaper.scene.json"
    || f.name == "credits.json"
    ||
      builtins.match "wallpaper(\\.[1-9][0-9]{0,2}x[1-9][0-9]{0,2})?\\.(png|jpg|jpeg|webp)" f.name != null
  ) ../looks;
  exampleFiles =
    f:
    builtins.elem f.name [
      "scoot.toml"
      "bar.toml"
      "foot.ini"
      "launch.toml"
      "notify.toml"
    ];
  examples = fs.fileFilter exampleFiles ../docs/examples;
  # The add-on looks (addons/): their tokens and example desktops only,
  # never a wallpaper file. Their photos are not free, and this bundle is
  # (lab/src/tokens/addon-wallpapers.ts; check-bundle.mjs refuses them).
  addons = fs.unions [
    (fs.fileFilter (f: f.name == "look.toml") ../addons/looks)
    (fs.fileFilter exampleFiles ../addons/examples)
  ];
in
stdenv.mkDerivation (finalAttrs: {
  pname = "scoot-design-lab";
  # Keep in step with lab/package.json.
  version = "0.0.0";

  src = fs.toSource {
    root = ../.;
    fileset = fs.unions [
      lab
      looks
      examples
      addons
      ../resources/default-bar.toml
      ../src/scoot/strokes.blood
    ];
  };

  pnpmRoot = "lab";

  pnpmDeps = fetchPnpmDeps {
    inherit (finalAttrs) pname version;
    inherit pnpm;
    # The lockfile and manifests alone: the dependency hash must not move
    # when a source file does.
    src = fs.toSource {
      root = ../lab;
      fileset = fs.unions [
        ../lab/package.json
        ../lab/pnpm-lock.yaml
        ../lab/pnpm-workspace.yaml
      ];
    };
    fetcherVersion = 4;
    # pnpm-lock sha256: e4a59a88527ace8239b9fc685fff0c59da00f70166993025515847ce0d24cbdb
    hash = "sha256-iV3rC7sRag7tZWJKGCUH5NDAleVH2ww/46uyoEaHA44=";
  };

  nativeBuildInputs = [
    nodejs-slim
    pnpm
    pnpmConfigHook
  ];

  buildPhase = ''
    runHook preBuild

    cd lab
    pnpm exec vite build
    node scripts/check-bundle.mjs dist ../looks src/looks

    runHook postBuild
  '';

  installPhase = ''
    runHook preInstall

    cp -r dist $out

    runHook postInstall
  '';

  meta = {
    description = "scoot design lab, a static bundle served at the docs site's /lab/";
    homepage = "https://github.com/scoot-sh/scoot";
    # MIT, plus the licenses of the third-party wallpapers it carries
    # (afterglow's and linen's, NOTICE).
    license = [ lib.licenses.mit ] ++ import ./lib/look-wallpaper-licenses.nix { inherit lib; };
    # The pnpm deps hash above is x86_64-linux's: fetchPnpmDeps vendors a
    # different tree on aarch64 and Darwin, so the build fails there.
    platforms = [ "x86_64-linux" ];
  };
})
