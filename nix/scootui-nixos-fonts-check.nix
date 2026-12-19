# A stock NixOS's fonts, as scoot's shell apps find them with no `--font`
# and no look: wired into `nix flake check` as
# `checks.<system>.scootui-nixos-fonts` (Linux only).
#
# The real `scootbar daemon --check` loads the font exactly as a start
# does, through scootui's search, which the login screen, the lock screen,
# the launcher and the notifications share. It runs against the
# `/etc/fonts` a NixOS evaluation builds. The build sandbox has no
# `/usr/share/fonts`, so none of scootui's well-known files exists there:
# the font comes from fontconfig's configuration or not at all, as on a
# NixOS machine.
#
# - stock: NixOS's whole `/etc/fonts` with no `fonts.packages`. nixpkgs'
#   own `fonts.conf` names DejaVu (minimal) as a `<dir>`.
# - packages: NixOS's whole `/etc/fonts` with DejaVu as the one
#   `fonts.packages` entry, less fonts.conf's own store `<dir>`s: the font
#   can only come through fonts.conf's absolute include of
#   `/etc/fonts/conf.d`, a directory, and `00-nixos-cache.conf` in it,
#   where each `fonts.packages` entry is a `<dir>`.
# - control: a configuration that names no directory is refused with
#   `no font`, so the two above pass for the right reason.
{
  lib,
  pkgs,
  runCommand,
  scootbar,
}:
let
  etcFontsOf =
    fontPackages:
    (pkgs.nixos {
      fonts.packages = fontPackages;
      # Only `/etc/fonts` is wanted: no boot loader, and a root file
      # system the evaluation can read (`environment.etc` reads it through
      # the zfs module).
      boot.isContainer = true;
      fileSystems."/" = {
        device = "none";
        fsType = "tmpfs";
      };
      system.stateVersion = lib.trivial.release;
    }).config.environment.etc.fonts.source;
in
runCommand "scootui-nixos-fonts"
  {
    stock = etcFontsOf [ ];
    packages = etcFontsOf [ pkgs.dejavu_fonts ];
    dejavu = pkgs.dejavu_fonts;
  }
  ''
    export HOME=$TMPDIR/home XDG_RUNTIME_DIR=$TMPDIR/run
    mkdir -p "$HOME" "$XDG_RUNTIME_DIR"
    unset WAYLAND_DISPLAY XDG_DATA_DIRS XDG_DATA_HOME
    printf 'right = ["clock"]\n' >$TMPDIR/bar.toml

    # NixOS's /etc/fonts, where this build can read it: the same files,
    # with fonts.conf's absolute include of /etc/fonts/conf.d pointed at
    # the copy.
    relocate() {
      # Not the whole tree: its legacy 2.11/fonts.conf links to
      # /etc/fonts/fonts.conf, which is not here.
      mkdir -p "$2"
      cp -L "$1"/fonts.conf "$2"/
      cp -rL "$1"/conf.d "$2"/
      chmod -R u+w "$2"
      grep -q '<include ignore_missing="yes">/etc/fonts/conf.d</include>' "$2"/fonts.conf || {
        echo "NixOS's fonts.conf no longer includes /etc/fonts/conf.d:"; cat "$2"/fonts.conf; exit 1
      }
      sed -i "s|>/etc/fonts/conf.d<|>$2/conf.d<|" "$2"/fonts.conf
    }
    relocate "$stock" $TMPDIR/stock
    relocate "$packages" $TMPDIR/packages
    grep -q "<dir>$dejavu</dir>" $TMPDIR/packages/conf.d/00-nixos-cache.conf || {
      echo "fonts.packages is not a <dir> in 00-nixos-cache.conf:"; cat $TMPDIR/packages/conf.d/00-nixos-cache.conf; exit 1
    }
    sed -i '\|<dir>/nix/store/|d' $TMPDIR/packages/fonts.conf
    ! grep -q '<dir>/nix/store/' $TMPDIR/packages/fonts.conf || {
      echo "a store <dir> is left in fonts.conf:"; cat $TMPDIR/packages/fonts.conf; exit 1
    }
    printf '<fontconfig></fontconfig>\n' >$TMPDIR/none.conf

    run() {
      status=0
      got=$(FONTCONFIG_FILE=$2 ${scootbar}/bin/scootbar daemon --check --config $TMPDIR/bar.toml 2>$TMPDIR/err) || status=$?
      echo "$1: exit $status, $got"
    }
    run stock $TMPDIR/stock/fonts.conf
    [ "$status" = 0 ] && [ "$got" = ok ] || { echo "no font on stock NixOS:"; cat $TMPDIR/err; exit 1; }
    run packages $TMPDIR/packages/fonts.conf
    [ "$status" = 0 ] && [ "$got" = ok ] || { echo "fonts.packages not found:"; cat $TMPDIR/err; exit 1; }
    run control $TMPDIR/none.conf
    [ "$status" = 1 ] && grep -q "no font" $TMPDIR/err || {
      echo "control failed: a font was found with no directory named:"; cat $TMPDIR/err; exit 1
    }
    mkdir -p $out
  ''
