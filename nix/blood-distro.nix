# The programs in Blood as packages for Debian and Ubuntu, Fedora and Arch,
# beside the Rust ones in packaging/ (blood/DISTRO.md). One build for each
# architecture, linked against Debian 12 (./blood-portable-cc.nix), goes into all
# three formats; nfpm writes them, so no container and no other system is
# needed, and either architecture can build both.
#
# What a program takes from the system is said once, below, and held against the
# programs themselves: a library that one is linked to or opens, and that its
# package does not bring, ends the build. So does one that it no longer uses.
{
  lib,
  stdenv,
  stdenvNoCC,
  callPackage,
  fetchurl,
  binutils-unwrapped,
  file,
  libxkbcommon,
  nfpm,
  writeText,
  version,
  # For a build that is no release (docs/versioning.md): +git20261224.7717b29
  suffix ? "",
  revision ? "1",
  # Seconds since 1970, for the files in the packages and the changelog.
  date ? 315532800,
}:

assert lib.assertMsg (
  suffix == "" || builtins.match "\\+git[0-9]{8}\\.[0-9a-f]{7,40}" suffix != null
) "suffix ${suffix} is not +git<YYYYMMDD>.<commit>";

let
  full = version + suffix;
  # The table of programs and their build.
  apps = callPackage ./blood-apps.nix { version = full; };
  inherit (apps) programs;
  resources = ../resources;
  packaging = ../packaging;

  # What a program links to, opens or starts, and who has it. `so` are the
  # names it is found by, `run` the program that is started.
  from = {
    xkbcommon = {
      so = [ "libxkbcommon.so.0" ];
      deb = "libxkbcommon0";
      rpm = "libxkbcommon";
      arch = "libxkbcommon";
    };
    pam = {
      so = [ "libpam.so.0" ];
      deb = "libpam0g";
      rpm = "pam-libs";
      arch = "pam";
    };
    input = {
      so = [ "libinput.so.10" ];
      deb = "libinput10";
      rpm = "libinput";
      arch = "libinput";
    };
    seat = {
      so = [ "libseat.so.1" ];
      deb = "libseat1";
      rpm = "libseat";
      arch = "seatd";
    };
    udev = {
      so = [ "libudev.so.1" ];
      deb = "libudev1";
      rpm = "systemd-libs";
      arch = "systemd-libs";
    };
    gbm = {
      so = [ "libgbm.so.1" ];
      deb = "libgbm1";
      rpm = "mesa-libgbm";
      arch = "mesa";
    };
    egl = {
      so = [ "libEGL.so.1" ];
      deb = "libegl1";
      rpm = "libglvnd-egl";
      arch = "libglvnd";
    };
    gles = {
      so = [ "libGLESv2.so.2" ];
      deb = "libgles2";
      rpm = "libglvnd-gles";
      arch = "libglvnd";
    };
    xwayland = {
      run = "Xwayland";
      deb = "xwayland";
      rpm = "xorg-x11-server-Xwayland";
      arch = "xorg-xwayland";
    };
    curl = {
      run = "curl";
      deb = "curl";
      rpm = "curl";
      arch = "curl";
    };
    foot = {
      run = "foot";
      deb = "foot";
      rpm = "foot";
      arch = "foot";
    };
    dconf = {
      run = "dconf";
      deb = "dconf-cli";
      rpm = "dconf";
      arch = "dconf";
    };
    orca = {
      run = "orca";
      deb = "orca";
      rpm = "orca";
      arch = "orca";
    };
    greetd = {
      deb = "greetd";
      rpm = "greetd";
      arch = "greetd";
    };
    agreety = {
      run = "agreety";
      deb = "greetd";
      rpm = "greetd";
      arch = "greetd-agreety";
    };
    cage = {
      run = "cage";
      deb = "cage";
      rpm = "cage";
      arch = "cage";
    };
    # The table that says what a dead key and a letter make. Without it such a
    # password cannot be typed. libxkbcommon reads it and does not ask for it.
    compose = {
      deb = "libx11-data";
      rpm = "libX11-common";
      arch = "libx11";
    };
    # Its user service waits for the bus of the user's systemd.
    bus = {
      deb = "dbus-user-session";
      rpm = "dbus";
      arch = "dbus";
    };
    # Without one there is no text to draw.
    font = {
      deb = "fonts-dejavu-core";
      rpm = "dejavu-sans-fonts";
      arch = "ttf-dejavu";
    };
  };
  # Another of these packages, started by its name.
  ours = name: {
    run = name;
    deb = "${name}-blood";
    rpm = "${name}-blood";
    arch = "${name}-blood";
  };

  text = dst: src: { inherit dst src; };
  program = dst: src: {
    inherit dst src;
    file_info.mode = 493; # 0755
  };
  unit = src: text "/usr/lib/systemd/user/${baseNameOf src}" src;
  # Files that name the font package differ between the distributions.
  arched = name: file: {
    deb = packaging + "/deb/${file}";
    rpm = packaging + "/rpm/${file}";
    arch = packaging + "/arch/${name}/${file}";
  };

  # needs: it does not do its work without. wants: installed along unless the
  # user says no (on Arch, which has no such thing, named to them). likes: named.
  # files and scripts: by format, with the folder for documents.
  own = {
    scoot = {
      needs = with from; [
        xkbcommon
        input
        seat
        udev
      ];
      wants = with from; [
        gbm
        egl
        gles
        xwayland
        compose
        foot
        (ours "scootlaunch")
        (ours "scootlock")
      ];
      likes = [ from.dconf ];
      # One version, always: scoot tells it which wallpaper to show.
      together = [ "scootbg" ];
      files = _: doc: [
        (program "/usr/bin/scoot-session" "${resources}/scoot-session")
        (text "/usr/share/wayland-sessions/scoot.desktop" "${packaging}/deb/scoot.desktop")
        (unit "${resources}/systemd/user/scoot-session.target")
        (unit "${resources}/systemd/user/scoot-shutdown.target")
        (text "/usr/lib/systemd/user/scoot.service" "made/scoot.service")
        (text "/usr/share/xdg-desktop-portal/scoot-portals.conf" "${resources}/scoot-portals.conf")
        (text "${doc}/config.toml.example" "made/config.toml.example")
      ];
    };
    scootbar = {
      needs = [ from.xkbcommon ];
      wants = [
        from.font
        (ours "scootnotify")
      ];
      files = format: doc: [
        (unit "${packaging}/deb/scootbar.service")
        (text "${doc}/bar.toml.example" "${(arched "scootbar" "bar.toml.example").${format}}")
      ];
    };
    scootbg.wants = [ from.curl ];
    scootlaunch = {
      needs = [ from.xkbcommon ];
      wants = [
        from.compose
        from.font
        from.foot
      ];
    };
    scootnotify = {
      needs = [ from.xkbcommon ];
      wants = [
        from.compose
        from.font
        from.bus
      ];
      files = format: doc: [
        (unit "${packaging}/deb/scootnotify.service")
        (text "/usr/share/dbus-1/services/org.freedesktop.Notifications.service" "${packaging}/deb/org.freedesktop.Notifications.service")
        (text "${doc}/notify.toml.example" "${(arched "scootnotify" "notify.toml.example").${format}}")
      ];
    };
    scootlock = {
      needs = [
        from.xkbcommon
        from.compose
        from.pam
      ];
      wants = [ from.font ];
      likes = [ from.orca ];
      # Without a file of its name PAM refuses every password.
      files = format: _: [
        {
          dst = "/etc/pam.d/scootlock";
          src = "${writeText "scootlock.pam" pamFile.${format}}";
          type = "config|noreplace";
        }
      ];
    };
    scootgreet = {
      needs = with from; [
        xkbcommon
        compose
        greetd
        agreety
        cage
      ];
      wants = [
        from.font
        (ours "scoot")
      ];
      likes = [ from.orca ];
      files = format: doc: [
        (program "/usr/bin/scootgreet-greeter" "made/greet-${format}/scootgreet-greeter")
        (program "/usr/bin/scootgreet-fallback" "made/greet-${format}/scootgreet-fallback")
        (text "/usr/lib/tmpfiles.d/scootgreet.conf" "made/greet-${format}/scootgreet.conf")
        (text "${doc}/greetd-config.toml.example" "made/greet-${format}/greetd-config.toml.example")
      ];
      # /var/lib/scootgreet now, not at the next start; pacman makes it by itself.
      # It goes as with the Rust packages: on purge, or when it is empty.
      scripts = {
        deb = {
          postinstall = ''
            #!/bin/sh
            set -e
            if [ "$1" = configure ] && command -v systemd-tmpfiles >/dev/null 2>&1; then
                systemd-tmpfiles --create scootgreet.conf || true
            fi
          '';
          postremove = ''
            #!/bin/sh
            set -e
            if [ "$1" = purge ]; then rm -rf /var/lib/scootgreet; fi
          '';
        };
        rpm = {
          postinstall = "systemd-tmpfiles --create scootgreet.conf || :\n";
          postremove = "[ \"$1\" != 0 ] || rmdir /var/lib/scootgreet 2>/dev/null || :\n";
        };
        arch.postremove = "rmdir /var/lib/scootgreet 2>/dev/null || :\n";
      };
    };
    scootlook = { };
    scootportal.wants = [ from.bus ];
    scootportal.files = _: _: [
      (unit "${packaging}/deb/scoot-globalshortcuts-portal.service")
      (text "/usr/share/dbus-1/services/org.freedesktop.impl.portal.desktop.scoot.service" "${packaging}/deb/org.freedesktop.impl.portal.desktop.scoot.service")
      (text "/usr/share/xdg-desktop-portal/portals/scoot.portal" "${packaging}/deb/scoot-globalshortcuts-portal.portal")
    ];
  };

  # Each distribution's own login rules.
  pamFile = {
    deb = ''
      # What scootlock asks: the passwords that open a login here.
      @include common-auth
      @include common-account
    '';
    rpm = ''
      #%PAM-1.0
      # What scootlock asks: the passwords that open a login here.
      auth     include system-auth
      account  include system-auth
    '';
    arch = ''
      #%PAM-1.0
      # What scootlock asks: the passwords that open a login here.
      auth     include system-auth
      account  include system-auth
    '';
  };

  # How a format says things, and greetd's user, console and text login there.
  formats = {
    deb = {
      packager = "deb";
      glibc = floor: "libc6 (>= ${floor})";
      exactly = name: "${name} (= ${full}-${revision})";
      licenses = name: "/usr/share/doc/${name}";
      greetd = "--agreety /usr/sbin/agreety --greeter-user _greetd --vt 7";
    };
    rpm = {
      packager = "rpm";
      glibc = floor: "glibc >= ${floor}";
      exactly = name: "${name} = ${full}-${revision}";
      licenses = name: "/usr/share/licenses/${name}";
      greetd = "--agreety /usr/bin/agreety --greeter-user greetd --vt 1";
    };
    arch = {
      packager = "archlinux";
      glibc = floor: "glibc>=${floor}";
      exactly = name: "${name}=${full}";
      licenses = name: "/usr/share/licenses/${name}";
      greetd = "--agreety /usr/bin/agreety --greeter-user greeter --vt 1";
    };
  };

  blood =
    version: name: hash:
    fetchurl {
      url = "https://raw.githubusercontent.com/anomalyco/blood/v${version}/${name}";
      inherit hash;
    };
  # What is compiled into every program beside our own code: Blood's runtime,
  # its standard library and packages, and what those took from others.
  licenses =
    assert lib.assertMsg (
      apps.all.blood.version == "0.0.22"
    ) "nix/blood-distro.nix has the licenses of Blood 0.0.22: take those of ${apps.all.blood.version}";
    [
      (blood "0.0.22" "LICENSE" "sha256-sf5pr+L2/giE78iTbatpu986MZs4KKll7hME+9amACE=")
      (blood "0.0.22" "THIRD-PARTY-NOTICES.md" "sha256-wQNP+sTGwam8EfL6Px3eicxqt/+1FgFOEleRnkyRYmY=")
      (blood "0.0.22" "UNICODE-LICENSE.txt" "sha256-56k7AJVlz85VkZo4FDesTbiD6dohJvoouR0ScyvFPZY=")
    ];

  packagesFor =
    arch:
    let
      cc = callPackage ./blood-portable-cc.nix {
        inherit (apps.all) blood;
        inherit (apps) orderFlags;
        inherit arch;
      };
      built = binariesFor arch cc;
      config =
        name: format:
        let
          p = own.${name};
          f = formats.${format};
          binary = programs.${name}.binary or name;
          package = "${binary}-blood";
          doc = "/usr/share/doc/${package}";
          names = list: lib.unique (map (x: x.${format}) list);
          licenseType = lib.optionalAttrs (format == "rpm") { type = "license"; };
          scripts = p.scripts.${format} or { };
          documents = lib.any (x: lib.hasPrefix doc x.dst) ((p.files or (_: _: [ ])) format doc);
        in
        writeText "${package}.${format}.json" (
          builtins.toJSON {
            name = package;
            inherit arch;
            platform = "linux";
            version = full;
            version_schema = "none";
            release = revision;
            maintainer = "Steve Yackey <steveyackey@gmail.com>";
            homepage = "https://github.com/scoot-sh/scoot";
            license = "MIT";
            section = "x11";
            priority = "optional";
            description = "${programs.${name}.description} (scoot, written in Blood)\nThe same commands, settings and files as the package ${binary}, whose place it takes.";
            disable_globbing = true;
            # The Rust package has the same files.
            conflicts = [ binary ];
            provides = [ (f.exactly binary) ];
            depends = [
              (f.glibc cc.glibc)
            ]
            ++ names (p.needs or [ ])
            ++ map (n: f.exactly "${n}-blood") (p.together or [ ]);
            recommends = names (p.wants or [ ]);
            suggests = names (p.likes or [ ]);
            rpm = {
              buildhost = "nix";
              summary = "${programs.${name}.description}, written in Blood";
              requires.post = lib.optional (scripts ? postinstall) "greetd";
            };
            archlinux.packager = "scoot-sh <packages@scoot.sh>";
            scripts = lib.mapAttrs (kind: body: "${writeText "${package}-${kind}" body}") scripts;
            contents =
              map (b: program "/usr/bin/${b.name}" "${built}/bin/${b.name}") (
                lib.filter (b: b.output == name) apps.binaries
              )
              ++ (p.files or (_: _: [ ])) format doc
              ++ [
                (text "${f.licenses package}/NOTICE" "${../NOTICE}" // licenseType)
                (text "${f.licenses package}/THIRD-PARTY-LICENSES" "made/THIRD-PARTY-LICENSES" // licenseType)
              ]
              # rpm leaves a folder behind that no package says is its own.
              ++ lib.optionals (format == "rpm") (
                map (dst: {
                  inherit dst;
                  type = "dir";
                }) ([ (f.licenses package) ] ++ lib.optional documents doc)
              )
              ++ (
                if format == "deb" then
                  [
                    (text "${doc}/copyright" "made/copyright")
                    (text "${doc}/changelog.Debian.gz" "made/${package}.changelog.gz")
                  ]
                else
                  [ (text "${f.licenses package}/LICENSE" "${../LICENSE}" // licenseType) ]
              );
          }
        );
    in
    stdenvNoCC.mkDerivation {
      name = "scoot-blood-distro-${arch}-${full}";
      nativeBuildInputs = [
        nfpm
        binutils-unwrapped
        file
      ];
      SOURCE_DATE_EPOCH = toString date;
      passthru = { inherit built cc; };
      buildCommand = ''
        mkdir -p made $out
        # What each package says it brings, against what its programs use.
        bad=0; wrong() { echo "WRONG: $*" >&2; bad=1; }
        holds() { # PACKAGE PROGRAM LIBRARIES
          local binary=${built}/bin/$2 has newest
          grep -qaE '/nix/store/[a-z0-9]{32}-' "$binary" && wrong "$2 names a path in /nix"
          [[ $(file -b "$binary") == *'interpreter ${cc.loader},'* ]] || wrong "$2 is not started by ${cc.loader}"
          newest=$(readelf -VW "$binary" | grep -o 'GLIBC_[0-9.]*' | sort -Vu | tail -1)
          [ "$(printf '%s\n' "$newest" GLIBC_${cc.glibc} | sort -V | tail -1)" = GLIBC_${cc.glibc} ] || wrong "$2 asks for $newest"
          has=$({ readelf -dW "$binary" | sed -n 's/.*(NEEDED).*\[\(.*\)\]/\1/p'
            grep -aoE 'lib[A-Za-z0-9_+-]+\.so\.[0-9]+' "$binary"; } | sort -u | grep -vxE 'lib(c|m|dl|pthread|rt)\.so\.[0-9]|ld-linux.*' || true)
          used="$used $has"
          for so in $has; do case " $3 " in *" $so "*) ;; *) wrong "$1: $2 uses $so, which the package does not bring" ;; esac; done
        }
        used_by() { for so in $2; do case " $(echo $used) " in *" $so "*) ;; *) wrong "$1 brings $so, which it does not use" ;; esac; done; }
        composes() { # PACKAGE yes|no PROGRAMS...
          local package=$1 brings=$2 reads=no program; shift 2
          for program in "$@"; do
            if [[ $(readelf --dyn-syms -W "$program") == *xkb_compose_table_new_from_locale* ]]; then reads=yes; fi
          done
          [ $reads = $brings ] || wrong "$package reads the table of dead keys: $reads, brings it: $brings"
        }
        starts() { # PACKAGE NAME FILES...
          local package=$1 name=$2; shift 2
          grep -qaF -- "$name" "$@" || wrong "$package brings $name, which it does not start"
        }

        sed 's|@SCOOT_BIN@|/usr/bin/scoot|g' ${resources}/systemd/user/scoot.service >made/scoot.service
        # The same text for every architecture, from the one that runs here.
        ${stdenv.cc.libc}/lib/${baseNameOf stdenv.cc.bintools.dynamicLinker} \
          --library-path ${
            lib.makeLibraryPath [
              libxkbcommon
              stdenv.cc.libc
            ]
          } \
          ${binariesHere}/bin/scoot --print-default-config >made/config.toml.example
        grep -q '^\[' made/config.toml.example
        ${lib.concatStrings (
          lib.mapAttrsToList (format: f: ''
            sh ${packaging}/scootgreet/fill-scripts --out made/greet-${format} ${f.greetd} \
              --templates ${../crates/scootgreet/scripts} --session /usr/bin/scoot-session
          '') formats
        )}
        {
          echo "The programs are compiled with Blood. Its runtime, its standard library and"
          echo "its packages are inside them, under these licenses."
          for text in ${toString licenses}; do printf '\n%s\n\n' "------------------------------------------------------------"; cat $text; done
        } >made/THIRD-PARTY-LICENSES
        {
          echo "Format: https://www.debian.org/doc/packaging-manuals/copyright-format/1.0/"
          echo "Upstream-Name: scoot"
          echo "Source: https://github.com/scoot-sh/scoot"
          echo
          echo "Files: *"
          sed -n 's/^Copyright (c) /Copyright: /p' ${../LICENSE}
          echo "License: MIT"
          sed -e 's/^/ /' -e 's/^ $/ ./' ${../LICENSE}
          echo " ."
          echo " What is compiled in beside it is in THIRD-PARTY-LICENSES and NOTICE."
        } >made/copyright

        ${lib.concatStrings (
          lib.mapAttrsToList (
            name: p:
            let
              package = "${programs.${name}.binary or name}-blood";
              all = (p.needs or [ ]) ++ (p.wants or [ ]) ++ (p.likes or [ ]);
              libraries = lib.concatMapStringsSep " " (x: toString (x.so or [ ])) all;
              mine = lib.filter (b: b.output == name) apps.binaries;
              places =
                map (b: "${built}/bin/${b.name}") mine ++ lib.optional (name == "scootgreet") "made/greet-deb/*";
            in
            ''
              used=
              ${lib.concatMapStrings (b: ''
                holds ${package} ${b.name} "${libraries}"
              '') mine}
              used_by ${package} "${libraries}"
              composes ${package} ${if lib.elem from.compose all then "yes" else "no"} ${
                lib.concatMapStringsSep " " (b: "${built}/bin/${b.name}") mine
              }
              ${lib.concatMapStrings (x: ''
                starts ${package} ${x.run} ${toString places}
              '') (lib.filter (x: x ? run) all)}
              printf '${package} (${full}-${revision}) stable; urgency=medium\n\n  * scoot ${full}: https://github.com/scoot-sh/scoot/releases\n\n -- Steve Yackey <steveyackey@gmail.com>  %s\n' \
                "$(LC_ALL=C date -u -d @$SOURCE_DATE_EPOCH '+%a, %d %b %Y %H:%M:%S +0000')" | gzip -9n >made/${package}.changelog.gz
              ${lib.concatStrings (
                lib.mapAttrsToList (format: f: ''
                  nfpm package --config ${config name format} --packager ${f.packager} --target $out/ >/dev/null
                '') formats
              )}
            ''
          ) own
        )}
        [ $bad = 0 ]
        ls -l $out
      '';
    };

  binariesFor =
    arch: cc:
    apps.all.overrideAttrs (old: {
      name = "scoot-blood-portable-${arch}-${full}";
      outputs = [ "out" ];
      env = old.env // {
        BLOOD_CC = "${cc}/bin/clang";
        target = "--target=${cc.triple}";
      };
      installPhase = "install -Dm755 -t $out/bin built/*";
      # Neither stripped nor given paths of Nix: what was linked is what ships.
      dontFixup = true;
      postFixup = "";
      disallowedReferences = [ ];
      allowedReferences = [ ];
    });
  here =
    {
      aarch64-linux = "arm64";
      x86_64-linux = "amd64";
    }
    .${stdenv.hostPlatform.system};
  binariesHere = (packagesFor here).built;
in
assert lib.assertMsg (
  lib.attrNames own == lib.attrNames programs
) "every program of nix/blood-apps.nix has its package here, and no other";
lib.genAttrs [ "arm64" "amd64" ] packagesFor
