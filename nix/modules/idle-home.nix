# `programs.scoot.desktop.idle` for home-manager: the swayidle user
# unit, the audio inhibitor, and the swaylock config behind the lock
# event. The option shapes live in `./desktop.nix` (shared with the NixOS
# side); the `package`/`command` defaults live here because only this side
# has `pkgs`. See site/src/content/docs/desktop/idle-lock.md ("Idle and lock").
#
# The NixOS system config, when this runs as home-manager inside NixOS:
# read off `args` (home-manager passes it as a special arg) or
# `config._module.args`, never as a named module argument (the module
# system resolves named arguments strictly against `_module.args`,
# which bypasses the `?` default and fails the evaluation where
# nothing provides it -- standalone home-manager, and the hermetic
# `lib.evalModules` checks in `nix/tests.nix`).
{
  config,
  lib,
  pkgs,
  ...
}@args:

let
  cfg = config.programs.scoot;
  idle = cfg.desktop.idle;

  # The one helper that reads look-derived values (never hand-mapped here).
  themeLook = import ../lib/look-shipped.nix { inherit lib; };
  look = themeLook.lookFor cfg;
  themed = themeLook.themed cfg "lock";
  # The live look's locker config at runtime (never evaluation).
  lookSwaylock = import ./look-state.nix "swaylock";

  # A `#rrggbb` look token as swaylock's `rrggbb` (its parser also takes
  # a leading `#` and an alpha pair, but the looks are opaque hex).
  hex = themeLook.noHash;

  # The locker's themed leaves: screen and indicator from the look's
  # roles (backgrounds, ring, accent, urgent), each overridable through
  # `lock.settings` below. `hover` exists only on some looks, so the
  # cleared state falls back to the accent.
  lockTheme = lib.mapAttrs (name: color: hex color) {
    color = look.appearance.background_color;
    inside-color = look.barColors.background;
    ring-color = look.appearance.focus_ring_active_color;
    ring-ver-color = look.barColors.accent;
    ring-clear-color = look.barColors.hover or look.barColors.accent;
    ring-wrong-color = look.barColors.urgent;
    inside-ver-color = look.barColors.accent;
    inside-clear-color = look.barColors.hover or look.barColors.accent;
    inside-wrong-color = look.barColors.urgent;
    key-hl-color = look.barColors.accent;
    bs-hl-color = look.barColors.accent;
    text-color = look.barColors.foreground;
    line-color = look.appearance.focus_ring_inactive_color;
    separator-color = look.appearance.focus_ring_inactive_color;
  };

  # The locker's fallback leaves, without a look (or opted out): the
  # same keys as `lockTheme`, so the locker never runs colorless --
  # swaylock's own default background is white (`0xFFFFFFFF` in its
  # source), which is the blank white frame a lookless session used to
  # lock to. Dark navy screen with a white ring and white text: visible
  # on its own, and the blur and the message below sit on it the same
  # way they sit on a look.
  lockFallback = {
    color = "2B3648";
    inside-color = "2B3648";
    ring-color = "FFFFFF";
    ring-ver-color = "FFFFFF";
    ring-clear-color = "FFFFFF";
    ring-wrong-color = "EE6F5E";
    inside-ver-color = "2B3648";
    inside-clear-color = "2B3648";
    inside-wrong-color = "2B3648";
    key-hl-color = "FFFFFF";
    bs-hl-color = "EE6F5E";
    text-color = "FFFFFF";
    line-color = "FFFFFF";
    separator-color = "FFFFFF";
  };

  # The locker's background image: the look's wallpaper, blurred once
  # at build time (ImageMagick, pinned through nixpkgs), or a solid
  # tile of the fallback navy without a look. Why pre-blurred rather
  # than a live screenshot: this compositor deliberately publishes no
  # `wlr-screencopy` (it speaks `ext-image-copy-capture` instead), so
  # the fork's `--screenshots` has nothing to capture against scoot and
  # would always fall back -- the blur has to be made ahead. This one is
  # the BUILT blur, from the Nix-configured look's wallpaper only: the
  # fallback under the live pictures below (an output scootbg has no
  # picture for, a scootbg that is not running) and what a session
  # without scootbg locks with. Blurring at build time keeps that
  # fallback instant (no per-lock image work on any renderer, CPU
  # included). An unreadable image still locks (the locker falls back to
  # `color`): an unthemed lock beats no lock.
  #
  # The wallpaper actually on each output -- `scootbg set`, a slideshow
  # step, a per-workspace mapping, `scoot look apply` -- is live state a
  # rebuild never sees. scootbg (which owns it) keeps a blurred picture
  # per output, and `scoot-locker` passes one `-i OUTPUT:FILE` for each
  # (`liveBlur` below). swaylock picks an output's own image over the
  # config's default one and skips an image it cannot load, so the chain
  # is the live picture, then this blur, then `color`.
  lockWallpaper =
    let
      # The themed image only while the lock target is themed: opted
      # out (or lookless) the navy tile stands with the fallback
      # colors, the way the colors do.
      wallpaper = if themed then look.wallpaper else null;
    in
    if wallpaper != null then
      pkgs.runCommand "scoot-lock-blur.png" { } ''
        ${lib.getExe pkgs.imagemagick} ${wallpaper.image} \
          -filter Gaussian -resize 10% -blur 0x6 -resize 1000% \
          png32:$out
      ''
    else
      pkgs.runCommand "scoot-lock-blur.png" { } ''
        ${lib.getExe pkgs.imagemagick} -size 64x64 xc:'#2B3648' png32:$out
      '';

  # The background both daemons share: the blurred image, filled to
  # each output (a crop of a blur is still a blur), over the look's
  # color (or the fallback's) for the letterbox and for the day the
  # image cannot load. A value in `lock.settings` wins per key, so a
  # hand-pointed `image` still works -- unblurred, by choice.
  lockImage = {
    image = "${lockWallpaper}";
    scaling = "fill";
  };

  # The unlock message banner: white text on a dark translucent bar,
  # rendered once at build time (ImageMagick over DejaVu Bold, both
  # pinned through nixpkgs), composed over the background image by the
  # locker. One neutral banner for every look: the bar carries the
  # contrast, so it reads over a light wallpaper and a dark one alike.
  # A store path, so the locker reads it wherever the session runs.
  lockBanner = pkgs.runCommand "scoot-lock-banner.png" { } ''
    ${lib.getExe pkgs.imagemagick} \
      -background '#0000008C' -fill white \
      -font ${pkgs.dejavu_fonts}/share/fonts/truetype/DejaVuSans-Bold.ttf \
      -pointsize 32 label:'Locked. Type your password and press Enter to unlock.' \
      -bordercolor '#0000008C' -border 28x18 \
      png32:$out
  '';

  # The locker's prompt leaves (no colors, no background): keep the
  # indicator always visible, say what to do in it, and compose the
  # message banner over the background image. Read only with
  # `lock.daemon = "swaylock-effects"`: stock swaylock
  # refuses these keys, so beside it the set is empty and the config
  # stays colors plus the shared background above.
  lockEffects = lib.optionalAttrs (idle.lock.daemon == "swaylock-effects") {
    indicator = "";
    indicator-radius = "100";
    indicator-thickness = "10";
    font-size = "32";
    text-ver = "Checking password...";
    text-wrong = "Wrong password. Try again.";
    text-clear = "Cleared. Type your password and press Enter to unlock.";
    text-caps-lock = "Caps Lock is on.";
    effect-compose = "50%,68%;70%x-1;center;${lockBanner}";
  };

  # swaylock reads `key=value` lines (`#` comments, blank lines
  # skipped; a bare word is a flag), so a merged attrset renders
  # directly. The background always renders (the look's color, or the
  # fallback's, under the blurred image), then the prompt leaves, then
  # `lock.settings`, which wins per key; without a look (or opted out)
  # the fallback stands where the theme stood, so the locker is never
  # colorless.
  swaylockLines =
    attrs:
    lib.concatStringsSep "\n" (
      [
        "# Generated by programs.scoot.desktop.idle.lock -- see https://www.scoot.sh/desktop/#idle-and-lock."
      ]
      ++ lib.mapAttrsToList (name: value: if value == "" then name else "${name}=${value}") attrs
    )
    + "\n";
  swaylockConfig = pkgs.writeText "swaylock-config" (
    swaylockLines (
      (if themed then lockTheme else lockFallback) // lockImage // lockEffects // idle.lock.settings
    )
  );

  # The user's own locker settings, rendered alone: at lock time the
  # locker concatenates the live look's colors (first) with these
  # (after) into one private file, so user keys win per key while the
  # look fills the rest. swaylock has no include and `-C` replaces its
  # default search, so without this merge a swap would drop the image,
  # the flags and every user color override behind the lock screen.
  # The background and the prompt leaves render here too (beneath the
  # user's keys, so a value set here still wins): the merged file then
  # shows, prompts and banners exactly like the store config, whatever
  # the live look carries -- while the look fragment itself stays
  # colors-only, so a stock swaylock session merging the same fragment
  # never meets a key it refuses.
  swaylockSettings = pkgs.writeText "swaylock-settings" (
    swaylockLines (lockImage // lockEffects // idle.lock.settings)
  );
  lookLeafLib = builtins.readFile ./look-leaf.sh;
  # `scoot_lockscreen_images`, bash-only, so kept out of the shared
  # POSIX library above: only the locker script (bash) includes it.
  lockImagesLib = builtins.readFile ./lock-images.sh;

  # The lock action is also the keymap's `super+escape` bind (see
  # `keys-home.nix`): with the keymap on and that bind kept, an
  # empty/quote-carrying command renders there even while the idle
  # policy is off -- so the refusal below fires then too, not just
  # beside the swayidle timeout line.
  lockCommandConsumed =
    (idle.enable && idle.lock.enable)
    || ((cfg.desktop.keys.enable or false) && (cfg.desktop.keys.binds.lock.enable or true));

  # Every tool present (a null beside `enable` is the loud assertion
  # below, not a throw inside `getExe`: the same guard the bar's unit
  # uses, since standalone evals collect assertions without enforcing
  # them).
  toolsReady =
    idle.package != null
    && idle.dimPackage != null
    && idle.offPackage != null
    && (!idle.lock.enable || idle.lock.package != null);

  # The locker behind the lock event: the live look's colors merged
  # with the user's own locker settings when a swap rendered them
  # (`<state>/look/swaylock` first, `lock.settings` after so user keys
  # win per key, into one private runtime file -- next lock), else the
  # generated store config above. A script and not a bare `-C` path
  # because swayidle runs each line through `sh -c` as ONE word, so the
  # choice is made at lock time -- and because a session that never
  # applied a look has no state file, where the store config stands. A
  # merge that cannot be written still locks (with the store config):
  # an unthemed lock beats no lock.
  #
  # The live pictures (`liveBlur`): each output scootbg keeps a blurred
  # picture for gets its own `-i OUTPUT:FILE`, read at lock time
  # (`scoot_lockscreen_images`, in `./lock-images.sh`). They go on
  # BOTH launches, after `-C`, and add to the config's global `image`
  # rather than replace it: swaylock shows an output's own image when it
  # has one and the global one otherwise, so an output with no picture
  # (scootbg not running, an output it has not drawn yet, a picture that
  # fails to load) shows the built blur, and below that the config's
  # `color`. Off when the lock is not themed (the navy tile is the
  # deliberate look there) and when `lock.settings` sets its own `image`
  # (a hand-pointed image wins, as `lockImage` documents).
  liveBlur = themed && !(idle.lock.settings ? image);
  # Quoted so every pair stays two words whatever an output is called.
  liveArgs = lib.optionalString liveBlur ''"''${lock_images[@]}"'';

  # scootlock: scoot's own lock screen. It reads the look itself, so
  # nothing above (config, merge, live pictures) applies to it.
  scootlockDaemon = idle.lock.daemon == "scootlock";

  # scootlock locks in the foreground and exits 0 only after the
  # unlock: it has no `-f` (swaylock forks once the lock is up). swayidle
  # runs with `-w`, which blocks its whole loop on each command until it
  # exits, so a foreground scootlock would hold swayidle until the unlock
  # (no screens-off step while locked, and a before-sleep that never
  # returns, so logind sleeps on its inhibit timeout, not on the lock).
  # So it runs in the background with `--ready-fd`: a pipe it writes one
  # line to once the compositor has confirmed the lock and every output
  # has shown the lock screen (or 2 s after the confirmation, for an
  # output that shows nothing, such as one powered off), and closes. This
  # returns 0 on that line -- the lock is up, scootlock keeps running.
  #
  # EOF with no line means scootlock exited first: its own status passes
  # through (1: it did not lock; 3: another locker holds the lock; 4: it
  # stopped after asking for the lock, so the session stays locked). The
  # wait for that status is bounded too (about 1 s): a scootlock that
  # closed the pipe and kept running gets exit 1 and a log line. The
  # wait is bounded, so a hung locker never wedges swayidle: 5 s for the
  # `lock` event, 30 s with `--before-sleep` (at least logind's default
  # `InhibitDelayMaxSec` of 5 s, which caps the sleep delay anyway: past
  # it the machine sleeps whether or not the lock is up). At the bound it
  # logs and exits 1, and scootlock keeps running: if it locks later, the
  # lock still comes up.
  #
  # Inside the process substitution stdout is the pipe: `3>&1` hands it
  # to scootlock as fd 3, then `>&2` points its stdout back at stderr.
  # bash (5.1 and later) can `wait` the substitution's `$!`.
  scootlockScript = ''
    limit=5
    if [ "''${1-}" = --before-sleep ]; then limit=30; fi
    exec 3< <(exec ${lib.getExe idle.lock.package} --ready-fd 3 3>&1 >&2 </dev/null)
    pid=$!
    if IFS= read -r -t "$limit" _ <&3; then
      exit 0
    elif [ "$?" -le 128 ]; then
      tries=0
      while kill -0 "$pid" 2>/dev/null; do
        if [ "$tries" -ge 20 ]; then
          echo "scoot-locker: scootlock closed its ready pipe without exiting, not waiting longer" >&2
          exit 1
        fi
        ${lib.getExe' pkgs.coreutils "sleep"} 0.05
        tries=$((tries + 1))
      done
      wait "$pid"
      exit $?
    fi
    echo "scoot-locker: scootlock is not ready after $limit s, not waiting longer" >&2
    exit 1
  '';

  swaylockScript = ''
    ${lookLeafLib}
    ${lib.optionalString liveBlur lockImagesLib}
    ${lib.optionalString liveBlur "scoot_lockscreen_images"}
    look_conf=${lookSwaylock}
    if [ -f "$look_conf" ]; then
      if merged=$(scoot_swaylock_merged "$look_conf" ${swaylockSettings}); then
        exec ${lib.getExe idle.lock.package} -f -C "$merged" ${liveArgs}
      else
        echo "scoot-locker: cannot merge the live look, locking with the stored config" >&2
      fi
    fi
    exec ${lib.getExe idle.lock.package} -f -C ${swaylockConfig} ${liveArgs}
  '';

  lockerScript = pkgs.writeShellScriptBin "scoot-locker" (
    if scootlockDaemon then scootlockScript else swaylockScript
  );

  lockerCmd = "${lockerScript}/bin/scoot-locker";

  # The clipboard wipe on the lock boundary (clear-on-lock): the history
  # db emptied as the session locks, so pre-lock copies never sit on
  # disk behind the lock screen -- while the store entry's own guard
  # (see `clipboard-home.nix`) keeps anything copied during the lock out
  # of the history. Runs before the locker on both lock paths (logind's
  # Lock through the `lock` event, and suspend through `before-sleep`,
  # which bypasses that signal); `;` keeps the locker running even if
  # the wipe fails. Only while the clipboard slot is on with a manager
  # to wipe with (the refusal for a null beside `enable` is the
  # clipboard child's own assertion); without the idle policy there is
  # no lock event to ride, so a standalone clipboard documents `wipe`
  # as manual instead (see site/src/content/docs/desktop/clipboard.md).
  clip = cfg.desktop.clipboard;
  clipWipeReady = clip.enable && clip.managerPackage != null;
  clipWipe = lib.optionalString clipWipeReady (
    "${if clip.managerPackage != null then lib.getExe' clip.managerPackage "cliphist" else "cliphist"}"
    + lib.optionalString (clip.dbPath != null) " -db-path '${clip.dbPath}'"
    + " wipe; "
  );

  # With display profiles on, the resume re-applies the matched one
  # after lighting every screen: `--on "*"` also lights an output the
  # profile disables (a clamshell panel), and nothing else would tell
  # the watcher. `;`, so a watcher failure never stops the screens
  # coming back on. The watcher serializes with its own hotplug
  # applies (one lock), and swayidle's `-w` waits for it -- an apply is
  # a handful of IPC calls.
  displaysWatcher = cfg.desktop.displays.watcher or null;
  displaysResume = lib.optionalString (
    displaysWatcher != null
  ) "; ${lib.getExe' displaysWatcher "scoot-displays"} apply";

  # swayidle parses each config line with wordexp (shell quoting), and
  # each command must be ONE quoted word: `sh -c` runs it, and the `"*"`
  # stays quoted so the shell never globs it into filenames (the same
  # reason the hand recipe in site/src/content/docs/scoot/configure.md#screens-off backslashes its
  # star). A 0 timeout omits its line (that step is off).
  swayidleConfig = pkgs.writeText "swayidle-config" (
    lib.concatStringsSep "\n" (
      [ "# Generated by programs.scoot.desktop.idle -- see https://www.scoot.sh/desktop/." ]
      ++ lib.optional (idle.dimTimeout != 0) (
        "timeout ${toString idle.dimTimeout} '${lib.getExe idle.dimPackage} -s set ${toString idle.dimLevel}%'"
        + " resume '${lib.getExe idle.dimPackage} -r'"
      )
      ++ lib.optional (
        idle.lock.enable && idle.lockTimeout != 0
      ) "timeout ${toString idle.lockTimeout} '${idle.lock.command}'"
      ++ lib.optional (idle.offTimeout != 0) (
        "timeout ${toString idle.offTimeout} '${lib.getExe idle.offPackage} --off \"*\"'"
        + " resume '${lib.getExe idle.offPackage} --on \"*\"${displaysResume}'"
      )
      # Before sleep the locker runs directly (not through
      # `lock.command`), so `-w` waits for the lock before logind
      # sleeps: `loginctl` returns once it signals, which would release
      # the sleep inhibitor before the locker is up.
      # (scootlock's locker takes `--before-sleep` for its longer
      # bound; the swaylock one has none to take.)
      ++ lib.optional idle.lock.enable "before-sleep '${clipWipe}${lockerCmd}${lib.optionalString scootlockDaemon " --before-sleep"}'"
      # Every path -- timeout, lid, manual `lock.command`, before-sleep
      # -- lands here through logind's Lock, which the locker's `lock` event listens on.
      ++ lib.optional idle.lock.enable "lock '${clipWipe}${lockerCmd}'"
    )
    + "\n"
  );
in
{
  options.programs.scoot.desktop.idle = {
    # The tools below are Linux-only: their attributes exist on Darwin
    # but refuse evaluation when forced, so `or null` alone does not
    # save them (the Darwin `nix flake check` run reads every default).
    # Off Linux each defaults to null, which the assertions below
    # refuse loudly instead of installing nothing silently.
    package = lib.mkOption {
      type = lib.types.nullOr lib.types.package;
      default = if pkgs.stdenv.hostPlatform.isLinux then pkgs.swayidle or null else null;
      defaultText = lib.literalExpression "if pkgs.stdenv.hostPlatform.isLinux then pkgs.swayidle or null else null";
      description = ''
        The swayidle package to run the idle policy from. Null installs
        nothing (set it explicitly without the overlay). Linux-only:
        null off Linux.
      '';
    };

    dimPackage = lib.mkOption {
      type = lib.types.nullOr lib.types.package;
      default = if pkgs.stdenv.hostPlatform.isLinux then pkgs.brightnessctl or null else null;
      defaultText = lib.literalExpression "if pkgs.stdenv.hostPlatform.isLinux then pkgs.brightnessctl or null else null";
      description = ''
        The backlight tool the dim step runs (`-s set <level>%`, `-r`
        to restore). Needs the session's seat rights (logind grants the
        active login backlight access; over ssh, or with no seat, the
        step logs EPERM and does nothing) -- see site/src/content/docs/desktop/idle-lock.md.
        Linux-only: null off Linux.
      '';
    };

    offPackage = lib.mkOption {
      type = lib.types.nullOr lib.types.package;
      default = if pkgs.stdenv.hostPlatform.isLinux then pkgs.wlopm or null else null;
      defaultText = lib.literalExpression "if pkgs.stdenv.hostPlatform.isLinux then pkgs.wlopm or null else null";
      description = ''
        The output-power tool the screens-off step runs (`--off "*"`
        for every output, `--on "*"` to wake). Linux-only: null off
        Linux.
      '';
    };

    mediaInhibit.package = lib.mkOption {
      type = lib.types.nullOr lib.types.package;
      default = if pkgs.stdenv.hostPlatform.isLinux then pkgs.sway-audio-idle-inhibit or null else null;
      defaultText = lib.literalExpression "if pkgs.stdenv.hostPlatform.isLinux then pkgs.sway-audio-idle-inhibit or null else null";
      description = ''
        The audio inhibitor to hold idle while media plays (any sink or
        source running). Linux-only: null off Linux.
      '';
    };

    lock = {
      package = lib.mkOption {
        type = lib.types.nullOr lib.types.package;
        default =
          if pkgs.stdenv.hostPlatform.isLinux then
            (
              if idle.lock.daemon == "swaylock-effects" then
                pkgs.swaylock-effects or null
              else if idle.lock.daemon == "scootlock" then
                pkgs.scootlock or null
              else
                pkgs.swaylock or null
            )
          else
            null;
        defaultText = lib.literalExpression "if pkgs.stdenv.hostPlatform.isLinux then (the package speaking idle.lock.daemon: pkgs.scootlock or null by default -- the flake's own build through its wrapper or overlay -- pkgs.swaylock-effects or null beside daemon = \"swaylock-effects\", pkgs.swaylock or null beside daemon = \"swaylock\") else null";
        description = ''
          The locker package behind `daemon` (must speak its flags:
          the default follows the daemon, so the two never disagree).
          A locker that does not know a key in the config stops reading
          it at that line and locks with what it parsed so far, which
          can be a flat color with no message: pair `package` with the
          matching `daemon`. Null installs nothing. Linux-only: null off Linux.
        '';
      };

      command = lib.mkOption {
        type = lib.types.str;
        default =
          if pkgs.stdenv.hostPlatform.isLinux then
            "${lib.getExe' pkgs.systemd "loginctl"} lock-session"
          else
            "loginctl lock-session";
        defaultText = lib.literalExpression ''if pkgs.stdenv.hostPlatform.isLinux then "''${lib.getExe' pkgs.systemd "loginctl"} lock-session" else "loginctl lock-session"'';
        example = "loginctl lock-session";
        # The newline a Nix ``''`` string ends in is not part of the
        # command.
        apply = lib.removeSuffix "\n";
        description = ''
          The stable lock action: what the idle timeout runs, what the
          keymap's `Super+Escape` bind runs (see `keys-home.nix`) and
          what Lock in the bar's power menu runs, each through a shell, so
          double quotes and `&&` work. One line: a single quote or a
          newline inside it is refused. With `idle.enable` or
          `lock.enable` off nothing answers the default, so
          `Super+Escape` runs scoot's own `lock` action instead, unless
          you set a command here.
          To change the locker, set `idle.lock.daemon`, not this:
          `loginctl lock-session` starts whichever locker that names,
          and needs the profile's locker on (`idle.enable` and
          `lock.enable`). A command naming another locker needs that
          locker installed.
          Lid-close and manual locks share the default's path through
          logind, which the locker's `lock` event listens on. An
          absolute store path by default, so user units never depend on
          PATH; a bare `loginctl lock-session` works wherever logind
          does. Off Linux the default is that bare form (logind itself
          is Linux-only, so the store path would refuse evaluation).
        '';
      };
    };
  };

  config = lib.mkMerge [
    # The policy: its tools, its config file, and the unit that runs
    # it. Wanted by `scoot-session.target` -- scoot's own session scope
    # (started by the launcher past the display import, so the display
    # is there when swayidle starts) -- never the shared
    # `graphical-session.target`, which every other desktop reaches too
    # and would start this policy inside someone else's session.
    # Retried like the bar's unit rather than conditioned (a skipped
    # start is never retried).
    (lib.mkIf idle.enable {
      assertions = [
        {
          assertion = idle.package != null;
          message = ''
            programs.scoot.desktop.idle.enable is set but
            programs.scoot.desktop.idle.package is null: set it
            explicitly (apply the overlay, or point at a swayidle).
          '';
        }
        {
          assertion = idle.dimPackage != null;
          message = ''
            programs.scoot.desktop.idle.enable is set but
            programs.scoot.desktop.idle.dimPackage is null: set it
            explicitly.
          '';
        }
        {
          assertion = idle.offPackage != null;
          message = ''
            programs.scoot.desktop.idle.enable is set but
            programs.scoot.desktop.idle.offPackage is null: set it
            explicitly.
          '';
        }
        {
          assertion = idle.dimTimeout >= 0 && idle.lockTimeout >= 0 && idle.offTimeout >= 0;
          message = ''
            programs.scoot.desktop.idle timeouts are seconds of
            inactivity and must be 0 or more (0 disables that step).
          '';
        }
        {
          assertion = idle.dimTimeout == 0 || (idle.dimLevel >= 1 && idle.dimLevel <= 100);
          message = ''
            programs.scoot.desktop.idle.dimLevel is a brightness
            percent, 1 to 100: 0 would be a black panel on an unlocked
            session, which is what the screens-off step is for. (Only
            checked while the dim step is on: `dimTimeout = 0` leaves
            the level unread.)
          '';
        }
      ];

      home.packages =
        lib.optional (idle.package != null) idle.package
        ++ lib.optional (idle.dimPackage != null) idle.dimPackage
        ++ lib.optional (idle.offPackage != null) idle.offPackage
        ++ lib.optionals (idle.lock.enable && idle.lock.package != null) [
          idle.lock.package
          lockerScript
        ]
        ++ lib.optional (
          idle.mediaInhibit.enable && idle.mediaInhibit.package != null
        ) idle.mediaInhibit.package;

      xdg.configFile."swayidle/config".source = lib.mkIf toolsReady swayidleConfig;

      systemd.user.services.scoot-idle = lib.mkIf toolsReady {
        Unit = {
          Description = "scoot idle policy (swayidle: dim, lock, screens off)";
          PartOf = [ "scoot-session.target" ];
          After = [ "scoot-session.target" ];
          # New timeouts restart the daemon (it starts in milliseconds).
          X-Restart-Triggers = [ "${swayidleConfig}" ];
          # Unending retries, like the bar's unit (`StartLimitIntervalSec`
          # lives in `[Unit]`: systemd ignores it in `[Service]`).
          StartLimitIntervalSec = 0;
        };
        Service = {
          # `-w` waits for each command: the before-sleep lock is up
          # before logind sleeps (its delay inhibitor covers the wait).
          ExecStart = "${lib.getExe idle.package} -w -C ${swayidleConfig}";
          Restart = "on-failure";
          RestartSec = 2;
          # A start before the
          # compositor is up must retry, not die at the burst limit (a
          # broken config then logs every 2 s until fixed -- loud beats
          # silent).
        };
        Install.WantedBy = [ "scoot-session.target" ];
      };
    })

    # The inhibitor: its own unit beside the policy (no config file, so
    # no restart trigger -- a package change restarts the unit itself).
    (lib.mkIf (idle.enable && idle.mediaInhibit.enable) {
      assertions = [
        {
          assertion = idle.mediaInhibit.package != null;
          message = ''
            programs.scoot.desktop.idle.mediaInhibit.enable is set but
            programs.scoot.desktop.idle.mediaInhibit.package is null:
            set it explicitly.
          '';
        }
      ];

      systemd.user.services.scoot-audio-inhibit = lib.mkIf (idle.mediaInhibit.package != null) {
        Unit = {
          Description = "scoot idle inhibitor while audio plays";
          PartOf = [ "scoot-session.target" ];
          After = [ "scoot-session.target" ];
          # Unending retries (`StartLimitIntervalSec` lives in `[Unit]`:
          # systemd ignores it in `[Service]`).
          StartLimitIntervalSec = 0;
        };
        Service = {
          ExecStart = lib.getExe idle.mediaInhibit.package;
          Restart = "on-failure";
          RestartSec = 2;
        };
        Install.WantedBy = [ "scoot-session.target" ];
      };
    })

    # The locker's config file, beside the policy that runs it (kept in
    # its own element: with `lock.enable` off no locker file appears,
    # and the policy's lock lines stay out with it).
    (lib.mkIf (idle.enable && idle.lock.enable) {
      assertions = [
        {
          assertion = idle.lock.package != null;
          message = ''
            programs.scoot.desktop.idle.lock.enable is set but
            programs.scoot.desktop.idle.lock.package is null: set it
            explicitly (apply the overlay, or point at a locker that
            speaks the daemon's flags).
          '';
        }
        # A package set by hand beside the default daemon: before
        # scootlock was the default, `package = <a swaylock>` alone was
        # the right pairing. Now the locker script would run that
        # swaylock with `--ready-fd 3`, which it refuses (usage, exit 1),
        # so nothing would ever lock. A failed rebuild is safe; a session
        # that silently never locks is not.
        {
          assertion =
            idle.lock.daemon != "scootlock"
            || idle.lock.package == null
            || (idle.lock.package.meta.mainProgram or (lib.getName idle.lock.package)) == "scootlock";
          message = ''
            programs.scoot.desktop.idle.lock.package is set to a locker
            whose program is not `scootlock`, but
            programs.scoot.desktop.idle.lock.daemon is "scootlock" (the
            default since scootlock became the profile's locker): the
            lock would run it with scootlock's flags and never lock. Set
            `desktop.idle.lock.daemon = "swaylock-effects"` (or
            "swaylock") to keep a swaylock package, or drop the
            `package` override to use scootlock.
          '';
        }
      ];

      # swaylock's config, for the swaylock family only: scootlock
      # reads the look itself and has no config file to write.
      xdg.configFile."swaylock/config" = lib.mkIf (!scootlockDaemon) {
        source = swaylockConfig;
      };

      # `lock.settings` are swaylock keys: scootlock reads none of
      # them, so say so rather than drop them silently.
      warnings = lib.optional (scootlockDaemon && idle.lock.settings != { }) ''
        programs.scoot.desktop.idle.lock.settings is set, but daemon "scootlock" reads no swaylock settings: they are ignored. scootlock takes its colors and font from the look.
      '';
    })

    # The locker's PAM service, seen from the NixOS side when this
    # home configuration runs inside NixOS (invisible standalone): a
    # lock with no service of its name (`swaylock` for both swaylock
    # daemons, `scootlock` for scootlock) rejects every password (PAM
    # falls back to `other`, which denies everything). A warning, not
    # an assertion: the system side may simply not have switched yet,
    # and failing the home switch would strand a working session over
    # a service the next system switch provides. Linux-only, and only
    # while the lock itself is on, so a standalone setup (no
    # `osConfig`) or a non-Linux box stays quiet.
    (lib.mkIf (idle.enable && idle.lock.enable) {
      warnings =
        let
          service = if scootlockDaemon then "scootlock" else "swaylock";
          # The system side, if visible: `null` standalone (and in the
          # hermetic checks). `pamServices` is null there too -- and on
          # any `osConfig` without the NixOS PAM tree (standalone
          # home-manager provides no `security`), which reads as "not
          # NixOS" and stays quiet rather than warning falsely.
          osCfg = args.osConfig or (config._module.args.osConfig or null);
          pamServices =
            if osCfg == null then null else lib.attrByPath [ "security" "pam" "services" ] null osCfg;
          pamPresent = pamServices != null && pamServices ? ${service};
          # swaylock opens its PAM handle once at launch; scootlock
          # runs a whole PAM transaction per attempt, so a running
          # scootlock picks the service up at the next password.
          fix =
            if scootlockDaemon then
              "set `security.pam.services.scootlock = {};` on the system side (automatic with the scoot NixOS module). A running scootlock reads the service at its next password attempt."
            else
              "set `security.pam.services.swaylock = {};` on the system side (automatic with the scoot NixOS module), then restart any running locker: it reads PAM once at launch, so a service added later does not unlock a running lock.";
        in
        lib.optional (pkgs.stdenv.hostPlatform.isLinux && pamServices != null && !pamPresent) ''
          programs.scoot.desktop.idle.lock.enable is set with daemon "${idle.lock.daemon}", but the NixOS system has no `security.pam.services.${service}`: no password will ever unlock (PAM falls back to `other`, which denies everything). Fix: ${fix}
        '';
    })

    # The lock action's shape, wherever it renders (the swayidle
    # timeout line above, the keymap's `super+escape` bind): an
    # explicitly empty or whitespace-only value would run a no-op,
    # and a single quote would break out of the timeout line's
    # quoting and corrupt the config line. So would a newline: swayidle
    # reads its config by line, and exits on the quote left open.
    # (`builtins.match` returns null on no match, so the first
    # conjunct is false exactly for empty/blank strings.)
    (lib.mkIf lockCommandConsumed {
      assertions = [
        {
          assertion =
            builtins.match "^[[:space:]]*$" idle.lock.command == null
            && !lib.hasInfix "'" idle.lock.command
            && !lib.hasInfix "\n" idle.lock.command;
          message = ''
            programs.scoot.desktop.idle.lock.command is empty, blank
            or contains a single quote or a newline: set the full lock
            action to run on one line (e.g. `loginctl lock-session`).
          '';
        }
      ];
    })

    # The profile turns the policy on (each still individually
    # disable-able at plain priority, the way `session.enable` works on
    # the NixOS side). The lock and the inhibitor follow the policy, so
    # `idle.enable = false` alone turns everything off; one set on by hand
    # without the policy is still refused below.
    (lib.mkIf cfg.desktop.enable {
      programs.scoot.desktop.idle.enable = lib.mkDefault true;
      programs.scoot.desktop.idle.lock.enable = lib.mkDefault idle.enable;
      programs.scoot.desktop.idle.mediaInhibit.enable = lib.mkDefault idle.enable;
    })

    # Refusals that must fire whatever else is on (kept outside
    # `idle.enable` so they still fire then).
    (lib.mkIf idle.lock.enable {
      assertions = [
        {
          assertion = idle.enable;
          message = ''
            programs.scoot.desktop.idle.lock.enable needs
            programs.scoot.desktop.idle.enable: without the policy
            nothing listens for logind's Lock, and the locker would
            never start.
          '';
        }
      ];
    })
    (lib.mkIf idle.mediaInhibit.enable {
      assertions = [
        {
          assertion = idle.enable;
          message = ''
            programs.scoot.desktop.idle.mediaInhibit.enable needs
            programs.scoot.desktop.idle.enable: an inhibitor with no
            policy holds nothing off.
          '';
        }
      ];
    })
  ];
}
