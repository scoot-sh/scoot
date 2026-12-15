# The licenses of the third-party images two shipped looks wear as their
# wallpapers (NOTICE; looks/<look>/credits.json): afterglow's ESO artwork
# under CC BY 4.0 and linen's photograph under CC0 1.0 (published on
# Unsplash in 2016, before Unsplash's own license replaced CC0). A package
# that carries those files (the design lab's bundle, the docs site that
# serves it and shows screenshots of those looks) lists these beside its
# own MIT license. The lab's music covers (lab/src/scene/clients/covers/,
# CC0 1.0) fall under the same list, and lab/scripts/check-bundle.mjs
# refuses a cover under any licence outside it. Both are free in nixpkgs'
# sense. The docs site also shows two screenshots of the evergreen add-on
# over its Unsplash License photo (NOTICE), so it adds that licence
# (nix/lib/look-addon-licenses.nix) to this list, and the flake allows
# that one unfree licence for it (nix/lib/allow-unsplash-only.nix).
{ lib }:
[
  lib.licenses.cc-by-40
  lib.licenses.cc0
]
