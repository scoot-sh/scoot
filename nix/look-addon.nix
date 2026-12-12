# An add-on look: a look that ships outside scoot's own catalog (looks/)
# because its wallpaper is not free, packaged so that installing it is a
# choice and nixpkgs' licence check sees it. The package lays the look's
# directory (addons/looks/<look>/: look.toml, credits.json, the wallpaper
# crops and its app files) at `share/scoot/looks/<look>`, where scoot's
# runtime catalog finds it from a NixOS system profile
# (`/run/current-system/sw/share/scoot/looks`).
#
# `meta.license` is the look's MIT plus its wallpaper's licence, read from
# its credits.json (nix/lib/look-addon-licenses.nix): evergreen's Unsplash
# License is unfree, so with `allowUnfree = false` nixpkgs refuses the
# package by name, and nothing else changes. Built from the consumer's own
# package set (the flake's overlay calls this with `final.callPackage`), so
# it is their `config.allowUnfree` that decides; it is never a flake
# `packages` output, where `nix flake check` would evaluate it under the
# flake's own default config.
#
# `passthru.lookSource` is the same directory as a plain source path:
# `programs.scoot.looks` takes the package, forces its derivation (so the
# licence check runs) and reads the look from here at evaluation, with no
# import-from-derivation. Read directly, `pkgs.<addon>.lookSource` skips
# nixpkgs' check: it is only reached by reaching into passthru on purpose,
# and every module path goes through `lookItem`
# (nix/lib/look-shipped.nix), which forces the derivation first.
{
  lib,
  stdenvNoCC,
  look,
}:

let
  lookSource = builtins.path {
    path = ../addons/looks + "/${look}";
    name = "scoot-look-${look}-source";
  };
  manifest = builtins.fromTOML (builtins.readFile (lookSource + "/look.toml"));
  credits = builtins.fromJSON (builtins.readFile (lookSource + "/credits.json"));
in
stdenvNoCC.mkDerivation {
  pname = "scoot-look-${look}";
  # The add-on follows scoot's own version: it changes only with the repo.
  version = (builtins.fromTOML (builtins.readFile ../Cargo.toml)).workspace.package.version;

  src = lookSource;
  dontConfigure = true;
  dontBuild = true;
  installPhase = ''
    runHook preInstall
    mkdir -p "$out/share/scoot/looks"
    cp -r . "$out/share/scoot/looks/${look}"
    runHook postInstall
  '';

  passthru = { inherit lookSource; };

  meta = {
    description = "${manifest.title}, an add-on look for scoot: ${manifest.description}";
    longDescription = ''
      Wallpaper: "${credits.title}" by ${credits.author} (${credits.page}),
      ${credits.license} (${credits.licenseUrl}). The look's tokens are MIT.
    '';
    homepage = "https://github.com/scoot-sh/scoot";
    license = [
      lib.licenses.mit
      (import ./lib/look-addon-licenses.nix { inherit lib; } credits.license)
    ];
    platforms = lib.platforms.linux ++ lib.platforms.darwin;
  };
}
