# The Rust packages for Debian, Fedora, openSUSE and Arch as somebody may have
# them installed: made by packaging/'s own scripts, specs and PKGBUILDs, but with
# a small script in the place of each program, so that nothing is compiled. What
# an upgrade meets is there as it is: names, versions, dependencies, files, modes
# and scripts. nix/blood-upgrade-check.nix and blood/bench/package/distro.sh put
# the packages of the programs in Blood over them, and them over those.
#
# In `old`, a version older than any release; in `new`, one newer than any.
{
  lib,
  stdenvNoCC,
  dpkg,
  libarchive,
  python3,
  rpm,
  writeShellScriptBin,
  zstd,
  # Debian's word for the architecture: arm64 or amd64.
  arch,
}:
let
  root = ../.;
  versions = {
    old = "0.0.1";
    new = "99.0.0";
  };
  machine =
    {
      arm64 = "aarch64";
      amd64 = "x86_64";
    }
    .${arch};
  # What is built says who it is, and does the little that its package's own
  # script asks of it.
  cargo = writeShellScriptBin "cargo" ''
    case $1 in
      deny) echo "every crate and its license"; exit ;;
      build) ;;
      *) echo "a stand-in for cargo does not know: $*" >&2; exit 1 ;;
    esac
    while [ $# -gt 0 ]; do case $1 in -p) name=$2; shift ;; esac; shift; done
    at=''${CARGO_TARGET_DIR:-target}/release
    mkdir -p "$at"
    version=$(sed -n '/^\[workspace\.package\]/,/^\[/s/^version = "\(.*\)"$/\1/p' Cargo.toml)
    printf '#!/bin/sh\necho "%s %s in Rust"\n' "$name" "$version" >"$at/$name"
    chmod +x "$at/$name"
  '';
  # Debian's own finds a library's package by its list of what is installed; none is here.
  shlibdeps = writeShellScriptBin "dpkg-shlibdeps" ''
    case $* in
      */scoot) libs=", libinput10 (>= 1.15), libpixman-1-0 (>= 0.30), libseat1 (>= 0.5), libudev1 (>= 183), libxkbcommon0 (>= 0.5)" ;;
      */scootlaunch | */scootgreet) libs=", libxkbcommon0 (>= 0.5)" ;;
      *) libs= ;;
    esac
    echo "shlibs:Depends=libc6 (>= 2.34), libgcc-s1 (>= 4.2)$libs"
  '';
  # The script is meant for root, whose files stay root's.
  asRoot = writeShellScriptBin "dpkg-deb" ''exec ${dpkg}/bin/dpkg-deb --root-owner-group "$@"'';
