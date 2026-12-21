# `programs.scootgreet` for NixOS: scootgreet as greetd's greeter. greetd
# runs the `scootgreet-greeter` script (the login screen under cage, and
# greetd's text login after any failure of it), the screen reads
# `/etc/scoot/greet.toml` (the settings below, nothing else) and the look
# beside it in `/etc/scoot/look/greet.toml`, and `/var/lib/scootgreet`
# holds what it remembers and the fallback log.
#
# Opt-in twice over: nothing here runs unless `enable` is set, and the
# scoot profile sets it only for `programs.scoot.greeter.daemon =
# "scootgreet"` (ReGreet stays its default). The scripts come from the
# crate's templates through ../lib/scootgreet-scripts.nix.
# See site/src/content/docs/scootgreet/screen.md#on-nixos.
{
  config,
  lib,
  pkgs,
  ...
}:

let
  cfg = config.programs.scootgreet;
  tomlFormat = pkgs.formats.toml { };
  greetd = config.services.greetd;

  # Only the keys that are set: an unset typed key leaves the screen's
  # own default, never one of the module's.
  settingsFile = tomlFormat.generate "greet.toml" (
    lib.filterAttrs (_: value: value != null) cfg.settings
  );

  # The console's keyboard for cage (and so for the screen): the same
  # keys a NixOS X server or Wayland session reads, under the names
  # xkbcommon takes from the environment. Empty ones are left out.
  xkb = (config.services.xserver or { }).xkb or { };
  xkbEnv = lib.filterAttrs (_: value: builtins.isString value && value != "") {
    XKB_DEFAULT_LAYOUT = xkb.layout or null;
    XKB_DEFAULT_VARIANT = xkb.variant or null;
    XKB_DEFAULT_OPTIONS = xkb.options or null;
    XKB_DEFAULT_MODEL = xkb.model or null;
  };

  stateDir = "/var/lib/scootgreet";
  greeterUser = greetd.settings.default_session.user or "greeter";

  scripts =
    import ../lib/scootgreet-scripts.nix
      {
        inherit lib;
        inherit (pkgs) writeTextFile stdenv;
      }
      {
        scootgreet = lib.getExe cfg.package;
        cage = lib.getExe cfg.cagePackage;
        agreety = lib.getExe' greetd.package "agreety";
        session = cfg.fallbackSession;
        log = "${stateDir}/fallback.log";
        env = xkbEnv;
        # coreutils for the scripts' `date` and `sleep`; the system's
        # programs for the screen's `TryExec` lookups.
        path = "${pkgs.coreutils}/bin:/run/wrappers/bin:/run/current-system/sw/bin";
        # nixpkgs turns greetd's restart off beside `initial_session`.
        restarts = greetd.restart or true;
      };

  # The look the screen reads beside greet.toml: the font first, then the
  # look's own fragment without its `font` line. `font-file` is the
  # regular file of `font.package` whose name is the family (or the family
  # plus "Regular"), else, for a family shipped only as a variable font
  # (Inter, the default looks' sans), its "Variable" file, whose default
  # instance is the regular face: the rule of the bar's `mkFontFile`
  # (nix/look-catalog.nix), so the two never disagree (pinned in
  # nix/scootgreet-tests.nix: the same file for the same fonts). Found here at build
  # time so the screen opens it directly and walks no font directory;
  # without one the family is looked up the slow way, through
  # fontconfig's directories, with a build warning. Parsed as TOML before
  # it is used: a broken fragment fails the build, not the login screen.
  lookFragment =
    pkgs.runCommand "scootgreet-look.toml"
      {
        nativeBuildInputs = [ pkgs.python3 ];
        family = cfg.font.family;
        familyToml = builtins.toJSON cfg.font.family;
        fontPackage = if cfg.font.package == null then "" else cfg.font.package;
        look = if cfg.look == null then "" else cfg.look;
      }
      ''
        norm() { tr -d ' _-' | tr '[:upper:]' '[:lower:]'; }
        file=
        if [ -n "$fontPackage" ]; then
          want=$(printf '%s' "$family" | norm)
          variable=
          while IFS= read -r candidate; do
            [ -n "$candidate" ] || continue
            base=$(basename "$candidate"); base=''${base%.*}
            have=$(printf '%s' "$base" | norm)
            if [ "$have" = "$want" ] || [ "$have" = "''${want}regular" ]; then
              file=$candidate
              break
            fi
            if [ -z "$variable" ] && [ "$have" = "''${want}variable" ]; then
              variable=$candidate
            fi
          done <<<"$(find -L "$fontPackage/share/fonts" -type f \( -iname '*.ttf' -o -iname '*.otf' \) 2>/dev/null | sort)"
          if [ -z "$file" ]; then file=$variable; fi
          if [ -n "$file" ]; then file=$(readlink -f "$file"); fi
          if [ -z "$file" ]; then
            echo "warning: scootgreet: no regular-face file named for \"$family\" in $fontPackage/share/fonts; the login screen looks the family up instead" >&2
          fi
        fi
        {
          printf 'font = %s\n' "$familyToml"
          if [ -n "$file" ]; then
            printf 'font-file = "%s"\n' "$file"
          fi
          if [ -n "$look" ]; then
            grep -v -E '^[[:space:]]*(font|font-file)[[:space:]]*=' "$look" || true
          fi
        } > $out
        python3 -c 'import sys, tomllib; tomllib.load(open(sys.argv[1], "rb"))' $out
      '';
