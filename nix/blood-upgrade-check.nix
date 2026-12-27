# An upgrade from the Rust packages to those of the programs in Blood, back to
# Rust, and removal, each with that system's own package manager (dpkg, rpm,
# pacman) in a root folder of its own that holds nothing else. No network and no
# images, so it runs in Nix's sandbox; blood/bench/package/distro.sh does the
# same with apt, dnf, zypper and pacman in whole systems, and starts the programs.
#
#   nix build .#legacyPackages.aarch64-linux.scoot-blood-distro.arm64.tests.upgrade
{
  lib,
  runCommand,
  bash,
  bubblewrap,
  coreutils,
  diffutils,
  dpkg,
  findutils,
  gawk,
  gnugrep,
  gnused,
  gnutar,
  gzip,
  nfpm,
  pacman,
  rpm,
  xz,
  zstd,
  writeShellScript,
  # Debian's word for the architecture, the packages, the programs in them, and
  # the Rust packages (./blood-rust-packages.nix).
  arch,
  packages,
  built,
  rust,
}:
let
  # What each format calls the things that the packages ask for: one empty
  # package has them all, so that their dependencies are held against something.
  provided = {
    deb = [
      "libc6 (= 2.36)"
      "libgcc-s1 (= 12)"
      "libinput10 (= 1.22)"
      "libpixman-1-0 (= 0.42)"
      "libseat1 (= 0.7)"
      "libudev1 (= 252)"
      "libxkbcommon0 (= 1.5)"
      "libpam0g (= 1.5)"
      "libx11-data"
      "greetd"
      "cage"
    ];
    rpm = [
      "glibc = 2.42"
      "libxkbcommon"
      "libinput"
      "libseat"
      "systemd-libs"
      "pam-libs"
      "libX11-common"
      "/bin/sh"
      "greetd"
      "user(greetd)"
      "group(greetd)"
      "cage"
    ];
    suse = [
      "glibc = 2.42"
      "libxkbcommon.so.0()(64bit)"
      "libinput.so.10()(64bit)"
      "libseat.so.1()(64bit)"
      "libudev.so.1()(64bit)"
      "libpam.so.0()(64bit)"
      "libX11-data"
      "/bin/sh"
      "greetd"
      "greetd-agreety"
      "user(greeter)"
      "group(greeter)"
      "cage"
    ];
    arch = [
      "glibc=2.44"
      "libgcc"
      "libinput"
      "libxkbcommon"
      "pixman"
      "seatd"
      "sh"
      "systemd-libs"
      "pam"
      "libx11"
      "greetd"
      "greetd-agreety"
      "cage"
    ];
  };
  system =
    format:
    builtins.toFile "system.json" (
      builtins.toJSON {
        name = "everything-else";
        inherit arch;
        version = "1";
        release = "1";
        maintainer = "nobody <nobody@localhost>";
        description = "What the packages ask for";
        provides = provided.${format};
      }
    );
  # A lock from before these, with other PAM rules.
  older = builtins.toFile "older.json" (
    builtins.toJSON {
      name = "scootlock";
      inherit arch;
      version = "0.0.1";
      release = "1";
      maintainer = "nobody <nobody@localhost>";
      description = "An older scootlock";
      contents = [
        {
          dst = "/etc/pam.d/scootlock";
          src = "${builtins.toFile "older.pam" "# the rules of before\n"}";
          type = "config|noreplace";
        }
      ];
    }
  );
  tools = lib.makeBinPath [
    bash
    coreutils
    diffutils
    dpkg
    findutils
    gawk
    gnugrep
    gnused
    gnutar
    gzip
    pacman
    rpm
    xz
    zstd
  ];
  inside = writeShellScript "inside" ''
    set -euo pipefail
    format=$1 packager=$2 bad=0 ran=0
    trap 'echo "WRONG: $format: stopped at line $LINENO"' ERR
    wrong() { bad=$((bad + 1)); echo "WRONG: $format: $*"; }
    # NAME COMMAND...: it must succeed.
    want() {
      local name=$1; shift; ran=$((ran + 1))
      "$@" >/tmp/said 2>&1 || { wrong "$name"; tail -20 /tmp/said | sed 's/^/    /'; }
    }
    seven="scoot scootbg scootbar scootlaunch scootnotify scoot-globalshortcuts-portal scootgreet"
    case $format in
      deb)
        end=.deb
        add() { dpkg --install "$@"; }
        remove() { dpkg --purge "$@"; }
        # What "apt remove" does: the settings and what was gathered stay.
        take_off() { dpkg --remove "$@"; }
        # Without a person to ask, dpkg wants to know what to do with a file that both changed.
        renew() { dpkg --force-confold --install "$@"; }
        version() { dpkg-query -W -f '${"$"}{Version}' "$1"; }
        files() { dpkg-query -L "$1"; }
        intact() { [ -z "$(dpkg --verify "$1")" ]; }
        name() { dpkg-deb -f "$1" Package; } ;;
      rpm | suse)
        end=.rpm
        rpm() { command rpm --dbpath /var/lib/rpm --define '_pkgverify_level none' "$@"; }
        add() { rpm --upgrade --oldpackage "$@" && folders; }
        remove() { rpm --erase "$@"; }
        take_off() { remove "$@"; }
        renew() { add "$@"; }
        version() { rpm -q --qf '%{VERSION}-%{RELEASE}' "$1"; }
        files() { rpm -ql "$1"; }
        # Who owns the greeter's folder is not to be seen here: this root has one user.
        intact() { [ -z "$(rpm -V --nouser --nogroup --nomtime "$1" | grep -v ' /var/lib/scootgreet$')" ]; }
        name() { rpm -qp --qf '%{NAME}' "$1"; } ;;
      arch)
        end=.pkg.tar.zst
        pacman() { command pacman --config /etc/pacman.conf --noconfirm "$@"; }
        add() { pacman -U "$@" && folders; }
        remove() { pacman -R "$@"; }
        take_off() { remove "$@"; }
        renew() { add "$@"; }
        version() { pacman -Q "$1" | cut -d' ' -f2; }
        files() { pacman -Qlq "$1" | sed 's,/$,,'; }
        intact() { pacman -Qk "$1"; }
        name() { pacman -Qpq "$1"; } ;;
    esac
    # systemd's own hook of pacman and trigger on openSUSE: what is in tmpfiles.d is
    # made after each transaction. On Debian and Fedora the packages see to it.
    folders() {
      case $format in arch | suse) [ ! -f /usr/lib/tmpfiles.d/scootgreet.conf ] || systemd-tmpfiles --create scootgreet.conf ;; esac
    }
    # The packages of FOLDER for this system by these NAMES.
    from() {
      local folder=$1 f n; shift
      for f in "$folder"/*$end; do
        case $format-$f in rpm-*.suse.*) continue ;; suse-*.suse.*) ;; suse-*) continue ;; esac
        n=$(name "$f")
        case " $* " in *" $n "*) echo "$f" ;; esac
      done
    }
    # What lies in the root that no part of this test put there.
    ours() { find /usr /etc /var/lib/scootgreet ! -type d 2>/dev/null | sort || true; }
    # Files and folders by our name, in the whole root.
    named() { find / -xdev \( -path /nix -o -path /proc -o -path /dev -o -path /tmp -o -path /build \) -prune -o -iname '*scoot*' -print; }
    is_rust() { [[ $("/usr/bin/$1") == "$1 $2 in Rust" ]]; }
    is_blood() { cmp "/usr/bin/$1" "$BUILT/bin/$1"; }
    # rpm: what systemd was asked for the users' units since the last time.
    units() { # HOW OFTEN TO INSTALL EACH, AND TO REMOVE IT
      local n what
      [ "$packager" = rpm ] || return 0
      touch /tmp/units
      for n in scootbar scootnotify scoot-globalshortcuts-portal; do
        for what in "install $1" "remove $2"; do
          [ "$(grep -cx "''${what% *}-user-units $n.service" /tmp/units)" = "''${what#* }" ] || wrong "not ''${what#* } times ''${what% *} for $n.service: $(cat /tmp/units)"
        done
      done
      rm /tmp/units
    }
    # The settings of the one who runs this machine, and what the greeter remembers.
    mkdir -p /etc/greetd
    echo 'command = "/usr/bin/scootgreet-greeter"' >/etc/greetd/config.toml

    want "the system" add /system$end
    ours >/tmp/before

    # From Rust, with only the names that were there.
    [ "$(find /usr/bin -name 'scoot*' | wc -l)" = 0 ] || wrong "the root is not empty at first"
    want "the Rust packages" add $(from "$RUST/old" $seven)
    for n in $seven; do want "$n is Rust's at first" is_rust $n 0.0.1; done
    units 1 0
    [ -d /var/lib/scootgreet ] || wrong "the Rust packages made no /var/lib/scootgreet: this test would not see it go"
    for n in $seven; do files $n; done | sort -u >/tmp/rust-files
    new=$(from "$PACKAGES" $seven)
    [ "$(wc -w <<<"$new")" = 7 ] || wrong "not seven packages have the names of Rust's: $new"
    want "the upgrade" add $new
    units 0 0
    for n in $seven; do
      want "$n is Blood's after the upgrade" is_blood $n
      want "$n is whole after the upgrade" intact $n
      [ "$(find $(files $n) -maxdepth 0 -type f ! -perm 755 ! -perm 644 | wc -l)" = 0 ] || wrong "$n has a file of an odd mode"
      [ "$(version $n)" != 0.0.1-1 ] || wrong "$n is still of the old version"
    done
    for n in $seven; do files $n; done | sort -u >/tmp/blood-files
    # Nothing of the old packages lies about, and nothing that they gave is missing.
    while read -r f; do [ ! -f "$f" ] || wrong "$f of the Rust package is left, and nobody's"; done < <(comm -23 /tmp/rust-files /tmp/blood-files)
    lost=$(comm -23 /tmp/rust-files /tmp/blood-files | grep -vxF -e /var/lib/scootgreet -e /. || true)
    [ -z "$lost" ] || wrong "the Rust packages have what these have not: $lost"
    [ -d /var/lib/scootgreet ] || wrong "the upgrade took /var/lib/scootgreet away"
    grep -q scootgreet-greeter /etc/greetd/config.toml || wrong "greetd's settings were touched"

    # The rest beside them, and what the greeter remembers stays.
    echo alice >/var/lib/scootgreet/last
    want "the lock and the look tool" add $(from "$PACKAGES" scootlock scoot-look)
    want "scootlock is Blood's" is_blood scootlock

    # A release in Rust again takes their place in the same way.
    rm -f /tmp/units
    want "back to Rust" add $(from "$RUST/new" $seven)
    units 0 0
    for n in $seven; do want "$n is Rust's again" is_rust $n 99.0.0; want "$n is whole again" intact $n; done
    grep -q alice /var/lib/scootgreet/last || wrong "what the greeter remembers is gone"
    rm -f /var/lib/scootgreet/last
    want "Rust is removed" remove $seven scootlock scoot-look
    # Rust's package for Arch has no word for its removal, so pacman leaves the
    # folder that systemd made for it. It is empty, and all that is left.
    if [ $format = arch ]; then want "the greeter's folder is empty" rmdir /var/lib/scootgreet; fi
    [ -z "$(named)" ] || wrong "left behind by Rust's: $(named)"
    ours >/tmp/after; cmp -s /tmp/before /tmp/after || wrong "left behind: $(comm -13 /tmp/before /tmp/after | tr '\n' ' ')"

    # Whoever wrote in the lock's PAM rules keeps that, also when a new version brings others.
    want "an older lock" add /older$end
    echo '# mine' >>/etc/pam.d/scootlock
    want "the lock's upgrade" renew $(from "$PACKAGES" scootlock)
    want "scootlock is Blood's after its upgrade" is_blood scootlock
    grep -q mine /etc/pam.d/scootlock || wrong "the lock's PAM rules were written over"
    want "the lock is removed" remove scootlock
    # The rules of the new version and those of the user, which rpm and pacman lay beside them.
    rm -f /etc/pam.d/scootlock.{rpmnew,rpmsave,pacnew,pacsave}

    # Into an empty system, and out of it.
    rm -f /tmp/units
    want "a first installation" add $(from "$PACKAGES" $seven scootlock scoot-look)
    units 1 0

    # What the greeter remembers outlives its package, unless it is purged.
    echo alice >/var/lib/scootgreet/last
    want "the greeter is taken off" take_off scootgreet
    [ ! -e /usr/bin/scootgreet ] || wrong "the greeter is still there"
    grep -q alice /var/lib/scootgreet/last || wrong "what the greeter remembers went with its package"
    want "the greeter again" add $(from "$PACKAGES" scootgreet)
    grep -q alice /var/lib/scootgreet/last || wrong "what the greeter remembers is gone when it comes again"
    rm -f /var/lib/scootgreet/last /tmp/units
    want "the packages are removed" remove $seven scootlock scoot-look
    units 0 1
    ours >/tmp/after; cmp -s /tmp/before /tmp/after || wrong "left behind: $(comm -13 /tmp/before /tmp/after | tr '\n' ' ')"
    [ -z "$(named)" ] || wrong "left behind: $(named)"
    echo "$format: $ran steps, $bad wrong"
    [ $bad = 0 ]
  '';
in
runCommand "scoot-blood-upgrade-${arch}"
  {
    nativeBuildInputs = [
      bubblewrap
      nfpm
    ];
    BUILT = built;
    PACKAGES = packages;
    RUST = rust;
  }
  ''
    try() { # FORMAT PACKAGER END SETTINGS
      local root=$PWD/$1
      mkdir -p $root/{usr/bin,etc,tmp,proc,dev,nix/store,var/lib/{dpkg/{info,updates,triggers},rpm,pacman},var/log,var/cache}
      ln -s usr/bin $root/bin
      ln -s ${bash}/bin/bash $root/usr/bin/sh
      # The programs that the packages' scripts start.
      ln -s ${coreutils}/bin/rmdir $root/usr/bin/rmdir
      printf '#!/bin/sh\n[ "$1 $2" = "--create scootgreet.conf" ] || exit 1\n${coreutils}/bin/mkdir -p /var/lib/scootgreet\n' >$root/usr/bin/systemd-tmpfiles
      chmod +x $root/usr/bin/systemd-tmpfiles
      if [ $2 = rpm ]; then
        mkdir -p $root/usr/lib/systemd
        printf '#!/bin/sh\necho "$*" >>/tmp/units\n' >$root/usr/lib/systemd/systemd-update-helper
        chmod +x $root/usr/lib/systemd/systemd-update-helper
      fi
      touch $root/var/lib/dpkg/{status,available}
      echo 'root:x:0:0:root:/:/bin/sh' >$root/etc/passwd
      echo 'root:x:0:' >$root/etc/group
      printf '[options]\nArchitecture = auto ${
        {
          arm64 = "aarch64";
          amd64 = "x86_64";
        }
        .${arch}
      }\nSigLevel = Never\nLocalFileSigLevel = Never\nDisableSandbox\n' >$root/etc/pacman.conf
      nfpm package --config $4 --packager $2 --target $root/system$3 >/dev/null
      nfpm package --config ${older} --packager $2 --target $root/older$3 >/dev/null
      bwrap --unshare-user --unshare-pid --uid 0 --gid 0 --cap-add ALL --bind $root / --ro-bind /nix/store /nix/store --proc /proc --dev /dev \
        --clearenv --setenv PATH ${tools}:/usr/bin --setenv HOME / --setenv LC_ALL C \
        --setenv BUILT $BUILT --setenv PACKAGES $PACKAGES --setenv RUST $RUST \
        ${inside} $1 $2
    }
    failed=
    try deb deb .deb ${system "deb"} || failed=1
    try rpm rpm .rpm ${system "rpm"} || failed=1
    try suse rpm .rpm ${system "suse"} || failed=1
    try arch archlinux .pkg.tar.zst ${system "arch"} || failed=1
    [ -z "$failed" ]
    touch $out
  ''
