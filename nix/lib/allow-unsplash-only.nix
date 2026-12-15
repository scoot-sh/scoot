# The one unfree licence the flake allows, for the docs site alone: the
# site (nix/docs-site.nix) shows two screenshots of the evergreen add-on
# look over its Unsplash License photo (NOTICE), so it declares that
# licence, which nixpkgs counts unfree (nix/lib/look-addon-licenses.nix).
# Used as `config.allowUnfreePredicate` of the package set flake.nix builds
# `.#docs-site` from, so `nix build .#docs-site` and `nix flake check` need
# no `allowUnfree`. True when every unfree licence a package carries is
# exactly that entry; any other unfree licence, alone or beside it, is
# refused. Never applied to the flake's other outputs, the overlay or a
# consumer's package set.
{ lib }:
let
  unsplash = import ./look-addon-licenses.nix { inherit lib; } "Unsplash";
in
pkg: lib.all (l: (l.free or true) || l == unsplash) (lib.toList (pkg.meta.license or [ ]))
