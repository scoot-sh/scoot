# scootgreet as greetd's greeter in NixOS VMs: `legacyPackages.x86_64-linux.scootgreet-vm`,
# built by CI's own scootgreet-nixos job (it needs KVM, and boots four
# VMs, so it stays out of `nix flake check`). Nothing faked between greetd
# and the scripts:
#
# - `afterglow`, the scoot desktop with `greeter.daemon = "scootgreet"` and
#   nothing else of the greeter's set (the default look, afterglow): the real login
#   screen comes up under cage and is still up past its 15 s deadline (so
#   its first frame came in time), wearing the look's backdrop and font
#   file, with no font line in the journal. With `user-list = false` and
#   a remembered state naming someone else, no name reaches the frame or
#   the journal; a person types their name and password, the session
#   starts, and the state gains only `last-session`;
# - `linen`, the same desktop in the other shipped look, for its picture;
# - `broken`, `programs.scootgreet` alone with a scootgreet that fails at
#   once: the wrapper notes the status in `/var/lib/scootgreet/fallback.log`
#   and greetd's text login takes over and starts the session; with
#   `/var/lib/scootgreet` read-only it still does;
# - `nofont`, `programs.scootgreet` alone with no font anywhere: the screen
#   says so in the journal, and stays up.
#
# The session is a stand-in that marks who logged in, so no session is
# started for real. The screenshots are in the build's output.
{
  pkgs,
  lib,
  nixosModule,
  scootgreetModule,
  scootgreet,
}:

let
  testSession = pkgs.writeShellScript "scootgreet-test-session" ''
    touch "/tmp/session-$(id -un)"
    exec sleep infinity
  '';
  sessionEntry =
    (pkgs.writeTextDir "share/wayland-sessions/test.desktop" ''
      [Desktop Entry]
      Name=Test
      Exec=${testSession}
      Type=Application
    '').overrideAttrs
      (old: {
        passthru = (old.passthru or { }) // {
          providedSessions = [ "test" ];
        };
      });
  failing = (pkgs.writeShellScriptBin "scootgreet" "exit 1").overrideAttrs (old: {
    meta = (old.meta or { }) // {
      mainProgram = "scootgreet";
    };
  });
  common = {
    users.users.alice = {
      isNormalUser = true;
      password = "foobar";
    };
    services.displayManager.sessionPackages = [ sessionEntry ];
    # cage needs a KMS device the default VGA does not give it (as
    # nixpkgs' own cage test).
    virtualisation.qemu.options = [ "-vga none -device virtio-gpu-pci" ];
  };
  standalone = package: extra: {
    imports = [
      scootgreetModule
      common
      extra
    ];
    programs.scootgreet = {
      enable = true;
      inherit package;
      fallbackSession = "${testSession}";
      settings = {
        session = "test";
        fallback-session = "${testSession}";
      };
    };
  };
  desktop = look: {
    imports = [
      nixosModule
      common
    ];
    programs.scoot = {
      enable = true;
      desktop.enable = true;
      # Null: the profile's own default look.
      look = lib.mkIf (look != null) look;
      greeter.enable = true;
      greeter.daemon = "scootgreet";
    };
    # Typed names only; the stand-in session for a login.
    programs.scootgreet.settings = {
      user-list = false;
      session = "test";
    };
    users.users.bob = {
      isNormalUser = true;
      password = "barfoo";
    };
    # What the screen remembers from before: bob signed in to "test". A
    # hidden list must neither show nor say his name, and a typed login
    # must add nothing but the machine's last session.
    systemd.services.scootgreet-remembered = {
      wantedBy = [ "greetd.service" ];
      before = [ "greetd.service" ];
      after = [ "systemd-tmpfiles-setup.service" ];
      serviceConfig.Type = "oneshot";
      script = ''
        printf 'last-user bob\nsession bob test\n' > /var/lib/scootgreet/state
        chown greeter:greeter /var/lib/scootgreet/state
        chmod 0600 /var/lib/scootgreet/state
      '';
    };
    virtualisation.memorySize = 2048;
  };
