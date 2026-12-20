# scootgreet as greetd's greeter in a NixOS VM, wired into `nix flake
# check` as `checks.x86_64-linux.scootgreet-vm` (KVM: CI's runners have
# it). Two machines with `programs.scootgreet` and greetd as the module
# sets them up, nothing faked between greetd and the scripts:
#
# - `screen` runs the real scootgreet: the login screen comes up under
#   cage and is still up past its 15 s deadline (so its first frame came
#   in time), with no font warning in the journal and its look as a
#   copied file; then a person logs in through it, by keyboard, and the
#   session starts;
# - `broken` has a scootgreet that fails at once: the wrapper notes the
#   status in `/var/lib/scootgreet/fallback.log` and greetd's text login
#   takes over and starts the session; with `/var/lib/scootgreet`
#   read-only it still does.
#
# The session is a stand-in that marks who logged in, so no compositor is
# built for this.
{
  pkgs,
  lib,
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
  machine = package: {
    imports = [ scootgreetModule ];
    users.users.alice = {
      isNormalUser = true;
      password = "foobar";
    };
    services.displayManager.sessionPackages = [ sessionEntry ];
    programs.scootgreet = {
      enable = true;
      inherit package;
      fallbackSession = "${testSession}";
      settings = {
        # A typed name, so the keys below land in the username field.
        user-list = false;
        session = "test";
        fallback-session = "${testSession}";
      };
    };
    # cage needs a KMS device the default VGA does not give it (as
    # nixpkgs' own cage test).
    virtualisation.qemu.options = [ "-vga none -device virtio-gpu-pci" ];
  };
in
pkgs.testers.runNixOSTest {
  name = "scootgreet";
  nodes.screen = machine scootgreet;
  nodes.broken = machine failing;
  testScript = ''
    start_all()

    with subtest("the login screen comes up and stays past its deadline"):
        screen.wait_for_unit("greetd.service")
        screen.wait_until_succeeds("pgrep -u greeter -f 'scootgreet greet'", timeout=120)
        first = screen.succeed("pgrep -u greeter -f 'scootgreet greet'").split()
        screen.sleep(20)
        assert screen.succeed("pgrep -u greeter -f 'scootgreet greet'").split() == first, "the screen restarted"
        screen.fail("pgrep -x agreety")
        screen.fail("test -s /var/lib/scootgreet/fallback.log")
        screen.succeed("test -f /etc/scoot/look/greet.toml && test ! -L /etc/scoot/look/greet.toml")
        screen.succeed("grep -q '^font-file = \"/nix/store/.*DejaVuSans.ttf\"$' /etc/scoot/look/greet.toml")
        screen.fail("journalctl -b -t scootgreet | grep -i 'no font'")
        screen.screenshot("scootgreet-screen")

    with subtest("a login through the screen starts the session"):
        screen.send_chars("alice\n")
        screen.sleep(3)
        screen.send_chars("foobar\n")
        screen.wait_for_file("/tmp/session-alice", timeout=60)
        screen.succeed("pgrep -u alice -f scootgreet-test-session")

    with subtest("a supervisor that fails: noted, then a text login that starts the session"):
        broken.wait_for_unit("greetd.service")
        broken.wait_until_succeeds("pgrep -x agreety", timeout=60)
        broken.wait_until_succeeds("grep -q 'scootgreet-greeter: scootgreet session exited with status 1$' /var/lib/scootgreet/fallback.log")
        broken.wait_until_tty_matches("1", "login: ")
        broken.send_chars("alice\n")
        broken.wait_until_tty_matches("1", "Password: ")
        broken.send_chars("foobar\n")
        broken.wait_for_file("/tmp/session-alice", timeout=60)

    with subtest("with /var/lib/scootgreet read-only the text login still runs"):
        broken.succeed("mount --bind /var/lib/scootgreet /var/lib/scootgreet")
        broken.succeed("mount -o remount,bind,ro /var/lib/scootgreet")
        before = broken.succeed("wc -l < /var/lib/scootgreet/fallback.log").strip()
        broken.succeed("rm /tmp/session-alice")
        broken.succeed("systemctl restart greetd")
        broken.wait_until_succeeds("pgrep -x agreety", timeout=60)
        broken.send_chars("alice\n")
        broken.sleep(2)
        broken.send_chars("foobar\n")
        broken.wait_for_file("/tmp/session-alice", timeout=60)
        assert broken.succeed("wc -l < /var/lib/scootgreet/fallback.log").strip() == before, "a read-only log was written"
  '';
}
