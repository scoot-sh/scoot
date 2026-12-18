# `programs.scoot.desktop.keys` for home-manager: the shared keymap's
# `[binds]` plus the tools its hardware binds run. The option shapes
# live in `./desktop.nix` (shared with the NixOS side); the tool
# `package` defaults live here because only this side has `pkgs`. See
# site/src/content/docs/desktop/keys.md ("Hardware keys and desktop actions").
{
  config,
  options,
  lib,
  pkgs,
  ...
}:

let
  cfg = config.programs.scoot;
  keys = cfg.desktop.keys;

  # The desktop profile's shared option subtree and keymap table (the
  # combos live there, so this file cannot disagree with them), plus
  # the one helper that reads look-derived values.
  desktop = import ./desktop.nix { inherit lib; };
  themeLook = import ../lib/look-shipped.nix { inherit lib; };

  # A tool by absolute store path when its package is set, else by
  # bare name from PATH (off Linux, or a direct-module setup without
  # the overlay): a missing tool then fails quietly at runtime --
  # `State::spawn` warns and reports `false`, never wedging input --
  # so the binds are always safe to render.
  binOr = name: pkg: if pkg != null then "${lib.getExe' pkg name}" else name;

  brightnessCtl = binOr "brightnessctl" keys.brightnessPackage;
  wpctl = binOr "wpctl" keys.volumePackage;
  playerctl = binOr "playerctl" keys.mediaPackage;
  # The menu binary inside its package: scootlaunch's own build carries
  # bin/scootlaunch, everything else (fuzzel, the test stubs)
  # bin/fuzzel -- the contract the option descriptions name.
  menuExe =
    pkg:
    if (pkg.pname or (lib.getName pkg)) == "scootlaunch" then
      lib.getExe' pkg "scootlaunch"
    else
      lib.getExe' pkg "fuzzel";
  launcherBin =
    if cfg.desktop.launcher.package != null then
      menuExe cfg.desktop.launcher.package
    else if cfg.desktop.launcher.daemon == "scootlaunch" then
      "scootlaunch"
    else
      "fuzzel";
  # The daemon switch (see `desktop.nix`): with
  # `desktop.launcher.daemon = "fuzzel"` the binds run fuzzel
  # and every menu below speaks its `--dmenu` with the look's colors as
  # CLI flags; by default they run scootlaunch with no color flags (the
  # look arrives through the runtime layer, and the user's own file wins
  # per key -- see site/src/content/docs/scootlaunch/index.md).
  isScootLaunch = cfg.desktop.launcher.daemon == "scootlaunch";
  makoctl =
    if cfg.desktop.notifications.package != null then
      lib.getExe' cfg.desktop.notifications.package "makoctl"
    else
      "makoctl";
  # The notification daemon's control command: with
  # `desktop.notifications.daemon = "scootnotify"` the binds run
  # `scootnotify msg` (dismiss, DND toggle, restore) instead of
  # `makoctl`. The absolute path when the scootnotify module beside
  # this one names its build, bare name from PATH otherwise (same
  # fail-quiet contract as the other slot tools above).
  isScootNotify = cfg.desktop.notifications.daemon == "scootnotify";
  scootNotifyBin =
    let
      pkg = (config.programs.scootnotify or { }).finalPackage or null;
    in
    if pkg != null then lib.getExe pkg else "scootnotify";

  # The clipboard picker's tools: absolute when the clipboard child
  # names packages, bare otherwise (same fail-quiet contract as above).
  clip = cfg.desktop.clipboard;
  cliphistBin =
    if clip.managerPackage != null then lib.getExe' clip.managerPackage "cliphist" else "cliphist";
  wlCopyBin =
    if clip.wlClipboardPackage != null then
      lib.getExe' clip.wlClipboardPackage "wl-copy"
    else
      "wl-copy";
  fuzzelPickBin =
    if clip.menuPackage != null then
      menuExe clip.menuPackage
    else if isScootLaunch then
      "scootlaunch"
    else
      "fuzzel";
  scootBin = if cfg.package != null then lib.getExe' cfg.package "scoot" else "scoot";

  # The lock probe the picker embeds (`@SCOOT_BIN@` replaced, the way
  # `nixos.nix` substitutes the session units).
  clipboardGuard = builtins.replaceStrings [ "@SCOOT_BIN@" ] [ scootBin ] (
    builtins.readFile ./clipboard-guard.sh
  );

  # Extra cliphist flags for the picker's `list`/`decode` (a trailing
  # space when set, nothing when the default db stands -- kept as one
  # string with the space inside, so the call sites read plainly).
  clipboardDbFlags = lib.optionalString (clip.dbPath != null) "-db-path '${clip.dbPath}' ";

  # The picker's and the launcher's theme: the look's roles as
  # fuzzel CLI colors (opaque: fuzzel takes `rrggbbaa`), the same roles
  # the bar and the locker are themed from, shared through
  # `fuzzel-theme.nix` so the two menus read as one. Nothing without a
  # look (or opted out): fuzzel's own style stands. These flags are the
  # fallback: once a swap renders the live look's `fuzzel.ini`, both
  # scripts below read the same seven colors out of it at runtime
  # (`look-leaf.sh`), so an applied look newer than this evaluation
  # still themes the next launch -- while fuzzel keeps reading the
  # user's own config (no `--config`: that flag replaces it), with the
  # live colors layered over it as flags.
  fuzzelTheme = import ./fuzzel-theme.nix { inherit lib; };
  lookFuzzelIni = import ./look-state.nix "fuzzel.ini";
  lookLeafLib = builtins.readFile ./look-leaf.sh;
  clipboardThemed = themeLook.themed cfg "clipboard";
  clipboardThemeFlags = lib.optionalString clipboardThemed (fuzzelTheme (themeLook.lookFor cfg));
  launcherThemed = themeLook.themed cfg "launcher";
  launcherThemeFlags = lib.optionalString launcherThemed (fuzzelTheme (themeLook.lookFor cfg));

  # Clipboard picker: `cliphist` history through the launcher menu
  # back into the clipboard -- lines on stdin, selection on stdout (the
  # launcher slot's dmenu contract, which the launcher reuses). A
  # script because `[binds]` has no shell (whitespace-split,
  # no quoting): a pipeline is not expressible inline. Absolute tool
  # paths when the clipboard child names packages, bare names from PATH
  # otherwise (off Linux, or without the overlay): a missing tool then
  # fails quietly at runtime -- `State::spawn` warns and reports
  # `false`, never wedging input -- so the bind is always safe.
  #
  # Three guards, each load-bearing:
  # - locked: the compositor already suppresses every bind while locked;
  #   this covers a manual run (over ssh, say), refusing with a message
  #   instead of showing history behind the lock.
  # - cancel/empty: the menu exits nonzero on Escape (1 under
  #   scootlaunch, 2 under fuzzel's dmenu), and `--no-run-if-empty`
  #   fires on an empty history -- either must leave the clipboard alone,
  #   because `wl-copy` with empty stdin *clears* the selection.
  # - byte-exact restore: the decoded bytes travel through a temp file,
  #   never command substitution (which would strip trailing newlines and
  #   corrupt an entry copied with them, the common `echo | wl-copy` shape).
  # A pick wiped mid-flight (the lock landed between list and decode)
  # decodes to nothing and is dropped the same way.
  # The picker's menu invocation: with scootlaunch no color flags (the
  # look arrives through its own layer); with fuzzel the live look's
  # colors as CLI flags when a swap rendered them, else the eval-time
  # flags. No `--config` either way: that flag replaces the user's own
  # config, while flags layer only the seven colors over it.
  clipMenuSel =
    if isScootLaunch then
      ''sel="$(${cliphistBin} ${clipboardDbFlags}list | ${fuzzelPickBin} --dmenu --prompt='clipboard: ' --no-run-if-empty --only-match)" || exit 0''
    else
      ''
        # The live look's colors as CLI flags when a swap rendered them (next
        # launch), else the eval-time flags above. No `--config` either way:
        # that flag replaces the user's own config, while flags layer only
        # the seven colors over it.
        look_ini=${lookFuzzelIni}
        live_colors=$(scoot_fuzzel_look_flags "$look_ini") || live_colors=""
        # shellcheck disable=SC2086
        if [ -n "$live_colors" ]; then
          sel="$(${cliphistBin} ${clipboardDbFlags}list | ${fuzzelPickBin} --dmenu --prompt='clipboard: ' --no-run-if-empty --only-match $live_colors)" || exit 0
        else
          sel="$(${cliphistBin} ${clipboardDbFlags}list | ${fuzzelPickBin} --dmenu --prompt='clipboard: ' --no-run-if-empty --only-match${clipboardThemeFlags})" || exit 0
        fi'';
  clipboardPick = pkgs.writeShellScriptBin "scoot-clipboard-pick" ''
    ${lib.optionalString (!isScootLaunch) lookLeafLib}
    ${clipboardGuard}
    if ! clipboard_unlocked; then
      echo "scoot-clipboard-pick: the session is locked -- unlock to pick from history" >&2
      exit 1
    fi
    ${clipMenuSel}
    case "$sel" in
      "") exit 0 ;;
    esac
    tmp="$(mktemp)" || exit 1
    trap 'rm -f "$tmp"' EXIT INT TERM
    printf '%s\n' "$sel" | ${cliphistBin} ${clipboardDbFlags}decode >"$tmp" || exit 0
    [ -s "$tmp" ] || exit 0
    ${wlCopyBin} <"$tmp"
  '';

  # The launcher: the keymap's drun/run binds (XDG apps,
  # most-launched first, PATH executables on the run bind -- see
  # site/src/content/docs/desktop/launcher.md). With fuzzel a script
  # because the theme needs a shell beside the binary (the live look's
  # colors read out of its `fuzzel.ini` once a swap renders one, seven
  # eval-time colors as CLI flags before that -- the same ones the picker
  # above carries, one menu, one palette), and a
  # `[binds]` action gets no shell of its own. With scootlaunch the same
  # wrapper execs the binary with no color flags at all: the look arrives
  # through the layer, and the user's own file wins per key again, where
  # fuzzel's CLI flags beat it. Absolute launcher path when the
  # launcher child names a package (the one launcher the picker already
  # themes: same derivation, no second copy), bare name from PATH
  # otherwise, with the same fail-quiet contract as the picker above.
  # Extra args pass through (`"$@"`), which is what carries the run
  # bind's `--list-executables-in-path`.
  #
  # `--layer=overlay` rides along either way (accepted by both: fuzzel's
  # own default is `top`, which the
  # compositor hides under a fullscreen window (the mako lesson -- see
  # `notifications-home.nix`); `overlay` stays above it). Exclusive
  # keyboard is fuzzel's default and stays: nothing else takes keys
  # while the launcher is open (scootlaunch is always exclusive). No lock probe here (unlike the picker):
  # while locked no `[binds]` action fires at all, so these binds never
  # run behind the lock screen -- and a manual run only lists apps.
  launcherScript = pkgs.writeShellScriptBin "scoot-launcher" (
    if isScootLaunch then
      ''
        exec ${launcherBin} --layer=overlay "$@"
      ''
    else
      ''
        ${lookLeafLib}
        look_ini=${lookFuzzelIni}
        live_colors=$(scoot_fuzzel_look_flags "$look_ini") || live_colors=""
        # shellcheck disable=SC2086
        if [ -n "$live_colors" ]; then
          exec ${launcherBin} --layer=overlay $live_colors "$@"
        else
          exec ${launcherBin} --layer=overlay${launcherThemeFlags} "$@"
        fi
      ''
  );

  # Screenshot scripts: dated files into `~/Pictures` (`$HOME`
  # expands here, inside the script -- a `[binds]` action gets no
  # shell and no tilde). Absolute tool paths from the
  # `desktop-capture` child (bare names off Linux, or without the
  # overlay): a missing tool then fails quietly at runtime --
  # `State::spawn` warns and reports `false`, never wedging input --
  # so the binds are always safe to render. The region picker's dim,
  # border and selection follow the look (the same roles the chooser
  # carries), slurp's own style standing without one.
  capture = cfg.desktop.capture;
  grimBin = if capture.grimPackage != null then lib.getExe' capture.grimPackage "grim" else "grim";
  slurpBin =
    if capture.slurpPackage != null then lib.getExe' capture.slurpPackage "slurp" else "slurp";
  clipCopyBin =
    if capture.wlClipboardPackage != null then
      lib.getExe' capture.wlClipboardPackage "wl-copy"
    else
      "wl-copy";
  captureThemed = themeLook.themed cfg "capture";
  slurpRegionFlags =
    let
      look = themeLook.lookFor cfg;
      # Quoted: a bare `#rrggbb` would start a shell comment inside
      # the `"$(...)"` below and eat the closing paren.
      hashA = color: "'#${lib.removePrefix "#" color}ff'";
    in
    lib.optionalString captureThemed " -c ${hashA look.appearance.focus_ring_active_color} -s ${hashA look.barColors.accent}";

  # The lock action (`idle.lock.command`), through a shell as the idle
  # timeout and the bar's Lock row run it: as bind words, its quotes and
  # `&&` would reach the program as plain arguments.
  # Only where that locks something: the default asks logind, and the
  # profile's one listener is the idle policy with its lock on. Without it
  # the bind is scoot's own `lock`, which locks or logs why it cannot. A
  # command that was set always runs. If it asks logind all the same, the
  # script first says on stderr, which scoot logs, that the profile does
  # not answer: their own listener may, and nothing here can tell.
  idle = cfg.desktop.idle;
  lockCommandSet =
    options.programs.scoot.desktop.idle.lock.command.highestPrio < (lib.mkOptionDefault null).priority;
  lockerOn = idle.enable && idle.lock.enable;
  lockUnanswered =
    !lockerOn
    &&
      builtins.match ".*loginctl[[:space:]]([^;&|]*[[:space:]])?lock-session.*" idle.lock.command != null;
  lockUnansweredLine = "scoot-lock: nothing in the desktop profile answers \"loginctl lock-session\" while its locker is off, so this locks only if a listener of your own does. To use scoot's own lock, remove programs.scoot.desktop.idle.lock.command; to use the profile's locker, turn idle.enable and idle.lock.enable on.";
  lockAction = if lockerOn || lockCommandSet then "spawn ${lockScript}/bin/scoot-lock" else "lock";
  lockScript = pkgs.writeShellScriptBin "scoot-lock" (
    lib.optionalString lockUnanswered ''
      echo ${lib.escapeShellArg lockUnansweredLine} >&2
    ''
    + ''
      exec ${pkgs.runtimeShell} -c ${lib.escapeShellArg idle.lock.command}
    ''
  );

  captureOutput = pkgs.writeShellScriptBin "scoot-capture-output" ''
    d="$HOME/Pictures"
    mkdir -p "$d"
    if ${grimBin} "$d/scoot-$(date +%Y%m%d-%H%M%S).png"; then
      ${scootBin} msg toast screenshot "Screenshot saved" >/dev/null 2>&1 || true
    fi
  '';
  captureRegion = pkgs.writeShellScriptBin "scoot-capture-region" ''
    d="$HOME/Pictures"
    mkdir -p "$d"
    if ${grimBin} -g "$(${slurpBin}${slurpRegionFlags})" "$d/scoot-$(date +%Y%m%d-%H%M%S).png"; then
      ${scootBin} msg toast screenshot "Screenshot saved" >/dev/null 2>&1 || true
    fi
  '';
  captureClipboard = pkgs.writeShellScriptBin "scoot-capture-clipboard" ''
    # `wl-copy` exits 0 on empty stdin, so without pipefail a cancelled
    # picker (grim failing) still "succeeds" and toasts a copy that never
    # happened. The selection is checked too: an empty one is a cancel.
    set -o pipefail
    sel="$(${slurpBin}${slurpRegionFlags})" || exit 0
    [ -n "$sel" ] || exit 0
    if ${grimBin} -g "$sel" - | ${clipCopyBin}; then
      ${scootBin} msg toast clipboard "Screenshot copied" >/dev/null 2>&1 || true
    fi
  '';

  # The power-profile switch: `powerprofilesctl` by absolute store
  # path when the power child names its package, bare name from PATH
  # otherwise (off Linux, or without the overlay), with the same
  # fail-loud contract as the other slot scripts (a missing daemon
  # exits nonzero with usage, never silently). `cycle` rotates in
  # PPD's canonical order (power-saver, balanced, performance),
  # skipping whatever the daemon does not list: with no platform
  # driver it offers power-saver + balanced only (its placeholder),
  # so stepping to performance would fail there -- invisibly from
  # the keybind, which is why the skip lives in `cycle` while `set`
  # stays loud for terminal use. An unrecognized current profile (a
  # future fourth) lands on balanced rather than erroring. Every path
  # prints the resulting profile, so the keybind's effect is visible
  # in a terminal too. Rendered (like the bind below) only while the
  # profiles daemon is wanted (`profiles.enable`): a driverless box
  # can drop both entirely.
  pow = cfg.desktop.power;
  ppdBin =
    if pow.profiles.package != null then lib.getExe pow.profiles.package else "powerprofilesctl";
  powerProfileScript = pkgs.writeShellScriptBin "scoot-power-profile" ''
    ctl=${lib.escapeShellArg ppdBin}
    usage() { echo "usage: scoot-power-profile [status|set <profile>|cycle]" >&2; exit 2; }
    case "''${1:-status}" in
      status) exec "$ctl" get ;;
      set)
        case "''${2:-}" in
          performance|balanced|power-saver) exec "$ctl" set "$2" ;;
          *) usage ;;
        esac
        ;;
      cycle)
        current="$("$ctl" get)"
        offered="$("$ctl" list 2>/dev/null | sed -n 's/^[* ] *\(power-saver\|balanced\|performance\):.*/\1/p' | tr '\n' ' ')"
        [ -n "$offered" ] || offered="power-saver balanced performance"
        case "$current" in
          power-saver) order="balanced performance power-saver" ;;
          balanced) order="performance power-saver balanced" ;;
          performance) order="power-saver balanced performance" ;;
          *) order="balanced power-saver performance" ;;
        esac
        next=balanced
        for candidate in $order; do
          case " $offered " in
            *" $candidate "*) next="$candidate"; break ;;
          esac
        done
        "$ctl" set "$next" && "$ctl" get
        ;;
      *) usage ;;
    esac
  '';

  # The apps pickers' scripts: absolute when the apps child built
  # them (always, where that module is imported), bare names from
  # PATH otherwise (same fail-loud contract as the capture tools
  # above: a missing picker fails in the script, never wedging
  # input -- so the binds are always safe to render).
  appsScripts = cfg.desktop.apps.scripts or { };
  networkPickBin =
    if (appsScripts.network or null) != null then
      "${appsScripts.network}/bin/scoot-network-pick"
    else
      "scoot-network-pick";
  bluetoothPickBin =
    if (appsScripts.bluetooth or null) != null then
      "${appsScripts.bluetooth}/bin/scoot-bluetooth-pick"
    else
      "scoot-bluetooth-pick";

  # Whether a slot-gated bind's slot is on. Dotted for slots nested
  # one level (the apps pickers: `apps.network`, `apps.bluetooth`).
  slotOn = name: (lib.attrByPath (lib.splitString "." name) { } cfg.desktop).enable or false;

  # Whether the volume, brightness and mic-mute binds run through the
  # audio slot's OSD scripts (set the control AND show the OSD) or
  # call the tools directly (the control alone, silent): the slot on
  # Linux, where its scripts are installed. Off Linux the binds render
  # for the Linux box they deploy to, calling bare tool names.
  audioRouted = (cfg.desktop.audio.enable or false) && isLinux;
  audioScripts = cfg.desktop.audio.scripts;

  # A hardware bind: repeats while held and fires while locked (the
  # compositor's `[binds]` table form -- see
  # site/src/content/docs/scoot/keybindings.md#the-bind-grammar).
  # Exactly the volume, brightness and media binds opt into both: a held
  # key keeps stepping at the seat keyboard's own delay and rate, and the
  # keys keep working on the lock screen. Every other bind stays a plain
  # string: fire once, never locked (launcher, clipboard, lock and capture
  # must stay refused behind the lock screen).
  hwBind = action: {
    inherit action;
    repeat = true;
    allow_when_locked = true;
  };

  # One `[binds]` entry per enabled bind: the combo from the shared
  # table, the action built here. Slot-gated binds (launcher,
  # clipboard, notifications, capture, the apps pickers) render only
  # while their slot is enabled; the rest render with the keymap. A `false` flag
  # leaves that combo unbound; a value the user sets in
  # `settings.binds` wins per key (`mkDefault` below). The volume,
  # brightness and mic-mute binds run through the audio slot's scripts
  # while it is on (control plus OSD), bare tools otherwise. The
  # profile bind additionally needs the profiles daemon wanted
  # (`profiles.enable`): without it there is nothing to cycle.
  actions =
    let
      all = {
        brightnessUp = hwBind (
          if audioRouted then
            "spawn ${audioScripts.brightness}/bin/scoot-brightness up"
          else
            "spawn ${brightnessCtl} -e set +5%"
        );
        brightnessDown = hwBind (
          if audioRouted then
            "spawn ${audioScripts.brightness}/bin/scoot-brightness down"
          else
            "spawn ${brightnessCtl} -e set 5%-"
        );
        volumeUp = hwBind (
          if audioRouted then
            "spawn ${audioScripts.volume}/bin/scoot-volume sink-up"
          else
            "spawn ${wpctl} set-volume @DEFAULT_AUDIO_SINK@ 5%+"
        );
        volumeDown = hwBind (
          if audioRouted then
            "spawn ${audioScripts.volume}/bin/scoot-volume sink-down"
          else
            "spawn ${wpctl} set-volume @DEFAULT_AUDIO_SINK@ 5%-"
        );
        volumeMute = hwBind (
          if audioRouted then
            "spawn ${audioScripts.volume}/bin/scoot-volume sink-mute"
          else
            "spawn ${wpctl} set-mute @DEFAULT_AUDIO_SINK@ toggle"
        );
        micMute = hwBind (
          if audioRouted then
            "spawn ${audioScripts.volume}/bin/scoot-volume mic-mute"
          else
            "spawn ${wpctl} set-mute @DEFAULT_AUDIO_SOURCE@ toggle"
        );
        mediaPlay = hwBind "spawn ${playerctl} play-pause";
        mediaPause = hwBind "spawn ${playerctl} pause";
        mediaStop = hwBind "spawn ${playerctl} stop";
        mediaNext = hwBind "spawn ${playerctl} next";
        mediaPrev = hwBind "spawn ${playerctl} previous";
        lock = lockAction;
        launcher = "spawn ${launcherScript}/bin/scoot-launcher";
        launcherRun = "spawn ${launcherScript}/bin/scoot-launcher --list-executables-in-path";
        clipboard = "spawn ${clipboardPick}/bin/scoot-clipboard-pick";
        notifDismiss =
          if isScootNotify then "spawn ${scootNotifyBin} msg dismiss --all" else "spawn ${makoctl} dismiss";
        notifDnd =
          if isScootNotify then
            "spawn ${scootNotifyBin} msg dnd toggle"
          else
            "spawn ${makoctl} mode -t do-not-disturb";
        notifHistory =
          if isScootNotify then "spawn ${scootNotifyBin} msg restore" else "spawn ${makoctl} restore";
        powerProfile = "spawn ${powerProfileScript}/bin/scoot-power-profile cycle";
        captureOutput = "spawn ${captureOutput}/bin/scoot-capture-output";
        captureRegion = "spawn ${captureRegion}/bin/scoot-capture-region";
        captureClipboard = "spawn ${captureClipboard}/bin/scoot-capture-clipboard";
        network = "spawn ${networkPickBin} pick";
        bluetooth = "spawn ${bluetoothPickBin} pick";
      };
      wanted = lib.filterAttrs (
        name: _:
        (keys.binds.${name}.enable or true)
        && (desktop.keymap.${name}.slot == null || slotOn desktop.keymap.${name}.slot)
        && (name != "powerProfile" || pow.profiles.enable)
      ) all;
    in
    lib.mapAttrs' (name: action: lib.nameValuePair desktop.keymap.${name}.combo action) wanted;

  isLinux = pkgs.stdenv.hostPlatform.isLinux;

  # The tools the keymap's own binds run (brightness, volume,
  # media): installed beside the binds, each overridable through its
  # `package` beside this. Slot tools (fuzzel, mako, grim, slurp,
  # cliphist) arrive with their children; the scripts above name the
  # capture child's packages by absolute store path (bare names only
  # off Linux or without the overlay).
  ownTools =
    lib.optional (keys.brightnessPackage != null) keys.brightnessPackage
    ++ lib.optional (keys.volumePackage != null) keys.volumePackage
    ++ lib.optional (keys.mediaPackage != null) keys.mediaPackage;

  # The wrapper scripts, beside the binds that call them (Linux
  # only: bare `grim`/`slurp`/`cliphist` have no meaning on Darwin,
  # where the binds render as written for the Linux box they deploy
  # to and install nothing).
  slotScripts =
    lib.optional (slotOn "launcher") launcherScript
    ++ lib.optional (slotOn "clipboard") clipboardPick
    ++ lib.optional (slotOn "power" && pow.profiles.enable) powerProfileScript
    ++ lib.optional (slotOn "capture") captureOutput
    ++ lib.optional (slotOn "capture") captureRegion
    ++ lib.optional (slotOn "capture") captureClipboard;
