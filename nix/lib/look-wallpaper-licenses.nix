# The licenses of the third-party images two shipped looks wear as their
# wallpapers (NOTICE; looks/<look>/credits.json): afterglow's ESO artwork
# under CC BY 4.0 and linen's photograph under the Unsplash License. A
# package that carries those files (the design lab's bundle, the docs site
# that serves it and shows screenshots of those looks) lists these beside
# its own MIT license.
#
# nixpkgs has no attribute for the Unsplash License, so it is spelled out
# here. It allows using, copying, modifying and redistributing the image,
# commercially too and without attribution; its one limit is on compiling
# Unsplash images into a similar or competing photo service, which neither
# running nor redistributing these packages does. `free = true` records
# that it puts no restriction on a user of the package (nixpkgs' `free`
# gates evaluation behind `allowUnfree`); it is not an OSI or FSF approval.
{ lib }:
[
  lib.licenses.cc-by-40
  {
    shortName = "unsplash";
    fullName = "Unsplash License";
    url = "https://unsplash.com/license";
    free = true;
    redistributable = true;
  }
]
