# The programs of others that the desktop modules change, so that no cache has them, and the cursor theme.
# `checks.<system>.desktop-packages`, which nix-build.yml builds on main and puts into the public
# cache: nobody who installs the desktop has to compile them, nor the jobs of CI that boot it.
{ pkgs, linkFarm }:

linkFarm "scoot-desktop-packages" {
  cliphist = import ./modules/clipboard-cliphist.nix { inherit pkgs; };
  mako = import ./modules/notifications-mako.nix { inherit pkgs; };
  mocu-cursor-theme = import ./mocu-cursor-theme.nix { inherit pkgs; };
  udiskie = import ./lib/udiskie-default.nix { inherit pkgs; };
}
