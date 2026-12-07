# `programs.scoot.desktop.notifications` for home-manager: the daemon's
# user unit, its config, and the bar feed (DND state and unread count
# into the bar's `push` module). The option shapes live in
# `./desktop.nix` (shared with the NixOS side); the `package` default
# lives here because only this side has `pkgs`. See site/src/content/docs/desktop/notifications.md
# ("Notifications"). The scootnotify half lives in
# `./scootnotify-home.nix`, imported by the profile beside this file
# (an extra explicit import merges harmlessly).
{
  config,
  lib,
  pkgs,
  ...
}:

let
  cfg = config.programs.scoot;
  notif = cfg.desktop.notifications;

  # The daemon behind the slot: mako's unit, config and feed below run
  # only while it names mako (the escape hatch). By default
  # (`scootnotify`) this file manages
  # nothing (the package default below still follows the daemon, so
  # either side alone names the same daemon): `programs.scootnotify`
  # (imported by the profile beside this file) owns the unit, the file
  # and the D-Bus activation, and the bar's feed is the daemon's own
  # push, not this script.
  isMako = notif.daemon == "mako";

  # Whether the notification slot follows the live look (a look is set
  # and its target is on): the colors then come from the look fragment,
  # never from this evaluation.
  themeLook = import ../lib/look-shipped.nix { inherit lib; };
  themed = themeLook.themed cfg "notifications";

  # The bar's build, when its module is imported beside this one (the
  # `or {}` keeps this evaluating without it, the way `scootbar.nix`
  # reads the profile). The feed calls its CLI by absolute path then;
  # otherwise by name from PATH, tolerating a missing bar.
  barBin = (config.programs.scootbar or { }).finalPackage or null;
  scootbarBin = if barBin != null then lib.getExe barBin else "scootbar";

  # The feed: DND state (`makoctl mode`) and the unread count
  # (`makoctl list`, urgent when any is critical) into the bar's
  # `push` module -- the half the `scootnotify` pointer entry promises,
  # so swapping the daemon later changes nothing the user configured.
  # The per-state icons it sends (`unread` beside the count, `dnd`
  # while do-not-disturb is on) come from
  # `desktop.notifications.bar.icons`; `idle` is the bar's static icon
  # (see `./scootbar.nix`), so the idle payload names none -- it stays
  # `{text: ""}`. An empty icon means no icon for that state (the key
  # stays out of the payload: the bar refuses anything but exactly one
  # glyph per update).
  # `--watch` does an initial sync, then re-syncs on mako's own bus
  # signals, one JSON object per line (`busctl monitor --json=short`;
  # the two `--match` rules are OR'd, verified against systemd 261):
  # `PropertiesChanged` on mako's path (arrivals, dismissals,
  # timeouts and mode changes all emit one: `Notifications` and
  # `Modes` carry `EMITS_INVALIDATION` in mako v1.11.0's
  # `dbus/mako.c`) and `NameOwnerChanged` for the Notifications name
  # (a mako restart emits no `PropertiesChanged`, so without the
  # second match the feed would show stale DND/count until the next
  # event; losing the name clears the bar instead of leaving the
  # stale state). No polling, and no `on-notify` hook, so every mako
  # key stays overridable in `settings` without breaking the feed.
  # Shell-safe (single-quoted) for the `--arg` interpolation below, so
  # any one glyph survives the trip into `jq` whatever it quotes.
  iconUnreadArg = lib.escapeShellArg notif.bar.icons.unread;
  iconDndArg = lib.escapeShellArg notif.bar.icons.dnd;
  bridge = pkgs.writeShellApplication {
    name = "scoot-notify-sync";
    runtimeInputs = [
      notif.package
      pkgs.jq
      pkgs.systemdMinimal # for busctl
      pkgs.coreutils # for stdbuf
    ]
    ++ lib.optional (barBin != null) barBin;
    text = ''
      # Pushes $1 into the bar, saying nothing either way. Returns 0
      # on success, 1 with the daemon's refusal in `_push_err`.
      # Capturing the refusal (instead of letting the CLI print it)
      # is what keeps each failed sync to exactly one stderr line.
      _push_err=""
      push_payload() {
          _push_err="$(${scootbarBin} msg set notifications "$1" 2>&1)" && return 0
          return 1
      }

      # The one stderr line for a failed push, naming the real cause:
      # a module that is not placed (the user never added the
      # one-liner -- the bar is running, it just shows no such
      # module) vs a bar that is not running at all. Distinguishing
      # the two is the point: the old message blamed the bar for a
      # module the user had not placed yet.
      report_push_failure() {
          case "$_push_err" in
              *"is not placed"*)
                  echo "scoot-notify-sync: the bar shows no notifications module (add \"notifications\" to a bar list in programs.scootbar.settings -- see https://www.scoot.sh/desktop/#notifications); leaving it" >&2
                  ;;
              *)
                  echo "scoot-notify-sync: cannot reach the bar (''${_push_err:-the bar is not running}); leaving it" >&2
                  ;;
          esac
      }

      # mako is gone (its modes unreadable, or the bus name lost its
      # owner): clear the bar rather than leaving the stale DND/count
      # up. Exactly one stderr line either way -- a cleared bar says
      # so, a failed clear reports why the push failed, never both.
      mako_gone() {
          if push_payload '{"text":""}'; then
              echo "scoot-notify-sync: mako is not running, cleared the bar" >&2
          else
              report_push_failure
          fi
      }

      sync_now() {
          modes="$(makoctl mode 2>/dev/null)" || {
              mako_gone
              return 0
          }
          # One mode per line (or space-separated): normalize so the
          # match below needs no assumption about the separator.
          flat=" $(printf '%s' "$modes" | tr '[:space:]' ' ') "
          dnd=0
          case "$flat" in
              *" do-not-disturb "*) dnd=1 ;;
          esac
          list="$(makoctl list -j 2>/dev/null || printf '%s' '[]')"
          # A malformed list (never seen from mako itself) counts as
          # empty, never as a crash: under `errexit` an unguarded
          # `jq` here would exit the script, and
          # `Restart=on-failure` would respawn it into the same
          # failure every 2 s. One warning line, then the empty
          # state.
          bad_list=0
          n="$(printf '%s' "$list" | jq 'length' 2>/dev/null)" || { n=""; bad_list=1; }
          case "$n" in
              '''|*[!0-9]*) n=0; bad_list=1 ;;
          esac
          crit="$(printf '%s' "$list" | jq '[.[] | select(.urgency == 2)] | length' 2>/dev/null)" || { crit=""; bad_list=1; }
          case "$crit" in
              '''|*[!0-9]*) crit=0; bad_list=1 ;;
          esac
          if [ "$bad_list" = 1 ]; then
              echo "scoot-notify-sync: makoctl list printed malformed JSON; showing empty" >&2
          fi
          # Compact (`-c`): the payload travels as one `msg set`
          # argument, and stays one line wherever it is logged. The
          # state's icon rides along as a per-update `icon` (overriding
          # the module's static idle icon while set); an empty icon
          # leaves the key out, so that state shows no icon.
          payload="$(jq -c -n --argjson n "$n" --argjson dnd "$dnd" --argjson crit "$crit" \
              --arg icon_unread ${iconUnreadArg} --arg icon_dnd ${iconDndArg} \
              'def with_icon($i): if $i == "" then . else .icon = $i end;
               if $dnd == 1 then
                  ({text: (if $n > 0 then "DND \($n)" else "DND" end),
                    class: "muted",
                    tooltip: (if $n > 0 then "\($n) notifications held by do-not-disturb -- click to let them through" else "do-not-disturb is on -- click to let notifications through" end)} | with_icon($icon_dnd))
               elif $n > 0 then
                  ({text: "\($n)",
                    class: (if $crit > 0 then "urgent" else "normal" end),
                    tooltip: "\($n) notifications -- click to hold them with do-not-disturb"} | with_icon($icon_unread))
               else {text: ""} end')" || {
              echo "scoot-notify-sync: cannot build the bar payload; leaving the bar as it is" >&2
              return 0
          }
          [ -n "$payload" ] || return 0
          push_payload "$payload" || report_push_failure
      }

      if [ "''${1-}" = "--watch" ]; then
          sync_now
          # The matches filter server-side: only mako's own path and
          # the Notifications name wake this up. A re-sync is
          # idempotent, so a stray signal costs one cheap query, not
          # correctness. A monitor line that is not JSON (or names no
          # member) is skipped, never fatal. The `|| [ -n ... ]`
          # keeps a final line without its trailing newline (a
          # monitor cut mid-write, never the daemon itself, which
          # always terminates its lines).
          stdbuf -o0 -e0 busctl --user monitor --json=short --match "type='signal',interface='org.freedesktop.DBus.Properties',path='/fr/emersion/Mako'" --match "type='signal',interface='org.freedesktop.DBus',member='NameOwnerChanged'" 2>/dev/null | while IFS= read -r line || [ -n "$line" ]; do
              member="$(printf '%s' "$line" | jq -r '.member // empty' 2>/dev/null)" || continue
              [ -n "$member" ] || continue
              case "$member" in
                  PropertiesChanged)
                      path="$(printf '%s' "$line" | jq -r '.path // empty' 2>/dev/null)" || continue
                      [ "$path" = "/fr/emersion/Mako" ] && sync_now
                      ;;
                  NameOwnerChanged)
                      name="$(printf '%s' "$line" | jq -r '.payload.data[0] // empty' 2>/dev/null)" || continue
                      [ "$name" = "org.freedesktop.Notifications" ] || continue
                      new="$(printf '%s' "$line" | jq -r '.payload.data[2] // empty' 2>/dev/null)" || continue
                      if [ -n "$new" ]; then
                          sync_now
                      else
                          mako_gone
                      fi
                      ;;
              esac
          done
          echo "scoot-notify-sync: bus monitor ended" >&2
          exit 1
      else
          sync_now
      fi
    '';
  };

  # The generated mako config. Unthemed, it is the overlay layer (mako's
  # own default is `top`, which the compositor hides under fullscreen
  # windows), the user's `settings` (winning per key), and the
  # do-not-disturb section. Themed, the look's colors come from the
  # live look fragment instead (below): the config includes the
  # state link's `mako` file (rendered by `scoot look apply` from the
  # look's tokens through `scoot-look`'s mako renderer) ahead of your
  # own keys, and `makoctl reload` re-reads it on every swap. `include=` takes an absolute
  # path or a `~/` one (the only shapes mako 1.11.0 accepts); keys
  # after it win, so `settings` keeps winning per key. Before the first
  # apply the link dangles and mako would refuse to start, so
  # activation seeds the declared default look (see
  # `./look-leaves-seed.nix`). Only global keys are overridable in
  # `settings`.
  makoConfig =
    if themed then
      pkgs.writeText "mako-config" (
        lib.concatStringsSep "\n" (
          [
            "# Generated by programs.scoot.desktop.notifications -- see https://www.scoot.sh/desktop/#notifications."
            "# The look's colors live in the live look fragment, included first: your keys below win per key."
            "include=~/.local/state/scoot/look/mako"
          ]
          ++ lib.mapAttrsToList (name: value: "${name}=${value}") notif.settings
          ++ [
            "[mode=do-not-disturb]"
            "invisible=1"
          ]
        )
        + "\n"
      )
    else
      pkgs.writeText "mako-config" (
        lib.concatStringsSep "\n" (
          [
            "# Generated by programs.scoot.desktop.notifications -- see https://www.scoot.sh/desktop/#notifications."
          ]
          ++ lib.mapAttrsToList (name: value: "${name}=${value}") (
            ({
              layer = "overlay";
            })
            // notif.settings
          )
          ++ [
            "[mode=do-not-disturb]"
            "invisible=1"
          ]
        )
        + "\n"
      );

  # A null beside `enable` is the loud assertion below, not a throw
  # inside `getExe`: the same guard the idle policy uses, since
  # standalone evals collect assertions without enforcing them.
  toolsReady = notif.package != null;
  # The lean mako (no GTK stack -- see `notifications-mako.nix`),
  # shared with the NixOS side's default so either side alone names
  # the same daemon with the escape hatch. Guarded off Linux like the stock attribute it
  # wraps: `pkgs.mako` refuses evaluation there.
  leanMako = import ./notifications-mako.nix { inherit pkgs; };
