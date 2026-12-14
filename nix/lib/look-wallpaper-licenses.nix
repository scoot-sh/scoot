# The licenses of the third-party images two shipped looks wear as their
# wallpapers (NOTICE; looks/<look>/credits.json): afterglow's ESO artwork
# under CC BY 4.0 and linen's photograph under CC0 1.0 (published on
# Unsplash in 2016, before Unsplash's own license replaced CC0). A package
# that carries those files (the design lab's bundle, the docs site that
# serves it and shows screenshots of those looks) lists these beside its
# own MIT license. Both are free in nixpkgs' sense. The docs site also
# shows screenshots of Unsplash License photos (NOTICE: two of retired
# looks, two of the evergreen add-on), which this list does not name, so
# its license metadata is incomplete for those.
{ lib }:
[
  lib.licenses.cc-by-40
  lib.licenses.cc0
]
