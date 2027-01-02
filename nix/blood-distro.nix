# The programs in Blood as packages for Debian and Ubuntu, Fedora, openSUSE and
# Arch, under the names of the Rust ones in packaging/, which they upgrade
# (docs/DISTRO.md). One build for each architecture, linked against Debian 12
# (./blood-portable-cc.nix), goes into all of them; nfpm writes them, so no
# container and no other system is needed, and either architecture can build both.
#
# What a program takes from the system is said once, below, and held against the
# programs themselves: a library that one is linked to or opens, and that its
# package does not bring, ends the build. So does one that it no longer uses.
{
  lib,
  stdenv,
  stdenvNoCC,
  callPackage,
  # The compiler: blood-nix's package, and its library (flake.nix).
  blood,
  bloodLib,
  binutils-unwrapped,
  file,
  libxkbcommon,
  llvmPackages,
  nfpm,
  runCommand,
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
  apps = callPackage ./blood-apps.nix {
    inherit blood bloodLib;
    version = full;
  };
  inherit (apps) programs;
  resources = ../resources;
  packaging = ../packaging;

  # What a program links to, opens or starts, and who has it. `so` are the
  # names it is found by, `run` the program that is started. openSUSE's
  # libraries are asked for by those names, as rpm itself would write it down.
  from = {
    xkbcommon = {
      so = [ "libxkbcommon.so.0" ];
      deb = "libxkbcommon0";
      rpm = "libxkbcommon";
      suse = "libxkbcommon.so.0()(64bit)";
      arch = "libxkbcommon";
    };
    pam = {
      so = [ "libpam.so.0" ];
      deb = "libpam0g";
      rpm = "pam-libs";
      suse = "libpam.so.0()(64bit)";
      arch = "pam";
    };
    input = {
      so = [ "libinput.so.10" ];
      deb = "libinput10";
      rpm = "libinput";
      suse = "libinput.so.10()(64bit)";
      arch = "libinput";
    };
    seat = {
      so = [ "libseat.so.1" ];
      deb = "libseat1";
      rpm = "libseat";
      suse = "libseat.so.1()(64bit)";
      arch = "seatd";
    };
    udev = {
      so = [ "libudev.so.1" ];
      deb = "libudev1";
      rpm = "systemd-libs";
      suse = "libudev.so.1()(64bit)";
      arch = "systemd-libs";
    };
    gbm = {
      so = [ "libgbm.so.1" ];
      deb = "libgbm1";
      rpm = "mesa-libgbm";
      suse = "libgbm.so.1()(64bit)";
      arch = "mesa";
    };
    egl = {
      so = [ "libEGL.so.1" ];
      deb = "libegl1";
      rpm = "libglvnd-egl";
      suse = "libEGL.so.1()(64bit)";
      arch = "libglvnd";
    };
    gles = {
      so = [ "libGLESv2.so.2" ];
      deb = "libgles2";
      rpm = "libglvnd-gles";
      suse = "libGLESv2.so.2()(64bit)";
      arch = "libglvnd";
    };
    xwayland = {
      run = "Xwayland";
      deb = "xwayland";
      rpm = "xorg-x11-server-Xwayland";
      suse = "xwayland";
      arch = "xorg-xwayland";
    };
    curl = {
      run = "curl";
      deb = "curl";
      rpm = "curl";
      suse = "curl";
      arch = "curl";
    };
    foot = {
      run = "foot";
      deb = "foot";
      rpm = "foot";
      suse = "foot";
      arch = "foot";
    };
    dconf = {
      run = "dconf";
      deb = "dconf-cli";
      rpm = "dconf";
      suse = "dconf";
      arch = "dconf";
    };
    orca = {
      run = "orca";
      deb = "orca";
      rpm = "orca";
      suse = "orca";
      arch = "orca";
    };
    greetd = {
      deb = "greetd";
      rpm = "greetd";
      suse = "greetd";
      arch = "greetd";
    };
    agreety = {
      run = "agreety";
      deb = "greetd";
      rpm = "greetd";
      suse = "greetd-agreety";
      arch = "greetd-agreety";
    };
    cage = {
      run = "cage";
      deb = "cage";
      rpm = "cage";
      suse = "cage";
      arch = "cage";
    };
    # The table that says what a dead key and a letter make. Without it such a
    # password cannot be typed. libxkbcommon reads it and does not ask for it.
    compose = {
      deb = "libx11-data";
      rpm = "libX11-common";
      suse = "libX11-data";
      arch = "libx11";
    };
    # Its user service waits for the bus of the user's systemd.
    bus = {
      deb = "dbus-user-session";
      rpm = "dbus";
      suse = "dbus-1";
      arch = "dbus";
    };
    # Without one there is no text to draw.
    font = {
      deb = "fonts-dejavu-core";
      rpm = "dejavu-sans-fonts";
      suse = "dejavu-fonts";
      arch = "ttf-dejavu";
    };
    # Without one an emoji is a box, or a plain outline.
    emoji = {
      deb = "fonts-noto-color-emoji";
      rpm = "google-noto-color-emoji-fonts";
      suse = "google-noto-coloremoji-fonts";
      arch = "noto-fonts-emoji";
    };
  };
  # Another of these packages, started by its name.
  ours = name: {
    run = name;
    deb = name;
    rpm = name;
    suse = name;
    arch = name;
  };

  # Nix's own copies have 0444.
  text = dst: src: {
    inherit dst src;
    file_info.mode = 420; # 0644
  };
  program = dst: src: {
    inherit dst src;
    file_info.mode = 493; # 0755
  };
  unit = src: text "/usr/lib/systemd/user/${baseNameOf src}" src;
  readme =
    format: doc: name:
    lib.optional (format == "deb") (
      text "${doc}/README.Debian" "${packaging}/deb/README.Debian.${name}"
    );
  # rpm's %systemd_user_post and %systemd_user_preun, which the Rust packages
  # have: whether a user's session starts it is the system's preset to say, and
  # nobody's session goes on asking for it when it is gone.
  userUnit =
    name:
    let
      helper = "/usr/lib/systemd/systemd-update-helper";
    in
    rec {
      rpm = {
        postinstall = ''
          if [ "$1" -eq 1 ] && [ -x ${helper} ]; then
              ${helper} install-user-units ${name} || :
          fi
        '';
        preremove = ''
          if [ "$1" -eq 0 ] && [ -x ${helper} ]; then
              ${helper} remove-user-units ${name} || :
          fi
        '';
      };
      suse = rpm;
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
        # The settings window's.
        font
        (ours "scootlaunch")
        (ours "scootlock")
      ];
      likes = [ from.dconf ];
      # One version, always: scoot tells it which wallpaper to show.
      together = [ "scootbg" ];
      files =
        format: doc:
        [
          (program "/usr/bin/scoot-session" "${resources}/scoot-session")
          (text "/usr/share/wayland-sessions/scoot.desktop" "${packaging}/deb/scoot.desktop")
          (text "/usr/share/applications/scootsettings.desktop" "${resources}/scootsettings.desktop")
          (unit "${resources}/systemd/user/scoot-session.target")
          (unit "${resources}/systemd/user/scoot-shutdown.target")
          (text "/usr/lib/systemd/user/scoot.service" "made/scoot.service")
          (text "/usr/share/xdg-desktop-portal/scoot-portals.conf" "${resources}/scoot-portals.conf")
          (text "${doc}/config.toml.example" "made/config.toml.example")
        ]
        ++ readme format doc "scoot";
    };
    scootbar = {
      needs = [ from.xkbcommon ];
      wants = [
        from.font
        from.emoji
        (ours "scootnotify")
      ];
      files =
        format: doc:
        [
          (unit "${packaging}/deb/scootbar.service")
          # Its font package has another name in each.
          (text "${doc}/bar.toml.example"
            {
              deb = "${packaging}/deb/bar.toml.example";
              rpm = "${packaging}/rpm/bar.toml.example";
              suse = "${packaging}/rpm/bar.toml.example";
              arch = "${packaging}/arch/scootbar/bar.toml.example";
            }
            .${format}
          )
        ]
        ++ readme format doc "scootbar";
      scripts = userUnit "scootbar.service";
    };
    scootbg.wants = [ from.curl ];
    scootlaunch = {
      needs = [ from.xkbcommon ];
      wants = [
        from.compose
        from.font
        from.emoji
        from.foot
      ];
    };
    scootnotify = {
      needs = [ from.xkbcommon ];
      wants = [
        from.compose
        from.font
        from.emoji
        from.bus
      ];
      files = format: doc: [
        (unit "${packaging}/deb/scootnotify.service")
        (text "/usr/share/dbus-1/services/org.freedesktop.Notifications.service" "${packaging}/deb/org.freedesktop.Notifications.service")
        # Its font package has another name in each.
        (text "${doc}/notify.toml.example"
          {
            deb = "${packaging}/deb/notify.toml.example";
            rpm = "${packaging}/rpm/notify.toml.example";
            suse = "${packaging}/rpm/notify.toml.example";
            arch = "${packaging}/arch/scootnotify/notify.toml.example";
          }
          .${format}
        )
      ];
      scripts = userUnit "scootnotify.service";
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
      scripts = rec {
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
          # After an upgrade from Rust's, whose list of files has the folder: rpm
          # takes it away with the old package when it is empty.
          posttrans = "systemd-tmpfiles --create scootgreet.conf || :\n";
          postremove = "[ \"$1\" != 0 ] || rmdir /var/lib/scootgreet 2>/dev/null || :\n";
        };
        suse = rpm;
        arch.postremove = "rmdir /var/lib/scootgreet 2>/dev/null || :\n";
      };
    };
    scootlook = { };
    scootportal.wants = [ from.bus ];
    scootportal.scripts = userUnit "scoot-globalshortcuts-portal.service";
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
    suse = ''
      #%PAM-1.0
      # What scootlock asks: the passwords that open a login here.
      auth     include common-auth
      account  include common-account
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
      docs = "/usr/share/doc";
      licenses = "/usr/share/doc";
      greetd = "--agreety /usr/sbin/agreety --greeter-user _greetd --vt 7";
    };
    rpm = {
      packager = "rpm";
      glibc = floor: "glibc >= ${floor}";
      exactly = name: "${name} = ${full}-${revision}";
      docs = "/usr/share/doc";
      licenses = "/usr/share/licenses";
      greetd = "--agreety /usr/bin/agreety --greeter-user greetd --vt 1";
    };
    suse = {
      packager = "rpm";
      # Beside Fedora's, which has the same file name otherwise.
      release = "${revision}.suse";
      glibc = floor: "glibc >= ${floor}";
      exactly = name: "${name} = ${full}-${revision}.suse";
      docs = "/usr/share/doc/packages";
      licenses = "/usr/share/licenses";
      greetd = "--agreety /usr/bin/agreety --greeter-user greeter --vt next";
    };
    arch = {
      packager = "archlinux";
      glibc = floor: "glibc>=${floor}";
      exactly = name: "${name}=${full}";
      docs = "/usr/share/doc";
      licenses = "/usr/share/licenses";
      greetd = "--agreety /usr/bin/agreety --greeter-user greeter --vt 1";
    };
  };

  packagesFor =
    arch:
    let
      cc = callPackage ./blood-portable-cc.nix {
        inherit (apps.all) blood;
        inherit (apps) link;
        inherit arch;
      };
      built = binariesFor arch cc;
      config =
        name: format:
        let
          p = own.${name};
          f = formats.${format};
          package = programs.${name}.binary or name;
          isRpm = f.packager == "rpm";
          doc = "${f.docs}/${package}";
          licenses = "${f.licenses}/${package}";
          names = list: lib.unique (map (x: x.${format}) list);
          licenseType = lib.optionalAttrs isRpm { type = "license"; };
          scripts = lib.mapAttrs (kind: body: "${writeText "${package}-${kind}" body}") (
            p.scripts.${format} or { }
          );
          documents = lib.any (x: lib.hasPrefix doc x.dst) ((p.files or (_: _: [ ])) format doc);
        in
        writeText "${package}.${format}.json" (
          builtins.toJSON {
            name = package;
            inherit arch;
            platform = "linux";
            version = full;
            version_schema = "none";
            release = f.release or revision;
            maintainer = "Steve Yackey <steveyackey@gmail.com>";
            homepage = "https://github.com/scoot-sh/scoot";
            license = "MIT";
            section = "x11";
            priority = "optional";
            description = "${programs.${name}.description} (part of the scoot desktop)\nhttps://www.scoot.sh";
            disable_globbing = true;
            depends = [
              (f.glibc cc.glibc)
            ]
            ++ names (p.needs or [ ])
            ++ map (n: f.exactly n) (p.together or [ ]);
            recommends = names (p.wants or [ ]);
            suggests = names (p.likes or [ ]);
            rpm = {
              buildhost = "nix";
              summary = programs.${name}.description;
              # Whose user owns the folder that its script makes.
              requires.post = lib.optional (name == "scootgreet") "greetd";
              scripts = lib.filterAttrs (kind: _: kind == "posttrans") scripts;
            };
            archlinux.packager = "scoot-sh <packages@scoot.sh>";
            scripts = removeAttrs scripts [ "posttrans" ];
            contents =
              map (b: program "/usr/bin/${b.name}" "${built}/bin/${b.name}") (
                lib.filter (b: b.output == name) apps.binaries
              )
              ++ (p.files or (_: _: [ ])) format doc
              ++ [
                (text "${licenses}/NOTICE" "${apps.notices}/NOTICE" // licenseType)
                (text "${licenses}/THIRD-PARTY-LICENSES" "${apps.notices}/THIRD-PARTY-LICENSES" // licenseType)
              ]
              # rpm leaves a folder behind that no package says is its own.
              ++ lib.optionals isRpm (
                map (dst: {
                  inherit dst;
                  type = "dir";
                }) ([ licenses ] ++ lib.optional documents doc)
              )
              ++ (
                if format == "deb" then
                  [
                    (text "${doc}/copyright" "made/copyright")
                    (text "${doc}/changelog.Debian.gz" "made/${package}.changelog.gz")
                  ]
                else
                  [ (text "${licenses}/LICENSE" "${apps.notices}/LICENSE" // licenseType) ]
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
      passthru = {
        inherit built cc;
        inherit (apps) notices;
        # The Rust packages, to upgrade from and to go back to.
        rust = callPackage ./blood-rust-packages.nix { inherit arch; };
        tests.upgrade = callPackage ./blood-upgrade-check.nix {
          inherit arch built;
          packages = packagesFor arch;
          inherit (packagesFor arch) rust;
        };
      };
      buildCommand = ''
        mkdir -p made $out
        # What each package says it brings, against what its programs use.
        bad=0; wrong() { echo "WRONG: $*" >&2; bad=1; }
        PATH=$PATH:${llvmPackages.bintools-unwrapped}/bin \
          bash ${../bench/package/processor.sh} ${arch} ${built}/bin/* >&2 || bad=1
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
              --templates ${../resources/scootgreet} --session /usr/bin/scoot-session
          '') formats
        )}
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
              package = programs.${name}.binary or name;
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
    let
      # Each for itself, so that a change to one builds one.
      one =
        b:
        let
          compiling = apps.compiling b;
        in
        stdenv.mkDerivation (
          compiling
          // {
            name = "${b.name}-portable-${arch}-${full}";
            env = compiling.env // {
              BLOOD_CC = "${cc}/bin/clang";
              target = "--target=${cc.triple}";
            };
            buildPhase = apps.compile "--held" b;
            installPhase = "install -Dm755 -t $out/bin built/*";
            # Neither stripped nor given paths of Nix: what was linked is what ships.
            dontFixup = true;
            allowedReferences = [ ];
          }
        );
    in
    runCommand "scoot-blood-portable-${arch}-${full}" { allowedReferences = [ ]; } ''
      mkdir -p $out/bin
      cp ${lib.concatMapStringsSep " " (b: "${one b}/bin/${b.name}") apps.binaries} $out/bin/
    '';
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
