# The docs site (site/): Astro Starlight over pnpm, built offline.
#
# `fetchPnpmDeps` vendors the locked dependencies into the store (hash-pinned,
# no network at build time beyond that hash); `pnpmConfigHook` installs them
# offline; then `astro build` renders the static site (including the
# `mdLinksToPages` integration, which rewrites relative `.md` links to pages
# in `*.html` only) and the five gate scripts run inside the sandbox:
# `check-llms` (llms.txt covers every page, every `.md` twin exists),
# `check-md-links` (no built HTML page links a raw `.md` twin, and every
# rewritten link resolves to a page in `dist/` and every `#fragment`
# names an `id` on its target; `test-check-md-links` pins its fixtures), `check-assets` (every CSS
# `url()` and every HTML `src`/`href`/`srcset` naming an asset resolves to
# a file in `dist/`, base-aware; `test-check-assets` pins its fixture: one
# missing font plus one missing image must fail), `test-snippets` (fenced
# toml/sh blocks are sound in `.md` and `.mdx`), `test-mdx-twin` (the
# fixture `.mdx` page converts to plain Markdown with fences intact, and a
# broken variant trips the `<[A-Z]` JSX gate — both directions) and
# `check-nix` (`nix-instantiate --parse` over
# every fenced nix block, so the flake/module snippets cannot rot at the
# syntax level; evaluation is pinned in nix/tests.nix, which
# `nix flake check` runs) and `test-tour-hero` (under the cat hero, the
# homepage shows the promo tour: a muted, looping, inline `<video>` with controls, a poster
# and no `autoplay` attribute, WebM then MP4, within the size budgets,
# its caption crediting the wallpaper and linking the commit
# `tour/tour.json` records).
# `$out` is the static `dist/` tree, ready for GitHub Pages, with the design
# lab's prebuilt bundle (nix/design-lab.nix, `passthru.lab`) at `$out/lab/`.
# The lab is copied in after `astro build`, so Pagefind never indexes it and
# llms.txt never lists it, and before the gates, so `check-assets` also
# resolves every asset the lab's page and stylesheet name.
#
# Updating the `pnpmDeps.hash` below after `site/pnpm-lock.yaml` changes: run
# `scripts/update-pnpm-deps-hash` on x86_64 Linux (dev/pnpm-deps-hash.md). By hand:
# set it to `""`, run `nix build .#docs-site.pnpmDeps`, copy the `got:
# sha256-…` value back here, and set the `# pnpm-lock sha256:` line above
# it to `sha256sum site/pnpm-lock.yaml` (scripts/check-repo-rules checks it).
{
  lib,
  stdenv,
  nodejs-slim,
  pnpm,
  pnpmConfigHook,
  fetchPnpmDeps,
  nix,
  design-lab,
}:

let
  # The add-on look whose screenshots the site shows (NOTICE).
  evergreenCredits = builtins.fromJSON (builtins.readFile ../addons/looks/evergreen/credits.json);
in
stdenv.mkDerivation (finalAttrs: {
  pname = "scoot-docs-site";
  # Keep in step with site/package.json.
  version = "0.1.0";

  # The site tree only, never a developer's `node_modules/` or a stale
  # root `dist/` (either would ride into the store; a stale `dist/` would
  # shadow the build). The `dist` exclusion is the site root only:
  # `test-check-assets`'s fixtures carry miniature `dist/` trees of their
  # own (`site/scripts/fixtures/`), which must reach the sandbox.
  src = builtins.path {
    path = ../site;
    name = "scoot-docs-site-src";
    filter =
      path: type:
      let
        base = baseNameOf path;
      in
      base != "node_modules" && path != ../site + "/dist";
  };

  pnpmDeps = fetchPnpmDeps {
    inherit (finalAttrs) pname version src;
    inherit pnpm;
    fetcherVersion = 4;
    # pnpm-lock sha256: a3ddfb73ceb0d3b9e47a8813e37a79652bada90601e0f36ab73b21946babae1e
    hash = "sha256-k/ju9Gf6S2I2jWzuRUi5hbRpXQe+6hOab1mz/mGskgs=";
  };

  nativeBuildInputs = [
    nodejs-slim
    pnpm
    pnpmConfigHook
    nix
  ];

  buildPhase = ''
    runHook preBuild

    pnpm build
    cp -r --no-preserve=mode ${design-lab} dist/lab
    pnpm check
    pnpm check-lockfile
    pnpm check-md-links
    pnpm test-check-md-links
    pnpm check-assets
    pnpm test-check-assets
    pnpm test-snippets
    pnpm test-snippet-names
    pnpm test-mdx-twin
    pnpm test-nix
    pnpm test-tour-hero

    runHook postBuild
  '';

  installPhase = ''
    runHook preInstall

    cp -r dist $out

    runHook postInstall
  '';

  passthru.lab = design-lab;

  meta = {
    description = "scoot documentation site (Astro Starlight, with llms.txt)";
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
    # The pnpm deps hash above is x86_64-linux's: fetchPnpmDeps vendors a
    # different tree on aarch64 and Darwin, so the build fails there.
    platforms = [ "x86_64-linux" ];
  };
})
