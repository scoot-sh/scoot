# `programs.scootbar` for home-manager: the config file and the systemd
# user service. The options and the rendered file are in ./scootbar.nix;
# the NixOS side is ./scootbar-nixos.nix. See See site/src/content/docs/scootbar/index.md..
{
  config,
  lib,
  pkgs,
  ...
}:

let
  cfg = config.programs.scootbar;

  # Which session scope starts the unit. A bar the desktop profile
  # manages (`programs.scoot.desktop` beside this module, `bar.enable`
  # kept) starts in scoot's own session only (`scoot-session.target`,
  # started by the launcher past the display import) -- never the
  # shared `graphical-session.target`, which every other desktop
  # reaches too. A standalone bar stays a generic graphical-session
  # unit, the way other compositors run it.
  desktopProfile = ((config.programs.scoot or { }).desktop or { });
  sessionTarget =
    if (desktopProfile.enable or false) && (desktopProfile.bar.enable or true) then
      "scoot-session.target"
    else
      "graphical-session.target";

  # The profile's idle policy with its locker on: what makes
  # `idle.lock.command` lock anything. Each `or` keeps this evaluating
  # with the scoot module absent or without the idle options.
  idle = desktopProfile.idle or { };
  lockerOn = (idle.enable or false) && (idle.lock.enable or false);
in
{
  imports = [ ./scootbar.nix ];

  config = lib.mkIf cfg.enable {
    # The power menu's Lock row, hidden without a command: the lock action
    # the idle timeout and `Super+Escape` run, through a shell as the
    # idle policy runs it (the option is one string, the bar takes an argv
    # list). A priority below the user's, so a `lock-command` in
    # `settings.power` wins; their `rows` can still hide the row. Not on
    # the NixOS side: nothing there listens for the lock, and a Lock row
    # that locks nothing is worse than none.
    programs.scootbar.settings = lib.mkIf (cfg.powerPlaced && lockerOn) {
      power.lock-command = lib.mkOptionDefault [
        pkgs.runtimeShell
        "-c"
        idle.lock.command
      ];
    };

    home.packages = lib.optional (cfg.finalPackage != null) cfg.finalPackage;

    # The bar's default path, so `scootbar daemon` from a shell or an
    # autostart reads the same file the unit does, and `scootbar msg
    # reload` re-reads it.
    xdg.configFile."scoot/bar.toml".source = cfg.configFile;

    systemd.user.services.scootbar = lib.mkIf (cfg.systemd.enable && cfg.finalPackage != null) {
      Unit = {
        Description = "scootbar, the status bar";
        # Up with the session scope above (which a scoot session script
        # starts after importing WAYLAND_DISPLAY: site/src/content/docs/scootbar/index.md), and before what hosts a tray (`tray.target`, where the session
        # defines one; an ordering against an absent unit does nothing).
        PartOf = [ sessionTarget ];
        After = [ sessionTarget ];
        Before = [ "tray.target" ];
        # Retry for as long as the compositor is not there. systemd's default
        # burst limit (5 starts in 10 s) is not reached by a 2 s retry
        # (measured, scripts/scootbar-unit-test.sh S7, systemd 261), so this is insurance:
        # it keeps the retries unending if RestartSec is ever lowered.
        StartLimitIntervalSec = 0;
        # A new config restarts the bar (it starts in milliseconds).
        X-Restart-Triggers = [ "${cfg.configFile}" ];
      };
      Service = {
        ExecStart = "${lib.getExe cfg.finalPackage} daemon";
        # `on-failure`: a crash, or the compositor going away, brings it
        # back, and so does a start before WAYLAND_DISPLAY is imported (no
        # `ConditionEnvironment`: a skipped start is never retried);
        # `scootbar msg kill` and a stop stay stopped. Two seconds so a
        # compositor that is not up yet is not spun against.
        Restart = "on-failure";
        RestartSec = 2;
        # A bar button or a binding launches apps as the bar's children
        # (site/src/content/docs/scootbar/modules.md#pointer-input). With the default
        # `control-group` every restart of the bar (a config change, a
        # crash) would kill them with it; `process` stops only the bar.
        KillMode = "process";
      };
      Install.WantedBy = [ sessionTarget ];
    };
  };
}
