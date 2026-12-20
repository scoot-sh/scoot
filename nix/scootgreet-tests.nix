# Checks for `programs.scootgreet` (nix/modules/scootgreet-nixos.nix) and
# the scoot profile's `greeter.daemon = "scootgreet"`, wired into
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
#   wait (whose message drops the retry when greetd does not restart);
# - the scripts' environment: coreutils and the system's programs on
#   PATH, the console's XKB layout;
# - `/var/lib/scootgreet` by tmpfiles, the greeter's alone;
# - `/etc/scoot/greet.toml` holds only the settings that are set (unset
#   typed keys stay out; a wrong type fails evaluation);
# - `/etc/scoot/look/greet.toml` is a copied file (the screen does not
#   follow links), with `font` and the font's regular file as
#   `font-file` ahead of the look's keys, and parses as TOML;
# - the profile: ReGreet stays the default and scootgreet takes nothing
#   with it; `"scootgreet"` turns ReGreet off, starts the scoot session's
#   `Exec` from the text login and as `fallback-session`, and hands the
#   greeter look and its sans to the screen.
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
  regreetDefault = profile {
    enable = true;
    greeter.enable = true;
  } { };
  regreetNamed = profile {
    enable = true;
    greeter.enable = true;
    greeter.daemon = "regreet";
  } { };
  viaProfile = profile {
    enable = true;
    greeter.enable = true;
    greeter.daemon = "scootgreet";
  } { };
  viaDesktop = profile {
    enable = true;
    desktop.enable = true;
    look = "linen";
    greeter.enable = true;
    greeter.daemon = "scootgreet";
  } { };
  viaDesktopNoTarget = profile {
    enable = true;
    desktop.enable = true;
    look = "linen";
    desktop.theme.targets.greeter.enable = false;
    greeter.enable = true;
    greeter.daemon = "scootgreet";
  } { };
  bareCommand = profile {
    enable = true;
    session.command = "scoot-session --verbose";
    greeter.enable = true;
    greeter.daemon = "scootgreet";
  } { };
  bareCommandOwnFallback =
    profile
      {
        enable = true;
        session.command = "scoot-session --verbose";
        greeter.enable = true;
        greeter.daemon = "scootgreet";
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
    "the fallback promises another try only while greetd restarts" =
      plain.config.services.greetd.restart
      && has "Trying again in 10 seconds;" fallbackText
      && !autologin.config.services.greetd.restart
      && !(has "Trying again" (scriptsOf autologin).fallbackText)
      && has "(status $status). Ctrl+Alt+F2 opens another console." (scriptsOf autologin).fallbackText;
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
    "ReGreet beside it is refused" = lib.any (has "conflicts with ReGreet") (failing withRegreet);
    "fontconfig off warns" =
      lib.any (has "fonts.fontconfig.enable is off") noFontconfig.config.warnings
      && !(lib.any (has "fontconfig") plain.config.warnings);
    "enable = false manages nothing" =
      !off.config.services.greetd.enable
      && !(off.config.environment.etc ? "scoot/greet.toml")
      && !(off.config.systemd.tmpfiles.settings ? "10-scootgreet");

    "profile: ReGreet stays the default and scootgreet takes nothing" =
      regreetDefault.config.programs.scoot.greeter.daemon == "regreet"
      && regreetDefault.config.services.displayManager.regreet.enable
      && !regreetDefault.config.programs.scootgreet.enable
      && !(regreetDefault.config.environment.etc ? "scoot/greet.toml")
      && !(has "scootgreet" (commandOf regreetDefault));
    "profile: naming regreet is the default, byte for byte" =
      commandOf regreetNamed == commandOf regreetDefault
      &&
        regreetNamed.config.systemd.services.greetd.serviceConfig.ExecStart
        == regreetDefault.config.systemd.services.greetd.serviceConfig.ExecStart
      &&
        builtins.toJSON regreetNamed.config.services.displayManager.regreet.settings
        == builtins.toJSON regreetDefault.config.services.displayManager.regreet.settings;
    "profile: scootgreet turns ReGreet off and owns greetd's command" =
      !viaProfile.config.services.displayManager.regreet.enable
      && viaProfile.config.programs.scootgreet.enable
      && commandOf viaProfile == "${(scriptsOf viaProfile).greeter}"
      && failing viaProfile == [ ];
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
    reset 1 3
    status=0; ${noRestart.fallback} 2> err || status=$?
    [ "$status" = 3 ] || fail "no restart: exited $status"
    ! grep -q 'Trying again' err || fail "promised a retry without a restart: $(cat err)"
    grep -q 'Ctrl+Alt+F2 opens another console' err || fail "no console hint: $(cat err)"

    echo "ok: scootgreet module"
    touch $out
  ''