in
stdenvNoCC.mkDerivation {
  name = "scoot-rust-stand-ins-${arch}";
  src = lib.fileset.toSource {
    inherit root;
    fileset =
      with lib.fileset;
      unions [
        (fileFilter (f: !f.hasExt "md") ../packaging/arch)
        (fileFilter (f: !f.hasExt "md") ../packaging/deb)
        (fileFilter (f: !f.hasExt "md") ../packaging/rpm)
        (fileFilter (f: !f.hasExt "md") ../packaging/scootgreet)
        ../resources/scoot-session
        ../resources/scoot-portals.conf
        ../resources/systemd/user
        ../crates/scootgreet/scripts
        ../scripts/sync-packaging-versions
        ../scripts/workspace-version
        ../Cargo.toml
        ../LICENSE
        ../NOTICE
      ];
  };
  nativeBuildInputs = [
    cargo
    shlibdeps
    asRoot
    dpkg
    libarchive
    python3
    rpm
    zstd
  ];
  passthru = { inherit versions; };
  dontFixup = true;
  # What systemd's macros say. openSUSE makes the folders of tmpfiles.d by a
  # trigger of systemd's own package, so there that macro is empty.
  macros = ''
    %_userunitdir /usr/lib/systemd/user
    %_tmpfilesdir /usr/lib/tmpfiles.d
    %_sharedstatedir /var/lib
    %_prefix /usr
    %_bindir /usr/bin
    %_datadir /usr/share
    %_defaultlicensedir /usr/share/licenses
    %_docdir_fmt %{NAME}
    %__strip true
    %__os_install_post %{nil}
    %systemd_user_post() if [ $1 -eq 1 ] && [ -x /usr/lib/systemd/systemd-update-helper ]; then /usr/lib/systemd/systemd-update-helper install-user-units %{?*} || :; fi
    %systemd_user_preun() if [ $1 -eq 0 ] && [ -x /usr/lib/systemd/systemd-update-helper ]; then /usr/lib/systemd/systemd-update-helper remove-user-units %{?*} || :; fi
  '';
  fedora = ''
    %dist .fc43
    %_defaultdocdir /usr/share/doc
    %tmpfiles_create() systemd-tmpfiles --create %{?*} || :
  '';
  suse = ''
    %suse_version 1699
    %_defaultdocdir /usr/share/doc/packages
    %tmpfiles_create() %{nil}
  '';
  buildPhase = ''
    export HOME=$TMPDIR SOURCE_DATE_EPOCH=315532800
    patchShebangs scripts packaging/deb packaging/scootgreet/fill-scripts
    names="scootbg scoot scootbar scootlaunch scootnotify scoot-globalshortcuts-portal scootgreet"
    printf '%s\n%s\n' "$macros" "$fedora" >$TMPDIR/macros-fedora
    printf '%s\n%s\n' "$macros" "$suse" >$TMPDIR/macros-suse

    pack() { # AGE VERSION
      local own=$TMPDIR/$1 tree=$TMPDIR/$1/scoot-$2
      mkdir -p $own $out/$1
      cp -r . $tree
      sed -i '/^\[workspace\.package\]/,/^\[/s/^version = ".*"/version = "'$2'"/' $tree/Cargo.toml
      python3 $tree/scripts/sync-packaging-versions --root $tree --date "Thu Dec 31 2099" >/dev/null

      sh $tree/packaging/deb/build-deb.sh --source $tree --out $own/deb >$own/deb.log 2>&1 || { cat $own/deb.log; exit 1; }
      cp $own/deb/*.deb $out/$1/

      echo "every crate and its license" >$tree/THIRD-PARTY-LICENSES
      for system in fedora suse; do
        local top=$own/$system
        mkdir -p $top/{SOURCES,BUILD,RPMS,SRPMS,SPECS,tmp}
        tar -czf $top/SOURCES/scoot-$2-vendored.tar.gz --transform "s,^scoot-$2,source," -C $own scoot-$2
        cp $TMPDIR/macros-$system $HOME/.rpmmacros
        for name in $names; do
          rpmbuild -bb --nodeps --target ${machine}-linux \
            --define "_topdir $top" --define "_tmppath $top/tmp" --define "_dbpath $TMPDIR/rpmdb" --define "_buildhost here" \
            $tree/packaging/rpm/$name.spec >$top/log 2>&1 || { cat $top/log; exit 1; }
        done
        for rpm in $top/RPMS/*/*.rpm; do
          at=$(basename $rpm)
          # On openSUSE the name says nothing of the system.
          [ $system = fedora ] || at=''${at%.${machine}.rpm}.suse.${machine}.rpm
          cp $rpm $out/$1/$at
        done
      done

      # makepkg wants Arch around it. But a PKGBUILD is a script: this asks it what
      # it says and installs, and packs that as makepkg does.
      for name in $names; do
        (
          srcdir=$own pkgdir=$own/arch/$name
          mkdir -p $pkgdir
          cd $tree/packaging/arch/$name
          depends=() optdepends=() provides=() conflicts=() install=
          . ./PKGBUILD
          cd $srcdir
          build >/dev/null
          cd $srcdir
          package
          cd $tree/packaging/arch/$name
          {
            printf '%s = %s\n' pkgname $pkgname pkgbase $pkgname pkgver $pkgver-$pkgrel pkgdesc "$pkgdesc" \
              url "$url" builddate 315532800 packager nobody size 1 arch ${machine} license MIT
            for x in "''${depends[@]}"; do echo "depend = $x"; done
            for x in "''${optdepends[@]}"; do echo "optdepend = $x"; done
            for x in "''${provides[@]}"; do echo "provides = $x"; done
            for x in "''${conflicts[@]}"; do echo "conflict = $x"; done
          } >$pkgdir/.PKGINFO
          [ -z "$install" ] || cp $install $pkgdir/.INSTALL
          cd $pkgdir
          bsdtar --uid 0 --gid 0 -cf - .PKGINFO $(ls -A | grep -vx .PKGINFO) | zstd -q >$out/$1/$name-$pkgver-$pkgrel-${machine}.pkg.tar.zst
        )
      done
      # Seven packages in four ways.
      [ "$(ls $out/$1 | wc -l)" = 28 ] || { ls $out/$1; exit 1; }
    }
    pack old ${versions.old}
    pack new ${versions.new}
  '';
  installPhase = ":";
}
