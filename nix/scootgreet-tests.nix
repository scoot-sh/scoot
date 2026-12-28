# Checks for `programs.scootgreet` (nix/modules/scootgreet-nixos.nix) and
# the scoot profile's login screen (`programs.scoot.greeter`), wired into
# `nix flake check` as `checks.<system>.scootgreet-modules` (Linux only).
# Real NixOS evaluations (nixpkgs' own `eval-config.nix`, so greetd, the
# tmpfiles, `environment.etc` and the X keyboard options are the real
# ones), plus a build that runs the filled-in scripts against stand-ins.
#
# What this pins:
# - greetd's `default_session.command` is the greeter script's store path
#   exactly, with no `||`, `;` or `&&` (greetd `exec`s it through `sh -c`);
# - the greeter script runs the supervisor by absolute path with the
#   script's own pid as `--parent`, `||` an `exec` of the fallback; the
#   fallback runs agreety with the session command written in, which must
#   be absolute and non-empty (refused at eval otherwise);
# - both scripts are executable;
# - the wrapper logs the supervisor's status itself (missing binary 127,
#   a failure 1, an abort 134), and a log it cannot write holds nothing
#   up; a supervisor that succeeds starts no text login;
# - agreety runs again only after a failure, and two failures end in the
#   wait; when greetd does not restart (an autologin), the text login
#   loops instead, with no limit on wrong passwords, and ends only on a
#   login;
# - a hole left in a template (any `@name@`, digits and underscores too)
#   fails evaluation;
# - the scripts' environment: coreutils and the system's programs on
#   PATH, the console's XKB layout;
# - `/var/lib/scootgreet` by tmpfiles, the greeter's alone;
# - `/etc/scoot/greet.toml` holds only the settings that are set (unset
#   typed keys stay out; a wrong type fails evaluation);
# - `/etc/scoot/look/greet.toml` is a copied file (the screen does not
#   follow links), with `font` and the font's regular file as
#   `font-file` ahead of the look's keys (Inter's variable file for the
#   default looks' sans), the same file the bar's `mkFontFile` picks for
#   the same font, and parses as TOML;
# - polkit on, for the screen's power buttons;
# - the profile: `greeter.enable` alone runs scootgreet, the only login
#   screen (naming it in `greeter.daemon` changes nothing); the removed
#   `greeter.daemon = "regreet"` and `greeter.softwareRendering` fail
#   evaluation naming what to do; the text login and `fallback-session`
#   start the scoot session's `Exec`, and the greeter look, its sans and
#   its backdrop (or `greeter.background`) reach the screen;
# - screen readers: `services.orca.enable` beside the profile is all it
#   takes for the login screen's screen reader (bus, speech, Orca as its
#   command), and without it the system gets no Orca and no screen
#   reader.
{
  lib,
  pkgs,
  runCommand,
  python3,
  # The flake's NixOS modules: the scoot profile and scootgreet alone.
  nixosModule,
  scootgreetModule,
}:

let
  system = pkgs.stdenv.hostPlatform.system;
  evalOs =
    modules:
    import "${pkgs.path}/nixos/lib/eval-config.nix" {
      system = null;
      modules = [
        {
          nixpkgs.hostPlatform = system;
          # Only so that every assertion left is one of these modules'.
          fileSystems."/" = {
            device = "none";
            fsType = "tmpfs";
          };
          boot.loader.grub.enable = false;
        }
      ]
      ++ modules;
    };
  failing = e: map (a: a.message) (lib.filter (a: !a.assertion) e.config.assertions);
  refused = value: !(builtins.tryEval (builtins.deepSeq value true)).success;

  # A stand-in binary: these checks build the scripts, never scootgreet.
  fakeScootgreet = (pkgs.writeShellScriptBin "scootgreet" "exit 1").overrideAttrs (old: {
    meta = (old.meta or { }) // {
      mainProgram = "scootgreet";
    };
  });
  session = "/run/current-system/sw/bin/scoot-session";
  # cage and greetd are stand-ins too where the scripts are built (the
  # real ones are pinned in the profile's evaluations, never built).
  fakeCage = (pkgs.writeShellScriptBin "cage" "exit 1").overrideAttrs (old: {
    meta = (old.meta or { }) // {
      mainProgram = "cage";
    };
  });
  fakeGreetd =
    pkgs.runCommand "stand-in-greetd"
      {
        meta.mainProgram = "greetd";
      }
      ''
        mkdir -p $out/bin
        for program in greetd agreety; do
          printf '#!/bin/sh\nexit 1\n' > $out/bin/$program
          chmod +x $out/bin/$program
        done
      '';

  standalone =
    extra:
    evalOs [
      scootgreetModule
      {
        programs.scootgreet = {
          enable = true;
          package = fakeScootgreet;
          cagePackage = fakeCage;
          fallbackSession = session;
        };
        services.greetd.package = fakeGreetd;
      }
      extra
    ];
  plain = standalone { };
  german = standalone {
    services.xserver.xkb = {
      layout = "de";
      variant = "nodeadkeys";
    };
  };
  autologin = standalone {
    services.greetd.settings.initial_session = {
      command = session;
      user = "alice";
    };
  };
  hidden = standalone { programs.scootgreet.settings.user-list = false; };
  listed = standalone { programs.scootgreet.settings.user-list = true; };
  wrongType = standalone { programs.scootgreet.settings.user-list = "no"; };
  relative = standalone { programs.scootgreet.fallbackSession = lib.mkForce "scoot-session"; };
  empty = standalone { programs.scootgreet.fallbackSession = lib.mkForce ""; };
  nullPackage = standalone { programs.scootgreet.package = lib.mkForce null; };
  withRegreet = standalone { services.displayManager.regreet.enable = true; };
  noFontconfig = standalone { fonts.fontconfig.enable = false; };
  reading = standalone { programs.scootgreet.screenReader.enable = true; };
  # The same with nothing else turning speech on: NixOS's graphical
  # desktop bits (on beside greetd) and Orca's module each enable
  # speech-dispatcher, so only here is the screen reader's own line
  # what turns it on. The quiet twin shows speech is off otherwise.
  noDesktopBits = {
    services.graphical-desktop.enable = lib.mkForce false;
  };
  readingAlone = standalone (noDesktopBits // { programs.scootgreet.screenReader.enable = true; });
  quietAlone = standalone noDesktopBits;
  readingAtStart = standalone {
    programs.scootgreet.screenReader = {
      enable = true;
      start = true;
    };
  };
  withOrca = standalone { services.orca.enable = true; };
  off = evalOs [ scootgreetModule ];

  scriptsOf = e: e.config.programs.scootgreet.scripts;
  commandOf = e: e.config.services.greetd.settings.default_session.command;

  # The scoot profile through the flake's wrapper (its own scoot and
  # scootgreet builds, evaluated only).
  greeterUser = {
    users.users.alice.isNormalUser = true;
  };
  profile =
    cfg: extra:
    evalOs [
      nixosModule
      greeterUser
      { programs.scoot = cfg; }
      extra
    ];
  # `greeter.enable` alone: no greeter setting at all.
  viaProfile = profile {
    enable = true;
    greeter.enable = true;
  } { };
  # Naming scootgreet, as configs from before it was the only one do.
  scootgreetNamed = profile {
    enable = true;
    greeter.enable = true;
    greeter.daemon = "scootgreet";
  } { };
  # The removed ReGreet settings, with the greeter on and off: each fails
  # evaluation either way.
  regreetNamed = profile {
    enable = true;
    greeter.enable = true;
    greeter.daemon = "regreet";
  } { };
  regreetNamedGreeterOff = profile {
    enable = true;
    greeter.daemon = "regreet";
  } { };
  softwareRendering = profile {
    enable = true;
    greeter.enable = true;
    greeter.softwareRendering = "auto";
  } { };
  softwareRenderingGreeterOff = profile {
    enable = true;
    greeter.softwareRendering = "on";
  } { };
  # A screen reader for the desktop (`services.orca.enable`) beside the
  # profile, with nothing else: the full desktop, and the greeter alone.
  orcaDesktop = profile {
    enable = true;
    desktop.enable = true;
    greeter.enable = true;
  } { services.orca.enable = true; };
  orcaGreeter = profile {
    enable = true;
    greeter.enable = true;
  } { services.orca.enable = true; };
  # The same full desktop without one.
  plainDesktop = profile {
    enable = true;
    desktop.enable = true;
    greeter.enable = true;
  } { };
  viaDesktop = profile {
    enable = true;
    desktop.enable = true;
    look = "linen";
    greeter.enable = true;
  } { };
  viaDesktopNoTarget = profile {
    enable = true;
    desktop.enable = true;
    look = "linen";
    desktop.theme.targets.greeter.enable = false;
    greeter.enable = true;
  } { };
  bareCommand = profile {
    enable = true;
    session.command = "scoot-session --verbose";
    greeter.enable = true;
  } { };
  bareCommandOwnFallback =
    profile
      {
        enable = true;
        session.command = "scoot-session --verbose";
        greeter.enable = true;
      }
      {
        programs.scootgreet.fallbackSession = session;
      };
  scootExec = "${viaProfile.config.programs.scoot.package}/bin/scoot-session";

  greeterText = (scriptsOf plain).greeterText;
  fallbackText = (scriptsOf plain).fallbackText;
  # Without string context: `lib.hasInfix` matches with a regex, which
  # may not refer to a store path.
  has =
    needle: haystack:
    lib.hasInfix (builtins.unsafeDiscardStringContext needle) (
      builtins.unsafeDiscardStringContext haystack
    );

  greeterTemplate = builtins.readFile ../resources/scootgreet/scootgreet-greeter;
  withHole =
    hole:
    (generate {
      scootgreet = "/stand-in/scootgreet";
      cage = "/stand-in/cage";
      agreety = "/stand-in/agreety";
      inherit session;
      log = "/stand-in/fallback.log";
      greeterTemplate = greeterTemplate + "\n${hole}\n";
    }).greeterText;

  # The bar's font-file rule (nix/look-catalog.nix's `mkFontFile`) beside
  # the login screen's (nix/modules/scootgreet-nixos.nix), over fonts that
  # take each branch of it: a file named for the family, one with
  # "Regular" beside a variable one, a variable one alone (Inter, the
  # default looks' sans), and none. The two must pick the same file.
  catalogLib = import ./look-catalog.nix {
    inherit lib pkgs;
    scootLook = null;
    fallbackUiPackage = null;
    fallbackFont = "${pkgs.dejavu_fonts.minimal}/share/fonts/truetype/DejaVuSans.ttf";
  };
  fixtureFonts = pkgs.runCommand "fixture-fonts" { } ''
    mkdir -p $out/share/fonts/truetype
    cd $out/share/fonts/truetype
    for face in RegSans-Regular RegSans-Bold RegSansVariable VarSansVariable VarSans-Italic Plain_Sans "Plain Sans Bold"; do
      printf 'not a font' > "$face.ttf"
    done
  '';
  fontPin =
    family: package:
    "${
      catalogLib.mkFontFile {
        name = "pin-${family}";
        inherit family package;
      }
    } ${
      (standalone {
        programs.scootgreet.font = { inherit family package; };
      }).config.environment.etc."scoot/look/greet.toml".source
    }\n";
  fontPins =
    fontPin "Inter" pkgs.inter
    + fontPin "DejaVu Sans" pkgs.dejavu_fonts.minimal
    + fontPin "Reg Sans" fixtureFonts
    + fontPin "Var Sans" fixtureFonts
    + fontPin "Plain Sans" fixtureFonts;
  fontMiss = fontPin "No Such Sans" fixtureFonts;

  # The scoot profile with an explicit `greeter.background`.
  backdrop = pkgs.writeText "hills.png" "a picture";
  viaDesktopBackground = profile {
    enable = true;
    desktop.enable = true;
    look = "linen";
    greeter.enable = true;
    greeter.background = backdrop;
  } { };

  # Pictures the session's scootbg shows but the screen cannot decode
  # (it reads PNG and JPEG): a WebP, an animated WebP and a GIF, each the
  # profile's `greeter.background`.
  pictures = pkgs.runCommand "greeter-pictures" { nativeBuildInputs = [ pkgs.libwebp ]; } ''
    mkdir $out
    printf 'P6\n2 2\n255\n\377\000\000\000\377\000\000\000\377\377\377\377' > a.ppm
    printf 'P6\n2 2\n255\n\000\000\000\000\000\000\000\000\000\000\000\000' > b.ppm
    cwebp -quiet a.ppm -o $out/hills.webp
    img2webp -loop 0 a.ppm b.ppm -o $out/moving.webp
    printf 'GIF89a\001\000\001\000\200\000\000\000\000\000\377\377\377!\371\004\001\000\000\000\000,\000\000\000\000\001\000\001\000\000\002\002D\001\000;' > $out/dots.gif
  '';
  screenBackdrop =
    file:
    (profile {
      enable = true;
      desktop.enable = true;
      look = "linen";
      greeter.enable = true;
      greeter.background = "${pictures}/${file}";
    } { }).config.programs.scootgreet.settings.wallpaper.image or "";
  backdrops =
    map screenBackdrop [
      "hills.webp"
      "moving.webp"
      "dots.gif"
    ]
    ++ [ (screenGif.config.programs.scootgreet.settings.wallpaper.image or "") ];

  # The profile in each shipped look, for its backdrop.
  looked =
    look:
    profile {
      enable = true;
      desktop.enable = true;
      inherit look;
      greeter.enable = true;
    } { };
  # A declared look whose wallpaper is a GIF.
  gifLook = ./scootgreet-test-looks/greeter-gif;
  screenGif = profile {
    enable = true;
    desktop.enable = true;
    looks = [ gifLook ];
    look = "greeter-gif";
    greeter.enable = true;
  } { };
  # `greeter.background` as a string naming a file outside the store.
  outside =
    file:
    profile {
      enable = true;
      desktop.enable = true;
      greeter.enable = true;
      greeter.background = file;
    } { };

  checks = {
    "the command is the greeter script's store path and nothing more" =
      commandOf plain == "${(scriptsOf plain).greeter}"
      && !(has "||" (commandOf plain))
      && !(has ";" (commandOf plain))
      && !(has "&&" (commandOf plain))
      && lib.hasPrefix builtins.storeDir (commandOf plain);
    "the greeter script: the supervisor by absolute path, or an exec of the fallback" =
      has "\nscootgreet=${fakeScootgreet}/bin/scootgreet\n" greeterText
      && has "\ncage=${lib.getExe fakeCage}\n" greeterText
      && has "\nfallback=${(scriptsOf plain).fallback}\n" greeterText
      && has "\nlog=/var/lib/scootgreet/fallback.log\n" greeterText
      && has ''"$scootgreet" session --cage "$cage" --log "$log" --parent $$ && exit 0'' greeterText
      && has ''exec "$fallback"'' greeterText;
    "the fallback: agreety by absolute path with the session written in" =
      has "\nagreety=${fakeGreetd}/bin/agreety\n" fallbackText
      && has "\nsession=${session}\n" fallbackText;
    "cage and agreety default to nixpkgs' own" =
      off.config.programs.scootgreet.cagePackage == pkgs.cage
      && has "\ncage=${lib.getExe pkgs.cage}\n" (scriptsOf viaProfile).greeterText
      && has "\nagreety=${pkgs.greetd}/bin/agreety\n" (scriptsOf viaProfile).fallbackText;
    "a relative or empty session command fails evaluation" =
      refused (commandOf relative) && refused (commandOf empty);
    "the scripts carry PATH and the console's XKB layout" =
      has "PATH=${pkgs.coreutils}/bin:/run/wrappers/bin:/run/current-system/sw/bin${"$"}{PATH:+:$PATH}; export PATH" greeterText
      && has "XKB_DEFAULT_LAYOUT=us; export XKB_DEFAULT_LAYOUT" greeterText
      && !(has "XKB_DEFAULT_VARIANT" greeterText)
      && has "XKB_DEFAULT_LAYOUT=de; export XKB_DEFAULT_LAYOUT" (scriptsOf german).greeterText
      && has "XKB_DEFAULT_VARIANT=nodeadkeys; export XKB_DEFAULT_VARIANT" (scriptsOf german).greeterText;
    "the fallback exits for greetd to restart it, or loops when greetd does not" =
      plain.config.services.greetd.restart
      && has "Trying again in 10 seconds;" fallbackText
      && has "\nexit \"$status\"\n" fallbackText
      && !(has "while :; do" fallbackText)
      && !(has "--max-failures" fallbackText)
      && !autologin.config.services.greetd.restart
      && has "\nwhile :; do\n" (scriptsOf autologin).fallbackText
      && has "\"$agreety\" --max-failures 1000000000 \"$@\" && exit 0" (scriptsOf autologin).fallbackText
      && !(has "exit \"$status\"" (scriptsOf autologin).fallbackText);
    "a hole left in a template fails evaluation, whatever its name" =
      !(refused (withHole "# a comment may say @name@"))
      && refused (withHole "cage_args=@cage_args@")
      && refused (withHole "x2=@x2@")
      && refused (withHole "scale=@Scale@");
    "polkit is on, for the screen's power buttons" =
      plain.config.security.polkit.enable && !off.config.security.polkit.enable;
    "tmpfiles make /var/lib/scootgreet, the greeter's alone" =
      lib.filterAttrs (
        name: _:
        lib.elem name [
          "user"
          "group"
          "mode"
        ]
      ) plain.config.systemd.tmpfiles.settings."10-scootgreet"."/var/lib/scootgreet".d == {
        user = "greeter";
        group = "greeter";
        mode = "0700";
      };
    "greet.toml and the look are installed, the look as a copy" =
      plain.config.environment.etc."scoot/greet.toml".source != null
      && plain.config.environment.etc."scoot/look/greet.toml".mode == "0444";
    "the font's package is on the font path" =
      lib.elem pkgs.dejavu_fonts.minimal plain.config.fonts.packages;
    "greetd on, ReGreet off" =
      plain.config.services.greetd.enable && !plain.config.services.displayManager.regreet.enable;
    "a user-list that is not a bool fails evaluation" =
      refused
        wrongType.config.environment.etc."scoot/greet.toml".source;
    "a null package is refused by name" = lib.any (has "programs.scootgreet.package\nis null") (
      failing nullPackage
    );
    "ReGreet beside it is refused" =
      lib.any (has "conflicts with ReGreet") (failing withRegreet)
      && !(lib.any (has "greeter.daemon") (failing withRegreet));
    "fontconfig off warns" =
      lib.any (has "fonts.fontconfig.enable is off") noFontconfig.config.warnings
      && !(lib.any (has "fontconfig") plain.config.warnings);
    "the screen reader is off unless asked, and Orca for the desktop asks" =
      !plain.config.programs.scootgreet.screenReader.enable
      && !(plain.config.programs.scootgreet.settings ? screen-reader)
      && !plain.config.services.gnome.at-spi2-core.enable
      && withOrca.config.programs.scootgreet.screenReader.enable;
    "a screen reader turns on the accessibility bus and speech, and names Orca" =
      let
        reader = reading.config.programs.scootgreet.settings.screen-reader;
      in
      reading.config.services.gnome.at-spi2-core.enable
      && reading.config.services.speechd.enable
      && !reader.start
      && lib.last reader.command == lib.getExe pkgs.orca
      && lib.elem "XDG_DATA_HOME=/var/lib/scootgreet/screen-reader/data" reader.command
      && reading.config.systemd.tmpfiles.settings."10-scootgreet" ? "/var/lib/scootgreet/screen-reader"
      && readingAtStart.config.programs.scootgreet.settings.screen-reader.start;
    "the screen reader turns speech on itself, when nothing else does" =
      readingAlone.config.services.speechd.enable
      && readingAlone.config.services.gnome.at-spi2-core.enable
      && !quietAlone.config.services.speechd.enable
      && !quietAlone.config.services.gnome.at-spi2-core.enable;
    "enable = false manages nothing" =
      !off.config.services.greetd.enable
      && !(off.config.environment.etc ? "scoot/greet.toml")
      && !(off.config.systemd.tmpfiles.settings ? "10-scootgreet");

    "profile: greeter.enable alone runs scootgreet, and ReGreet is off" =
      viaProfile.config.programs.scoot.greeter.daemon == "scootgreet"
      && viaProfile.config.programs.scootgreet.enable
      && !viaProfile.config.services.displayManager.regreet.enable
      && commandOf viaProfile == "${(scriptsOf viaProfile).greeter}"
      && failing viaProfile == [ ];
    "profile: naming scootgreet is the default, byte for byte" =
      failing scootgreetNamed == [ ]
      && commandOf scootgreetNamed == commandOf viaProfile
      &&
        builtins.toJSON scootgreetNamed.config.programs.scootgreet.settings
        == builtins.toJSON viaProfile.config.programs.scootgreet.settings;
    "profile: greeter.daemon = \"regreet\" fails, naming scootgreet, with the greeter on or off" =
      lib.all
        (
          e:
          lib.any (
            message:
            has "programs.scoot.greeter.daemon = \"regreet\"" message
            && has "ReGreet was removed" message
            && has "scootgreet" message
            && has "services.orca.enable" message
          ) (failing e)
        )
        [
          regreetNamed
          regreetNamedGreeterOff
        ];
    "profile: greeter.softwareRendering fails, saying to delete it, with the greeter on or off" =
      lib.all
        (
          e:
          lib.any (
            message:
            has "programs.scoot.greeter.softwareRendering" message
            && has "no longer has any effect; please remove it" message
            && has "without a GPU" message
          ) (failing e)
        )
        [
          softwareRendering
          softwareRenderingGreeterOff
        ];
    "profile: services.orca.enable alone gives the login screen its screen reader" =
      lib.all
        (
          e:
          let
            reader = e.config.programs.scootgreet.settings.screen-reader or { command = [ ]; };
          in
          e.config.programs.scootgreet.screenReader.enable
          && e.config.services.gnome.at-spi2-core.enable
          && e.config.services.speechd.enable
          && reader.command != [ ]
          && lib.last reader.command == lib.getExe pkgs.orca
          && !reader.start
        )
        [
          orcaDesktop
          orcaGreeter
        ]
      && failing orcaGreeter == [ ];
    "profile: without Orca, no screen reader and no Orca anywhere in the system" =
      lib.all
        (
          e:
          !e.config.programs.scootgreet.screenReader.enable
          && !(e.config.programs.scootgreet.settings ? screen-reader)
          && !e.config.services.orca.enable
          && !(lib.any (p: (p.pname or "") == "orca") e.config.environment.systemPackages)
        )
        [
          viaProfile
          plainDesktop
        ];
    "profile: the text login and fallback-session start the scoot session" =
      viaProfile.config.programs.scootgreet.fallbackSession == scootExec
      && viaProfile.config.programs.scootgreet.settings.fallback-session == scootExec
      && has "\nsession=${scootExec}\n" (scriptsOf viaProfile).fallbackText;
    "profile: the session entry is still installed" =
      viaProfile.config.programs.scoot.session.enable
      && viaProfile.config.services.displayManager.sessionPackages != [ ];
    "profile: the screen's processes still end with its session" =
      viaProfile.config.services.logind.settings.Login.KillOnlyUsers == [ "greeter" ];
    "profile: the flake's own scootgreet" =
      viaProfile.config.programs.scootgreet.package.pname or "" == "scootgreet";
    "profile: the greeter look and its sans reach the screen" =
      lib.hasSuffix "/greet.toml" (toString viaDesktop.config.programs.scootgreet.look)
      && has "scoot-look-linen-rendered" (toString viaDesktop.config.programs.scootgreet.look)
      &&
        viaDesktop.config.programs.scootgreet.font.package
        == viaDesktop.config.programs.scoot.desktop.theme.fonts.sansPackage
      && viaDesktop.config.programs.scootgreet.font.family != "";
    "profile: the default looks' sans is Inter, whose file the look takes" =
      viaDesktop.config.programs.scootgreet.font.package == pkgs.inter
      && viaDesktop.config.programs.scootgreet.font.family == "Inter";
    "profile: the look's backdrop is the screen's, as a PNG" =
      let
        image = viaDesktop.config.programs.scootgreet.settings.wallpaper.image or "";
      in
      lib.hasPrefix builtins.storeDir image
      && lib.hasSuffix ".png" image
      && has "scootgreet-backdrop-" image;
    "profile: greeter.background is the screen's backdrop" =
      viaDesktopBackground.config.programs.scootgreet.settings.wallpaper.image or "" == "${backdrop}";
    "profile: each shipped look's backdrop is the screen's, as a PNG" =
      lib.all
        (
          look:
          let
            image = (looked look).config.programs.scootgreet.settings.wallpaper.image or "";
          in
          lib.hasSuffix ".png" image && has "scootgreet-backdrop-${look}" image
        )
        [
          "afterglow"
          "linen"
        ];
    "profile: a GIF look wallpaper reaches the screen as a PNG" =
      let
        image = screenGif.config.programs.scootgreet.settings.wallpaper.image or "";
      in
      lib.hasSuffix ".png" image && has "scootgreet-backdrop-" image;
    "profile: a WebP background outside the store is refused by name" =
      lib.any (has "a WebP or GIF outside the Nix store") (failing (outside "/srv/wall.webp"));
    "profile: a PNG background outside the store passes as it is" =
      failing (outside "/srv/wall.png") == [ ]
      && (outside "/srv/wall.png").config.programs.scootgreet.settings.wallpaper.image == "/srv/wall.png";
    "profile: a WebP or GIF greeter.background reaches the screen as a PNG" = lib.all (
      image:
      lib.hasSuffix ".png" image
      && has "scootgreet-backdrop-" image
      && !(lib.hasPrefix "${pictures}/" image)
    ) backdrops;
    "profile: no look, no backdrop" =
      !(viaProfile.config.programs.scootgreet.settings ? wallpaper)
      && !(viaDesktopNoTarget.config.programs.scootgreet.settings ? wallpaper);
    "profile: theme.targets.greeter off keeps the look off the screen" =
      viaDesktopNoTarget.config.programs.scootgreet.look == null
      && viaDesktopNoTarget.config.programs.scootgreet.font.package == pkgs.dejavu_fonts.minimal;
    "profile: a session command without an absolute path is refused, unless the fallback is set" =
      lib.any (has "needs\nprograms.scoot.session.command to start with an absolute") (
        failing bareCommand
      )
      && !(lib.any (has "to start with an absolute") (failing bareCommandOwnFallback));
  };
  failed = lib.attrNames (lib.filterAttrs (_: ok: !ok) checks);

  # The scripts, filled in by the module's own generator, run against
  # stand-ins. Each stand-in records under $STUB_DIR. The log is
  # `/proc/self/cwd/...`: an absolute path that lands in the test's own
  # directory, wherever the build runs.
  generate = import ./lib/scootgreet-scripts.nix {
    inherit lib;
    inherit (pkgs) writeTextFile stdenv;
  };
  supervisor =
    name: body:
    pkgs.writeShellScript "stand-in-scootgreet-${name}" ''
      printf '%s\n' "$*" > "$STUB_DIR/supervisor.args"
      printf '%s\n' "$PPID" > "$STUB_DIR/supervisor.ppid"
      env > "$STUB_DIR/supervisor.env"
      ${body}
    '';
  agreety = pkgs.writeShellScript "stand-in-agreety" ''
    printf '%s\n' "$*" >> "$STUB_DIR/agreety.calls"
    printf '%s\n' "$(ulimit -S -c) $(ulimit -H -c)" > "$STUB_DIR/agreety.core"
    n=$(wc -l < "$STUB_DIR/agreety.calls")
    status=$(sed -n "${"$"}{n}p" "$STUB_DIR/agreety.plan")
    exit "${"$"}{status:-0}"
  '';
  sleepStub = pkgs.writeShellScriptBin "sleep" ''
    printf '%s\n' "$*" >> "$STUB_DIR/sleep.calls"
  '';
  scriptsWith =
    {
      body,
      log ? "/proc/self/cwd/fallback.log",
      restarts ? true,
    }:
    generate {
      scootgreet = "${supervisor (builtins.hashString "sha1" body) body}";
      cage = "/stand-in/cage";
      agreety = "${agreety}";
      inherit session log restarts;
      env.XKB_DEFAULT_LAYOUT = "de";
      path = "${pkgs.coreutils}/bin";
    };
  ok = scriptsWith { body = "exit 0"; };
  fails = scriptsWith { body = "exit 1"; };
  aborts = scriptsWith { body = "kill -ABRT $$"; };
  missing = generate {
    scootgreet = "/nonexistent/scootgreet";
    cage = "/stand-in/cage";
    agreety = "${agreety}";
    inherit session;
    log = "/proc/self/cwd/fallback.log";
  };
  unloggable = scriptsWith {
    body = "exit 1";
    log = "/proc/self/cwd/no-such-dir/fallback.log";
  };
  noRestart = scriptsWith {
    body = "exit 1";
    restarts = false;
  };