in
{
  # Seeds the live look link before the first daemon start (the
  # leaf fragments below point at it; a dangling link refuses
  # mako and wob at startup). One shared module: importing it
  # four times evaluates once.
  imports = [ ./look-leaves-seed.nix ];
  options.programs.scoot.desktop.notifications = {
    # The tool below is Linux-only: its attribute exists on Darwin
    # but refuses evaluation when forced, so `or null` alone does not
    # save it (the Darwin `nix flake check` run reads every default).
    # Off Linux it defaults to null, which the assertion below
    # refuses loudly instead of installing nothing silently. Follows
    # `desktop.notifications.daemon`: the scootnotify build for the
    # default `"scootnotify"`, a lean mako for `"mako"`.
    package = lib.mkOption {
      type = lib.types.nullOr lib.types.package;
      default =
        if !pkgs.stdenv.hostPlatform.isLinux then
          null
        else if config.programs.scoot.desktop.notifications.daemon == "scootnotify" then
          (pkgs.scootnotify or null)
        else if pkgs ? mako then
          leanMako
        else
          null;
      defaultText = lib.literalExpression "if pkgs.stdenv.hostPlatform.isLinux then (pkgs.scootnotify or null for daemon scootnotify, leanMako for daemon mako) else null";
      description = ''
        The notification daemon package to run the slot from (must
        speak the daemon's flags and control command). Follows
        `desktop.notifications.daemon`: the scootnotify build for the
        default `"scootnotify"`, a lean mako without the GTK
        stack for `"mako"` (see `notifications-mako.nix`). Null installs
        nothing. Linux-only: null off Linux.
      '';
    };
  };

  config = lib.mkMerge [
    # The slot's own refusal: enabled with no daemon to run it, on
    # either daemon (the default follows `daemon`, so this fires only
    # when the follow-up found nothing: no overlay, no explicit
    # package).
    (lib.mkIf notif.enable {
      assertions = [
        {
          assertion = notif.package != null;
          message = ''
            programs.scoot.desktop.notifications.enable is set but
            programs.scoot.desktop.notifications.package is null (daemon "${notif.daemon}"): set
            it explicitly (apply the overlay, or point at a daemon for
            desktop.notifications.daemon).
          '';
        }
      ];
    })

    # The daemon's package on PATH (the binds call it by absolute
    # store path through the keymap, which names this package). Whichever
    # daemon `daemon` names: the unit and the config under it are the
    # daemon's own half (mako's below, scootnotify's in
    # `programs.scootnotify` beside this). Skipped while the scootnotify
    # module is enabled: it installs the same build (the profile always
    # imports it), and installing both would list the daemon twice.
    (lib.mkIf (notif.enable && toolsReady && !(config.programs.scootnotify.enable or false)) {
      home.packages = lib.optional (notif.package != null) notif.package;
    })

    # The mako push module's bar icons (one glyph or empty -- the bar
    # refuses anything else where it is drawn). Only mako renders them:
    # the bell draws its own and ignores `bar.icons`, so a value set
    # under scootnotify is left alone rather than refused for an option
    # that does nothing there. Switching to mako then refuses it, as the
    # bar would refuse it at startup.
    (lib.mkIf (notif.enable && isMako) {
      assertions = [
        {
          # The bar takes an update icon only as exactly one glyph (or
          # none: empty means no icon for that state). Anything else is
          # refused per update at runtime, so refuse it here instead.
          assertion = lib.all (import ./desktop.nix { inherit lib; }).isStateIcon [
            notif.bar.icons.idle
            notif.bar.icons.unread
            notif.bar.icons.dnd
          ];
          message = ''
            programs.scoot.desktop.notifications.bar.icons values are
            empty (no icon for that state) or exactly one glyph each
            (read only with daemon = "mako"):
            got idle=${notif.bar.icons.idle} unread=${notif.bar.icons.unread} dnd=${notif.bar.icons.dnd}.
          '';
        }
      ];
    })

    # The mako daemon: its package, its config file, and the unit that
    # runs it. Wanted by `scoot-session.target` -- scoot's own session
    # scope (started by the launcher past the display import, so the
    # display is there when the daemon starts) -- never the shared
    # `graphical-session.target`, which every other desktop reaches too
    # and would start this daemon inside someone else's session.
    # Retried like the bar's unit rather than conditioned (a skipped
    # start is never retried). Named `mako.service`, after
    # the daemon: mako ships a D-Bus activation file for
    # `org.freedesktop.Notifications` routing through
    # `SystemdService=mako.service`, so a `Notify` with the daemon
    # down starts this unit instead of failing -- and the `ExecStart`
    # below is what it runs. Only with `daemon = "mako"`.
    (lib.mkIf (notif.enable && isMako) {

      # The bridge runs from its store path in the feed unit below,
      # not from PATH: installing it would put a second copy of the
      # package set's shape into every profile user's profile for no
      # runtime need (a manual sync is `systemctl --user restart
      # scoot-notify-sync`).

      xdg.configFile."mako/config".source = lib.mkIf toolsReady makoConfig;

      systemd.user.services.mako = lib.mkIf toolsReady {
        Unit = {
          Description = "mako notification daemon (desktop.notifications)";
          PartOf = [ "scoot-session.target" ];
          After = [ "scoot-session.target" ];
          # A new config restarts the daemon (it starts in
          # milliseconds; `makoctl reload` would do, but a restart is
          # what the bar and idle units do).
          X-Restart-Triggers = [ "${makoConfig}" ];
          # Unending retries, like the bar's unit: `StartLimitIntervalSec`
          # lives here in `[Unit]` (systemd ignores it in `[Service]`).
          StartLimitIntervalSec = 0;
        };
        Service = {
          # D-Bus activation (`Type=dbus` plus the name): the unit is
          # started when claimed, and considered started once mako
          # owns the name.
          Type = "dbus";
          BusName = "org.freedesktop.Notifications";
          # Activation can arrive before the session reaches the
          # session target (a `Notify` in an early autostart): skip
          # cleanly then -- no restart -- and the next `Notify`
          # re-activates. The wanted-by below starts it with the
          # display in the common case.
          ExecCondition = "${lib.getExe' pkgs.bash "bash"} -c '[ -n \"$WAYLAND_DISPLAY\" ]'";
          ExecStart = "${lib.getExe notif.package}";
          ExecReload = "${lib.getExe' notif.package "makoctl"} reload";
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

    # The bar feed beside the daemon: an initial sync, then a sync per
    # mako bus signal. Kept in its own element (and its own unit): the
    # daemon stays up without it, and it stays quiet without the bar.
    # Only with `daemon = "mako"`: with `scootnotify` the daemon pushes
    # the same payload itself (see `programs.scootnotify`).
    (lib.mkIf (notif.enable && isMako && toolsReady) {
      systemd.user.services.scoot-notify-sync = {
        Unit = {
          Description = "desktop.notifications bar feed (DND + count into the bar)";
          PartOf = [ "scoot-session.target" ];
          After = [
            "scoot-session.target"
            "mako.service"
          ];
          # A new bridge restarts the feed.
          X-Restart-Triggers = [ "${bridge}" ];
          # Unending retries (`StartLimitIntervalSec` lives in `[Unit]`:
          # systemd ignores it in `[Service]`).
          StartLimitIntervalSec = 0;
        };
        Service = {
          ExecStart = "${bridge}/bin/scoot-notify-sync --watch";
          Restart = "on-failure";
          RestartSec = 2;
        };
        Install.WantedBy = [ "scoot-session.target" ];
      };
    })

    # The profile turns the daemon on (still individually
    # disable-able at plain priority, the way `session.enable` works on
    # the NixOS side).
    (lib.mkIf cfg.desktop.enable {
      programs.scoot.desktop.notifications.enable = lib.mkDefault true;
    })
  ];
}