in
pkgs.testers.runNixOSTest {
  name = "scootgreet";
  enableOCR = true;
  nodes = {
    afterglow = desktop null;
    linen = desktop "linen";
    broken = standalone failing { };
    nofont = standalone scootgreet {
      programs.scootgreet.font = {
        package = null;
        family = "No Such Sans";
      };
      fonts.fontconfig.enable = false;
    };
  };
  testScript = ''
    import re
    from datetime import timedelta

    # The login screen and its supervisor, never cage: cage's own command
    # line holds "scootgreet greet" too.
    GREET = "^/nix/store/[^ ]*/bin/scootgreet greet "
    SUPERVISOR = "^/nix/store/[^ ]*/bin/scootgreet session "


    def pids(machine, pattern):
        _, out = machine.execute(f"pgrep -u greeter -f '{pattern}'")
        return sorted(out.split())


    def journal(machine):
        return machine.succeed("journalctl -b -t scootgreet -o cat")


    def screen_up(machine):
        machine.wait_for_unit("greetd.service")
        machine.wait_until_succeeds(f"pgrep -u greeter -f '{GREET}'", timeout=timedelta(seconds=120))
        screen, supervisor = pids(machine, GREET), pids(machine, SUPERVISOR)
        assert len(screen) == 1 and len(supervisor) == 1, f"screen {screen}, supervisor {supervisor}"
        # Past the supervisor's 15 s first-frame deadline.
        machine.sleep(timedelta(seconds=20))
        later = (pids(machine, GREET), pids(machine, SUPERVISOR))
        assert later == (screen, supervisor), (
            f"the screen restarted: screen {screen} then {later[0]}, supervisor {supervisor} then {later[1]}"
        )
        machine.fail("pgrep -x agreety")
        machine.fail("test -s /var/lib/scootgreet/fallback.log")


    start_all()

    for machine in (afterglow, linen):
        with subtest(f"{machine.name}: the login screen comes up, stays and wears the look"):
            screen_up(machine)
            machine.succeed("test -f /etc/scoot/look/greet.toml && test ! -L /etc/scoot/look/greet.toml")
            machine.succeed("grep -q '^font = \"Inter\"$' /etc/scoot/look/greet.toml")
            machine.succeed("grep -q '^font-file = \"/nix/store/[^\"]*/InterVariable.ttf\"$' /etc/scoot/look/greet.toml")
            image = machine.succeed("sed -n 's/^image = \"\\(.*\\)\"$/\\1/p' /etc/scoot/greet.toml").strip()
            assert image.endswith(".png"), f"backdrop: {image!r}"
            machine.succeed(f"test -s '{image}'")
            font_lines = re.findall(r"scootgreet: (?:no font|font:).*", journal(machine))
            assert not font_lines, f"font lines: {font_lines}"
            machine.wait_for_text(r"(?i)user ?name|sign ?in", timeout=timedelta(seconds=120))
            machine.screenshot(f"{machine.name}-login")

    with subtest("afterglow: no name on the screen or in the journal"):
        for text in afterglow.get_screen_text_variants():
            assert "bob" not in text.lower() and "alice" not in text.lower(), f"a name on the screen: {text!r}"
        named = re.findall(r".*(?:bob|alice).*", journal(afterglow))
        assert not named, f"a name in the journal: {named}"

    with subtest("afterglow: a typed login starts the session and remembers only the session"):
        # The screen keeps what is typed after a username for the plain
        # password prompt that follows (screen/flow.rs), so no wait between.
        afterglow.send_chars("alice\n")
        afterglow.send_chars("foobar\n")
        afterglow.wait_for_file("/tmp/session-alice", timeout=timedelta(seconds=60))
        # The stand-in session execs `sleep infinity` once it has marked.
        afterglow.succeed("pgrep -u alice -x sleep")
        state = afterglow.succeed("cat /var/lib/scootgreet/state")
        lines = [line for line in state.splitlines() if not line.startswith("#")]
        assert sorted(lines) == ["last-session test", "last-user bob", "session bob test"], f"state: {state!r}"

    with subtest("nofont: the screen says it has no font, and stays up"):
        screen_up(nofont)
        assert "scootgreet: no font" in journal(nofont), "no 'no font' line in the journal"

    with subtest("broken: the failure is noted, then a text login starts the session"):
        broken.wait_for_unit("greetd.service")
        broken.wait_until_succeeds("pgrep -x agreety", timeout=timedelta(seconds=60))
        broken.wait_until_succeeds("grep -q 'scootgreet-greeter: scootgreet session exited with status 1$' /var/lib/scootgreet/fallback.log")
        broken.wait_until_tty_matches("1", "login: ")
        broken.send_chars("alice\n")
        broken.wait_until_tty_matches("1", "Password: ")
        broken.send_chars("foobar\n")
        broken.wait_for_file("/tmp/session-alice", timeout=timedelta(seconds=60))

    with subtest("broken: with /var/lib/scootgreet read-only the text login still runs"):
        broken.succeed("systemctl stop greetd")
        broken.succeed("rm /tmp/session-alice")
        broken.succeed("mount --bind /var/lib/scootgreet /var/lib/scootgreet")
        broken.succeed("mount -o remount,bind,ro /var/lib/scootgreet")
        before = broken.succeed("wc -l < /var/lib/scootgreet/fallback.log").strip()
        # A clean console, so the prompts below are the new text login's.
        broken.succeed("printf '\\033c' > /dev/tty1")
        broken.succeed("systemctl start greetd")
        broken.wait_until_tty_matches("1", "login: ")
        broken.send_chars("alice\n")
        broken.wait_until_tty_matches("1", "Password: ")
        broken.send_chars("foobar\n")
        broken.wait_for_file("/tmp/session-alice", timeout=timedelta(seconds=60))
        after = broken.succeed("wc -l < /var/lib/scootgreet/fallback.log").strip()
        assert after == before, f"a read-only log was written: {before} then {after} lines"
  '';
}
