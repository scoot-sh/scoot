# The nixpkgs license of an add-on look's wallpaper, by the `license` its
# credits.json names (addons/looks/<look>/credits.json). nixpkgs has no
# entry for the Unsplash License (https://unsplash.com/license): it lets
# anyone use, copy, modify and distribute a photo, commercially too, with
# no attribution, but not sell it unmodified or compile photos into a
# service like Unsplash. Those limits make it non-free in nixpkgs' sense
# (no free-software or free-culture definition allows them), while
# redistribution is allowed, so the entry is `free = false;
# redistributable = true`, like `lib.licenses.unfreeRedistributable` but
# naming the licence. A credits.json naming a licence this table does not
# know fails the evaluation, rather than guessing.
{ lib }:
license:
{
  "Unsplash" = {
    shortName = "unsplash";
    fullName = "Unsplash License";
    url = "https://unsplash.com/license";
    free = false;
    redistributable = true;
  };
  "CC0-1.0" = lib.licenses.cc0;
  "CC-BY-4.0" = lib.licenses.cc-by-40;
}
.${license}
  or (throw "nix/lib/look-addon-licenses.nix: no nixpkgs license for `${license}`; add one")