in
{
  options.programs.scoot.desktop.keys = {
    # The tools below are Linux-only: their attributes exist on
    # Darwin but refuse evaluation when forced, so `or null` alone
    # does not save them (the Darwin `nix flake check` run reads
    # every default). Off Linux each defaults to null and the binds
    # above fall back to bare tool names, installing nothing.
    brightnessPackage = lib.mkOption {
      type = lib.types.nullOr lib.types.package;
      default = if isLinux then pkgs.brightnessctl or null else null;
      defaultText = lib.literalExpression "if pkgs.stdenv.hostPlatform.isLinux then pkgs.brightnessctl or null else null";
      description = ''
        The backlight tool the brightness binds run (`-e set
        <±n>%`, so low steps stay usable). Null calls it by bare
        name (the idle policy installs it beside this when it runs).
        Linux-only: null off Linux.
      '';
    };

    volumePackage = lib.mkOption {
      type = lib.types.nullOr lib.types.package;
      default = if isLinux then pkgs.wireplumber or null else null;
      defaultText = lib.literalExpression "if pkgs.stdenv.hostPlatform.isLinux then pkgs.wireplumber or null else null";
      description = ''
        The audio tool the volume and mute binds run (`wpctl`
        against the default sink and source; needs PipeWire
        running, which the future `desktop-audio-osd` child wires).
        Null calls it by bare name. Linux-only: null off Linux.
      '';
    };

    mediaPackage = lib.mkOption {
      type = lib.types.nullOr lib.types.package;
      default = if isLinux then pkgs.playerctl or null else null;
      defaultText = lib.literalExpression "if pkgs.stdenv.hostPlatform.isLinux then pkgs.playerctl or null else null";
      description = ''
        The MPRIS tool the media binds run (the bar's media module
        speaks the same protocol). Null calls it by bare name.
        Linux-only: null off Linux.
      '';
    };
  };

  config = lib.mkMerge [
    # The keymap: its binds into `[binds]` (each a `mkDefault` a
    # user value wins over), its tools and its slot scripts beside
    # them.
    (lib.mkIf keys.enable {
      programs.scoot.settings.binds = lib.mapAttrs (_: lib.mkDefault) actions;

      home.packages = ownTools ++ lib.optionals isLinux slotScripts;
    })

    # The profile turns the keymap on (each bind still individually
    # removable through `binds.<name>.enable`, the whole map through
    # `keys.enable = false`).
    (lib.mkIf cfg.desktop.enable {
      programs.scoot.desktop.keys.enable = lib.mkDefault true;
    })
  ];
}
