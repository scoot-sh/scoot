# A whole login with the programs written in Blood, in one NixOS VM:
# `legacyPackages.<system>.scoot-blood-vm`. Nothing between the keyboard and the
# desktop is made up: greetd runs Blood's login screen under cage, PAM checks the
# password, logind and the user's systemd carry the session, Blood's scoot draws
# on the VM's screen, and Blood's lock asks PAM through its own checker. Keys come
# from the VM's keyboard. The pictures are in the build's output.
#
# Not a `checks` entry: it boots a machine. It runs without KVM too, slowly
# (`slow`, for a host that has none), which changes only how long it waits.
{
  pkgs,
  lib,
  # The flake's own.
  nixosModules,
  packages,
  slow ? false,
}:

let
  patience = if slow then 900 else 90;
  password = "correct-horse-7";
  inherit (packages.${pkgs.stdenv.hostPlatform.system}) scootbar-blood scootlock-blood;
in
pkgs.testers.runNixOSTest {
  name = "scoot-blood";
  globalTimeout = if slow then 7200 else 1200;
  nodes.machine = {
    imports = [ nixosModules.scoot ];
    programs.scoot = {
      enable = true;
      blood.enable = true;
      desktop.enable = true;
      greeter.enable = true;
    };
    programs.scootgreet.settings.startup-timeout = lib.mkIf slow 600;
    users.users.alice = {
      isNormalUser = true;
      description = "Alice Liddell";
      inherit password;
    };
    environment.systemPackages = [
      pkgs.foot
      scootbar-blood
      scootlock-blood
    ];
    # What home-manager would write.
    systemd.tmpfiles.settings."20-alice" = {
      "/home/alice/.config".d.user = "alice";
      "/home/alice/.config/scoot".d.user = "alice";
      "/home/alice/.config/scoot/config.toml"."L+".argument = toString (
        pkgs.writeText "config.toml" ''
          [autostart]
          commands = ["spawn scootbar daemon", "spawn foot"]
        ''
      );
    };
    # All of a night but the sleep: what logind starts once nobody delays it
    # any more says what is to be seen then.
    systemd.services.systemd-suspend.serviceConfig.ExecStart = [
      ""
      (pkgs.writeShellScript "asleep" ''
        ${pkgs.util-linux}/bin/runuser -u alice -- env XDG_RUNTIME_DIR=/run/user/1000 /run/current-system/sw/bin/scoot msg locked > /tmp/asleep
      '')
    ];
    virtualisation.memorySize = 2048;
    virtualisation.cores = 2;
    # The screen's own driver from the start: taking card0 over from the
    # firmware's framebuffer while cage opens it ends in the text login too.
    boot.initrd.kernelModules = [
      "virtio_gpu"
      "virtio_input"
    ];
    # cage and scoot need a KMS device; the default one of an x86 VM has none.
    virtualisation.qemu.options = lib.mkIf pkgs.stdenv.hostPlatform.isx86_64 [
      "-vga none -device virtio-gpu-pci"
    ];
  };
  testScript = ''
    import json
    from datetime import timedelta

    PATIENCE = timedelta(seconds=${toString patience})
    PASSWORD = "${password}"
    GREET = "^/nix/store/[^ ]*-scootgreet/bin/scootgreet greet"
    alice = "runuser -u alice -- env XDG_RUNTIME_DIR=/run/user/1000 DBUS_SESSION_BUS_ADDRESS=unix:path=/run/user/1000/bus"


    def until(command):
        return machine.wait_until_succeeds(command, timeout=PATIENCE)


    def ask(words):
        return json.loads(machine.succeed(f"{alice} scoot msg {words}"))


    def greeter_up():
        machine.wait_for_unit("greetd.service", timeout=PATIENCE)
        until(f"pgrep -u greeter -f '{GREET}'")
        # The screen writes nothing when its first picture is up; the supervisor
        # gives up on one that never comes, and then agreety runs.
        machine.sleep(timedelta(seconds=${if slow then "60" else "5"}))
        machine.succeed(f"pgrep -u greeter -f '{GREET}'")
        machine.fail("pgrep -x agreety")


    began = 0
    try:
        with subtest("greetd shows Blood's login screen"):
            if ${if slow then "True" else "False"}:
                machine.wait_for_unit("multi-user.target", timeout=PATIENCE)
                machine.succeed("udevadm settle -t 300; test -e /dev/dri/card0")
                # Without KVM greetd is up before its keyboard and screen are, and the
                # text login has taken over, as it should: a fresh start for it.
                # What cage left behind when it ended for want of them is not counted.
                began = int(machine.succeed("systemctl stop greetd; sleep 5; date +%s"))
                machine.succeed("systemctl restart greetd")
            greeter_up()
            machine.succeed("readlink /proc/$(pgrep -u greeter -f '" + GREET + "' | head -1)/exe | grep scoot-blood")
            machine.screenshot("1-login")

        with subtest("PAM refuses a wrong password, and the screen stays"):
            machine.send_chars("wrong-battery\n")
            until("journalctl -b -u greetd | grep -q 'authentication failure'")
            machine.sleep(timedelta(seconds=${if slow then "30" else "4"}))
            machine.screenshot("2-refused")
            machine.succeed(f"pgrep -u greeter -f '{GREET}'")
            machine.fail("pgrep -u alice -f scoot-session")

        with subtest("the right one starts the session, and logind has it"):
            machine.send_chars(PASSWORD + "\n")
            until("pgrep -u alice -f bin/scoot-session")
            until(f"{alice} systemctl --user is-active scoot-session.target graphical-session.target")
            machine.succeed("readlink /proc/$(pgrep -u alice -f 'bin/scoot --tty' | head -1)/exe | grep scoot-blood")
            sessions = json.loads(machine.succeed("loginctl list-sessions --json=short"))
            mine = [s for s in sessions if s["user"] == "alice" and s["seat"] == "seat0"]
            assert len(mine) == 1, sessions
            assert ask("version")["version"] == "${(builtins.fromTOML (builtins.readFile ../Cargo.toml)).workspace.package.version}"

        with subtest("the bar and a terminal are on the screen"):
            until("pgrep -u alice -f 'scootbar daemon'")
            until(f"{alice} scoot msg windows | grep -q foot")
            machine.sleep(timedelta(seconds=${if slow then "30" else "3"}))
            machine.screenshot("3-desktop")

        with subtest("keys reach the terminal"):
            machine.send_chars("id -un > /tmp/typed\n")
            until("grep -qx alice /tmp/typed")

        with subtest("the lock takes the session, and only the password opens it"):
            machine.send_chars("scootlock; echo $? > /tmp/lock-exit\n")
            until(f"{alice} scoot msg locked | grep -q true")
            machine.sleep(timedelta(seconds=${if slow then "30" else "3"}))
            machine.screenshot("4-locked")
            machine.send_chars("wrong-battery\n")
            until("journalctl -b | grep 'scootlock' | grep -q 'authentication failure'")
            machine.sleep(timedelta(seconds=${if slow then "30" else "4"}))
            machine.screenshot("5-lock-refused")
            assert ask("locked")["locked"], "a wrong password opened the lock"
            machine.fail("test -e /tmp/lock-exit")
            machine.send_chars(PASSWORD + "\n")
            until("grep -qx 0 /tmp/lock-exit")
            assert not ask("locked")["locked"], "still locked"
            machine.screenshot("6-unlocked")

        with subtest("the session is locked before the machine sleeps, with nothing set up for it"):
            until("systemd-inhibit --list --no-pager | grep scoot | grep sleep | grep -q delay")
            machine.fail("pgrep -x swayidle")
            machine.succeed("systemctl suspend")
            until("grep -q true /tmp/asleep")
            assert ask("locked")["locked"], "awake, and open"
            until("pgrep -u alice -f bin/scootlock")
            until("systemd-inhibit --list --no-pager | grep scoot | grep sleep | grep -q delay")
            machine.sleep(timedelta(seconds=${if slow then "30" else "3"}))
            machine.screenshot("7-woken")
            machine.send_chars(PASSWORD + "\n")
            machine.wait_until_fails(f"{alice} scoot msg locked | grep -q true", timeout=PATIENCE)

        with subtest("logging out ends all of it and brings the login screen back"):
            machine.succeed(f"{alice} scoot msg action quit")
            machine.wait_until_fails("pgrep -u alice -f bin/scoot-session", timeout=PATIENCE)
            greeter_up()
            machine.fail("pgrep -u alice -f 'scootbar|bin/scoot --tty|foot'")
            state = machine.succeed("cat /var/lib/scootgreet/state")
            assert "last-user alice" in state and "scoot" in state, state
            machine.screenshot("8-login-again")

        with subtest("a login screen that is killed leaves a text login"):
            machine.succeed(f"pkill -9 -u greeter -f '{GREET}'")
            until("pgrep -x agreety")

        with subtest("no password in any log, nothing crashed"):
            journal = machine.succeed("journalctl -b -o cat --no-pager")
            for secret in (PASSWORD, "wrong-battery"):
                assert secret not in journal, f"{secret} is in the journal"
            machine.fail(f"coredumpctl list --no-pager --since=@{began}")
    except Exception:
        machine.screenshot("failed-here")
        raise
    finally:
        machine.execute("journalctl -b --no-pager -t scootgreet -t scoot-session -t greetd -t scoot -t scootlock -u greetd > /tmp/journal; journalctl -b --no-pager > /tmp/journal-all")
        machine.copy_from_machine("/tmp/journal")
        machine.copy_from_machine("/tmp/journal-all")
  '';
}