in
{
  options.programs.scootgreet = {
    enable = lib.mkOption {
      type = lib.types.bool;
      default = false;
      description = ''
        Log in through scootgreet: greetd runs its login screen under
        cage, and greetd's text login (agreety) whenever the screen
        cannot start, crashes or stops answering. This replaces the
        login screen. See
        <https://www.scoot.sh/scootgreet/screen/#on-nixos>.
      '';
    };

    package = lib.mkOption {
      type = lib.types.nullOr lib.types.package;
      default = pkgs.scootgreet or null;
      defaultText = lib.literalExpression "pkgs.scootgreet or null";
      description = ''
        The scootgreet package. Flake consumers get the flake's own build
        through the `nixosModules` wrapper, and the flake's overlay
        provides `pkgs.scootgreet`.
      '';
    };

    cagePackage = lib.mkPackageOption pkgs "cage" { };

    fallbackSession = lib.mkOption {
      type = lib.types.strMatching "/.*";
      example = "/run/current-system/sw/bin/scoot-session";
      description = ''
        The command the text login starts, starting with an absolute
        path. It is written into the fallback script when the system is
        built, never read from a file at login: the text login is what
        runs when everything else has failed. The scoot profile sets it to
        the scoot session's `Exec`.
      '';
    };

    settings = lib.mkOption {
      type = lib.types.submodule {
        freeformType = tomlFormat.type;
        options = {
          user-list = lib.mkOption {
            type = lib.types.nullOr lib.types.bool;
            default = null;
            description = ''
              Whether the screen lists the machine's people to pick from.
              `false` always asks for a typed username and shows nobody.
              Null leaves the key out: the screen's default, a list. See
              <https://www.scoot.sh/scootgreet/screen/#who-it-offers>.
            '';
          };
          session = lib.mkOption {
            type = lib.types.nullOr (lib.types.strMatching "[A-Za-z0-9_-][A-Za-z0-9._-]{0,254}");
            default = null;
            example = "scoot";
            description = ''
              The session to start for someone the screen does not
              remember: a `wayland-sessions/NAME.desktop` file's NAME.
              Null leaves the key out: `scoot`, else the first installed.
            '';
          };
          fallback-session = lib.mkOption {
            type = lib.types.nullOr (lib.types.strMatching ".*[^[:space:]].*");
            default = null;
            description = ''
              What the screen starts when no session file is installed,
              run through `sh` like a session's `Exec`. The scoot profile
              sets it to the scoot session's `Exec`.
            '';
          };
          startup-timeout = lib.mkOption {
            type = lib.types.nullOr (lib.types.ints.between 1 600);
            default = null;
            description = ''
              Seconds the screen may take to show before the text login
              takes over. Null leaves the key out: 15.
            '';
          };
        };
      };
      default = { };
      example = lib.literalExpression ''
        {
          user-list = false;
          text-scale = 1.25;
          wallpaper.image = "/etc/backgrounds/hills.jpg";
        }
      '';
      description = ''
        `/etc/scoot/greet.toml`, the screen's settings, written as given.
        The keys are listed at
        <https://www.scoot.sh/scootgreet/screen/#settings>; the look's
        colors and font go in `look` and `font` instead.
      '';
    };

    look = lib.mkOption {
      type = lib.types.nullOr lib.types.path;
      default = null;
      description = ''
        A look's login-screen fragment (the `greet.toml` `scoot look
        build` writes), installed as `/etc/scoot/look/greet.toml` under
        `font`. Null draws afterglow's colors. The scoot profile sets it
        from `programs.scoot.greeter.look`.
      '';
    };

    font = {
      package = lib.mkOption {
        type = lib.types.nullOr lib.types.package;
        default = pkgs.dejavu_fonts.minimal;
        defaultText = lib.literalExpression "pkgs.dejavu_fonts.minimal";
        description = ''
          The package holding the screen's font. Installed with
          `fonts.packages`, and its regular face's file goes into the look
          as `font-file`, so the screen opens it without a search. Null
          leaves the font to fontconfig's directories.
        '';
      };
      family = lib.mkOption {
        type = lib.types.str;
        default = "DejaVu Sans";
        description = "The family of `font.package` the screen draws in.";
      };
    };

    screenReader = {
      enable = lib.mkOption {
        type = lib.types.bool;
        default = config.services.orca.enable or false;
        defaultText = lib.literalExpression "config.services.orca.enable";
        description = ''
          Let a screen reader read the login screen: Super+Alt+S starts
          Orca there (and stops it), and `start` has it on from the first
          frame. Turns on the accessibility bus
          (`services.gnome.at-spi2-core`) and speech-dispatcher
          (`services.speechd`). On by default when Orca is installed for
          the desktop (`services.orca.enable`). See
          <https://www.scoot.sh/scootgreet/screen/#screen-readers>.
        '';
      };
      start = lib.mkOption {
        type = lib.types.bool;
        default = false;
        description = ''
          Start the screen reader with the login screen, for a machine
          whose people need one to log in; Super+Alt+S still stops it.
        '';
      };
      package = lib.mkPackageOption pkgs "orca" { };
    };

    scripts = lib.mkOption {
      type = lib.types.raw;
      internal = true;
      readOnly = true;
      default = if cfg.package == null then null else scripts;
      description = "The filled-in greeter and fallback scripts, for the checks.";
    };
  };

  config = lib.mkIf cfg.enable {
    assertions = [
      {
        assertion = cfg.package != null;
        message = ''
          programs.scootgreet.enable is set but programs.scootgreet.package
          is null. Flake consumers get the flake's own build through the
          nixosModules wrapper, and the flake's overlay provides
          pkgs.scootgreet: set programs.scootgreet.package, or apply the
          overlay.
        '';
      }
      {
        # One greeter per greetd: ReGreet would set the same command.
        assertion = !((config.services.displayManager.regreet or { }).enable or false);
        message = ''
          programs.scootgreet.enable conflicts with ReGreet
          (services.displayManager.regreet.enable): greetd runs one
          greeter. Turn one of them off; with the scoot profile, pick one
          with programs.scoot.greeter.daemon.
        '';
      }
    ];

    # The fallback walk reads fontconfig's directory list. `font-file`
    # does not need it, so a warning, not a refusal.
    warnings = lib.optional (!(config.fonts.fontconfig.enable or true)) ''
      programs.scootgreet: fonts.fontconfig.enable is off, so /etc/fonts
      is gone and the login screen finds no font when its font file
      cannot be opened (it then shows only the field). Leave it on.
    '';

    services.greetd.enable = true;
    # The script's own store path and nothing more: greetd runs
    # `sh -c "exec COMMAND"`, so a `||` here would never run. The script
    # holds the fallback.
    services.greetd.settings.default_session.command =
      lib.mkIf (cfg.package != null)
        "${scripts.greeter}";

    # What the screen remembers and the fallback log, the greeter's alone.
    systemd.tmpfiles.settings."10-scootgreet".${stateDir}.d = {
      user = greeterUser;
      group = config.users.users.${greeterUser}.group or greeterUser;
      mode = "0700";
    };

    environment.etc."scoot/greet.toml".source = settingsFile;
    # A copy, not a link into the store: the screen reads its look
    # without following a link (the lock screen's rule, shared).
    environment.etc."scoot/look/greet.toml" = {
      source = lookFragment;
      mode = "0444";
    };

    fonts.packages = lib.optional (cfg.font.package != null) cfg.font.package;

    # The screen's power buttons ask logind whether the greeter may
    # suspend, restart or power off, and logind asks polkit: without
    # polkitd every answer is no and the buttons stay hidden. On by
    # default, as on any desktop; set it off and the screen still logs in.
    security.polkit.enable = lib.mkDefault true;

    # The screen reader (`screenReader`): the bus the screen tells it
    # through (at-spi-bus-launcher and the registry, started on the
    # greeter's session bus) and the speech it speaks with. Orca keeps its
    # settings under the greeter's XDG directories, and the greeter is a
    # system user whose home cannot be written, so they are the screen's
    # own, beside what it remembers.
    services.gnome.at-spi2-core.enable = lib.mkIf cfg.screenReader.enable true;
    services.speechd.enable = lib.mkIf cfg.screenReader.enable (lib.mkDefault true);
    programs.scootgreet.settings.screen-reader = lib.mkIf cfg.screenReader.enable (
      lib.mkDefault {
        inherit (cfg.screenReader) start;
        command = [
          "${pkgs.coreutils}/bin/env"
          "XDG_DATA_HOME=${stateDir}/screen-reader/data"
          "XDG_CONFIG_HOME=${stateDir}/screen-reader/config"
          "XDG_CACHE_HOME=${stateDir}/screen-reader/cache"
          (lib.getExe cfg.screenReader.package)
        ];
      }
    );
    systemd.tmpfiles.settings."10-scootgreet"."${stateDir}/screen-reader" =
      lib.mkIf cfg.screenReader.enable
        {
          d = {
            user = greeterUser;
            group = config.users.users.${greeterUser}.group or greeterUser;
            mode = "0700";
          };
        };
  };
}