in
assert lib.assertMsg (failed == [ ]) "scootgreet module checks failed: ${builtins.toJSON failed}";
runCommand "scootgreet-modules"
  {
    nativeBuildInputs = [ python3 ];
    standaloneGreeter = (scriptsOf plain).greeter;
    standaloneFallback = (scriptsOf plain).fallback;
    settingsPlain = plain.config.environment.etc."scoot/greet.toml".source;
    settingsHidden = hidden.config.environment.etc."scoot/greet.toml".source;
    settingsListed = listed.config.environment.etc."scoot/greet.toml".source;
    lookPlain = plain.config.environment.etc."scoot/look/greet.toml".source;
    lookOver =
      (standalone {
        programs.scootgreet.look = pkgs.writeText "look-greet.toml" ''
          # Rendered from look "fixture" by scoot-look.
          font = "Fixture Sans"
          font-size = 15
          radius = 12

          [colors]
          accent = "#112233"
        '';
      }).config.environment.etc."scoot/look/greet.toml".source;
    lookNoFile =
      (standalone {
        programs.scootgreet.font.family = "No Such Family";
      }).config.environment.etc."scoot/look/greet.toml".source;
    lookNoPackage =
      (standalone {
        programs.scootgreet.font.package = null;
      }).config.environment.etc."scoot/look/greet.toml".source;
    inherit fontPins fontMiss;
    backdrops = lib.concatStringsSep " " backdrops;
    # The default looks' sans: Inter ships only as a variable font.
    lookInter =
      (standalone {
        programs.scootgreet.font = {
          package = pkgs.inter;
          family = "Inter";
        };
      }).config.environment.etc."scoot/look/greet.toml".source;
  }
  ''
    set -eu
    fail() { echo "FAIL: $*" >&2; exit 1; }
    toml() { python3 -c 'import json, sys, tomllib; print(json.dumps(tomllib.load(open(sys.argv[1], "rb")), sort_keys=True))' "$1"; }

    echo "--- both scripts are executable"
    for script in "$standaloneGreeter" "$standaloneFallback"; do
      [ -f "$script" ] && [ -x "$script" ] || fail "$script is not an executable file"
      case $(stat -c %a "$script") in 555|755) ;; *) fail "$script mode $(stat -c %a "$script")" ;; esac
    done

    echo "--- greet.toml holds only what is set"
    [ "$(toml "$settingsPlain")" = '{}' ] || fail "unset settings: $(toml "$settingsPlain")"
    [ "$(toml "$settingsHidden")" = '{"user-list": false}' ] || fail "user-list false: $(toml "$settingsHidden")"
    [ "$(toml "$settingsListed")" = '{"user-list": true}' ] || fail "user-list true: $(toml "$settingsListed")"

    echo "--- the look: the font file first, the look's keys after"
    cat "$lookPlain"
    [ "$(sed -n 1p "$lookPlain")" = 'font = "DejaVu Sans"' ] || fail "first line of the look"
    file=$(sed -n 's/^font-file = "\(.*\)"$/\1/p' "$lookPlain")
    [ -n "$file" ] && [ -f "$file" ] && [ ! -L "$file" ] || fail "font-file is not a regular file: $file"
    case $file in ${pkgs.dejavu_fonts.minimal}/*/DejaVuSans.ttf) ;; *) fail "font-file $file" ;; esac
    toml "$lookPlain" > /dev/null
    cat "$lookOver"
    over=$(toml "$lookOver")
    python3 - "$over" <<'EOF'
    import json, sys
    look = json.loads(sys.argv[1])
    assert look["font"] == "DejaVu Sans", look
    assert look["font-file"].endswith("/DejaVuSans.ttf"), look
    assert look["font-size"] == 15 and look["radius"] == 12, look
    assert look["colors"] == {"accent": "#112233"}, look
    EOF
    [ "$(toml "$lookNoFile")" = '{"font": "No Such Family"}' ] || fail "no file: $(toml "$lookNoFile")"
    [ "$(toml "$lookNoPackage")" = '{"font": "DejaVu Sans"}' ] || fail "no package: $(toml "$lookNoPackage")"
    cat "$lookInter"
    file=$(sed -n 's/^font-file = "\(.*\)"$/\1/p' "$lookInter")
    case $file in ${pkgs.inter}/*/InterVariable.ttf) ;; *) fail "Inter's font-file: $file" ;; esac
    [ -f "$file" ] || fail "Inter's font-file is not a file: $file"

    echo "--- a WebP, an animated WebP and a GIF background, and a GIF look: each a PNG the screen decodes"
    for image in $backdrops; do
      [ -s "$image" ] || fail "no backdrop file: $image"
      [ "$(head -c 8 "$image" | od -An -tx1 | tr -d ' \n')" = 89504e470d0a1a0a ] || fail "not a PNG: $image"
    done

    echo "--- the screen's font-file is the bar's (mkFontFile), font by font"
    while read -r bar screen; do
      [ -n "$bar" ] || continue
      want=$(readlink -f "$bar/font")
      got=$(sed -n 's/^font-file = "\(.*\)"$/\1/p' "$screen")
      echo "$want"
      [ -n "$got" ] && [ "$got" = "$want" ] || fail "font-file $got, the bar's $want"
      [ ! -s "$bar/warning" ] || fail "the bar warned: $(cat "$bar/warning")"
    done <<< "$fontPins"
    read -r bar screen <<< "$fontMiss"
    [ -s "$bar/warning" ] || fail "the bar found a face for a family with none"
    ! grep -q '^font-file' "$screen" || fail "the screen found a face for a family with none: $(cat "$screen")"

    export STUB_DIR=$PWD/stub
    reset() { rm -rf "$STUB_DIR" fallback.log; mkdir -p "$STUB_DIR"; printf '%s\n' "$@" > "$STUB_DIR/agreety.plan"; }
    calls() { if [ -f "$STUB_DIR/agreety.calls" ]; then wc -l < "$STUB_DIR/agreety.calls"; else echo 0; fi; }
    # The wrapper writes its line in the background: wait for it.
    logged() {
      for _ in $(seq 100); do
        grep -q "scootgreet-greeter: scootgreet session exited with status $1\$" fallback.log 2>/dev/null && return 0
        sleep 0.05
      done
      fail "no log line for status $1: $(cat fallback.log 2>/dev/null)"
    }

    echo "--- the supervisor succeeds: no text login, nothing logged"
    reset 0
    ${ok.greeter}
    [ "$(calls)" = 0 ] || fail "agreety ran after a login"
    sleep 0.2
    [ ! -e fallback.log ] || fail "a login was logged"
    [ "$(cat "$STUB_DIR/supervisor.args")" = "session --cage /stand-in/cage --log /proc/self/cwd/fallback.log --parent $(cat "$STUB_DIR/supervisor.ppid")" ] \
      || fail "supervisor args: $(cat "$STUB_DIR/supervisor.args") ppid $(cat "$STUB_DIR/supervisor.ppid")"
    grep -qx 'XKB_DEFAULT_LAYOUT=de' "$STUB_DIR/supervisor.env" || fail "no XKB layout"
    grep -q '^PATH=${pkgs.coreutils}/bin' "$STUB_DIR/supervisor.env" || fail "PATH: $(grep ^PATH= "$STUB_DIR/supervisor.env")"

    for case in "fails 1 ${fails.greeter}" "aborts 134 ${aborts.greeter}" "missing 127 ${missing.greeter}"; do
      set -- $case
      echo "--- the supervisor $1: logged as $2, then the text login"
      reset 0
      status=0; "$3" || status=$?
      [ "$status" = 0 ] || fail "$1: the wrapper exited $status"
      [ "$(calls)" = 1 ] || fail "$1: agreety ran $(calls) times"
      [ "$(cat "$STUB_DIR/agreety.calls")" = "--cmd ${session}" ] || fail "$1: agreety args $(cat "$STUB_DIR/agreety.calls")"
      logged "$2"
    done

    echo "--- a log that cannot be written holds nothing up"
    reset 0
    status=0; ${unloggable.greeter} || status=$?
    [ "$status" = 0 ] || fail "unloggable: the wrapper exited $status"
    [ "$(calls)" = 1 ] || fail "no text login without a log"
    [ ! -e fallback.log ] || fail "the log was written somewhere else"

    echo "--- a password typed at the text login is in no core dump"
    ulimit -S -c "$(ulimit -H -c)"
    [ "$(ulimit -S -c)" != 0 ] || fail "no core dumps here at all: this shows nothing"
    for script in ${ok.fallback} ${noRestart.fallback} ${fails.greeter}; do
      reset 0
      "$script"
      [ "$(cat "$STUB_DIR/agreety.core")" = "0 0" ] || fail "$script: core limit $(cat "$STUB_DIR/agreety.core")"
    done

    echo "--- agreety again only after a failure"
    export PATH=${sleepStub}/bin:$PATH
    reset 0
    ${ok.fallback}
    [ "$(calls)" = 1 ] || fail "a good agreety ran again"
    reset 1 0
    ${ok.fallback}
    [ "$(calls)" = 2 ] || fail "agreety did not run again after a failure"
    [ ! -e "$STUB_DIR/sleep.calls" ] || fail "waited after a login"
    reset 1 3
    status=0; ${ok.fallback} 2> err || status=$?
    [ "$status" = 3 ] || fail "two failures exited $status"
    [ "$(calls)" = 2 ] || fail "agreety ran $(calls) times"
    [ "$(cat "$STUB_DIR/sleep.calls")" = 10 ] || fail "no 10 s wait"
    grep -q 'Trying again in 10 seconds' err || fail "message: $(cat err)"

    echo "--- greetd does not restart: the text login loops until a login"
    reset 0
    ${noRestart.fallback}
    [ "$(calls)" = 1 ] || fail "no restart: a good agreety ran again"
    [ "$(cat "$STUB_DIR/agreety.calls")" = "--max-failures 1000000000 --cmd ${session}" ] \
      || fail "no restart: agreety args $(cat "$STUB_DIR/agreety.calls")"
    reset 1 0
    ${noRestart.fallback}
    [ "$(calls)" = 2 ] || fail "no restart: agreety ran $(calls) times after one failure"
    [ ! -e "$STUB_DIR/sleep.calls" ] || fail "no restart: waited before the second try"
    reset 1 3 1 1 0
    status=0; ${noRestart.fallback} 2> err || status=$?
    [ "$status" = 0 ] || fail "no restart: exited $status"
    [ "$(calls)" = 5 ] || fail "no restart: agreety ran $(calls) times"
    [ "$(cat "$STUB_DIR/sleep.calls")" = "$(printf '10\n10')" ] || fail "no restart: waits $(cat "$STUB_DIR/sleep.calls")"
    [ "$(grep -c 'The text login failed' err)" = 2 ] || fail "no restart: messages: $(cat err)"
    grep -q '(status 3). Trying again in 10 seconds' err || fail "no restart: message: $(cat err)"

    echo "ok: scootgreet module"
    touch $out
  ''
