# A whole login with the programs written in Blood, in one NixOS VM:
# `legacyPackages.<system>.scoot-blood-vm`. Two tests, which Nix runs beside each
# other: `stays`, a session and its locks, and `ends`, how one ends and what comes
# after it. Nothing between the keyboard and the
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
  inherit (packages.${pkgs.stdenv.hostPlatform.system}) scootbar scootlock;
  test =
    part:
    pkgs.testers.runNixOSTest {
      name = "scoot-blood-${part}";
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
          pkgs.kbd
          pkgs.perl
          scootbar
          scootlock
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
        # any more says what is to be seen then, also in the journal.
        systemd.services.systemd-suspend.serviceConfig.ExecStart = [
          ""
          (pkgs.writeShellScript "asleep" ''
            said=$(${pkgs.util-linux}/bin/runuser -u alice -- env XDG_RUNTIME_DIR=/run/user/1000 /run/current-system/sw/bin/scoot msg locked)
            echo "$said" > /tmp/asleep
            echo "night: the machine would sleep now: $said"
            # The clock goes on meanwhile.
            [ ! -e /tmp/woken-at ] || date -u -s "$(cat /tmp/woken-at)"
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
        # The lock itself, not its password checker.
        LOCKER = "pgrep -u alice -x 'scootlock|.scootlock-wrap'"
        alice = "runuser -u alice -- env XDG_RUNTIME_DIR=/run/user/1000 DBUS_SESSION_BUS_ADDRESS=unix:path=/run/user/1000/bus"


        def until(command):
            """Waits for it, and says what there was instead."""
            try:
                return machine.wait_until_succeeds(command, timeout=PATIENCE)
            except Exception:
                for ask in (
                    command.replace("grep -q", "grep "),
                    "cat /sys/class/tty/tty0/active; loginctl list-sessions; loginctl show-seat seat0; loginctl show-session $(loginctl show-seat seat0 -p ActiveSession --value)",
                    f"{alice} timeout 5 scoot msg version; {alice} timeout 5 scoot msg windows; {alice} timeout 5 scoot msg locked",
                    "for p in $(pgrep -u alice -f -- --tty); do echo $p; ls -l /proc/$p/fd | grep /dev/; done",
                    "journalctl -b --no-pager -o short-precise -t scoot -t systemd-logind | tail -n 40",
                ):
                    machine.log(f"waited for '{command}' and saw, of '{ask}':\n{machine.execute(ask)[1]}")
                raise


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


        def night(n):
            """Falls asleep and wakes, but for the sleep itself."""
            machine.succeed(f"rm -f /tmp/asleep; echo 'night {n} begins' | systemd-cat -t night")
            machine.succeed("systemctl suspend")
            until("test -s /tmp/asleep")
            until("! systemctl is-active systemd-suspend.service && ! systemctl is-active sleep.target")


        def events(n):
            """What happened since that night began, in order, to the test's log too."""
            lines = machine.succeed("journalctl -b --no-pager -o short-precise | grep -E 'night|scoot|lock|logind|suspend|sleep'").splitlines(True)
            begin = max(i for i, x in enumerate(lines) if f"night {n} begins" in x)
            machine.log(f"night {n}, in order:\n" + "".join(lines[begin:]))
            return lines[begin:]


        def go(to):
            """To another terminal, by the keys that people press."""
            machine.send_key(f"ctrl-alt-f{to[3:]}")
            until(f"grep -qx {to} /sys/class/tty/tty0/active")


        def back(to):
            """The same, to scoot, and waits until it has its devices again."""
            said = "journalctl -b -o cat -t scoot | grep -c 'session activated'"
            times = int(machine.execute(said)[1])
            go(to)
            until(f"test $({said}) -gt {times}")
            until("test \"$(loginctl show-session $(loginctl show-seat seat0 -p ActiveSession --value) -p Name -p State --value | sort | xargs)\" = 'active alice'")


        def terminal(name):
            """What a program that had the terminal may leave behind."""
            return machine.succeed(
                f"stty -a -F /dev/{name}; kbd_mode -C /dev/{name}; "
                f"perl -e 'open F, \"/dev/{name}\"; ioctl(F, 0x4B3B, $x = \"\\0\" x 8); print \"graphics \", unpack(\"i\", $x), \"\\n\"'"
            )


        def place(lines, words):
            found = [i for i, x in enumerate(lines) if words in x]
            assert found, f"never said: {words}"
            return found[0]


        began = 0


        def fresh():
            """The first login screen of this machine."""
            global began
            if ${if slow then "True" else "False"}:
                machine.wait_for_unit("multi-user.target", timeout=PATIENCE)
                machine.succeed("udevadm settle -t 300; test -e /dev/dri/card0")
                # Without KVM greetd is up before its keyboard and screen are, and the
                # text login has taken over, as it should: a fresh start for it.
                # What cage left behind when it ended for want of them is not counted.
                began = int(machine.succeed("systemctl stop greetd; sleep 5; date +%s"))
                machine.succeed("systemctl restart greetd")
            greeter_up()


        def stays():
            with subtest("greetd shows Blood's login screen"):
                fresh()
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
                assert ask("version")["version"] == "${lib.trim (builtins.readFile ../VERSION)}"

            with subtest("the bar and a terminal are on the screen"):
                until("pgrep -u alice -f 'scootbar daemon'")
                until(f"{alice} scoot msg windows | grep -q foot")
                machine.sleep(timedelta(seconds=${if slow then "30" else "3"}))
                machine.screenshot("3-desktop")

            with subtest("keys reach the terminal"):
                machine.send_chars("id -un > /tmp/typed\n")
                until("grep -qx alice /tmp/typed")

            with subtest("another terminal and back, with the session as it was"):
                home = machine.succeed("cat /sys/class/tty/tty0/active").strip()
                go("tty3")
                machine.wait_until_tty_matches("3", "login: ")
                machine.send_chars("id -un > /tmp/leaked\n")
                machine.sleep(timedelta(seconds=${if slow then "30" else "3"}))
                machine.screenshot("3-text")
                back(home)
                machine.send_chars("id -un > /tmp/typed-back\n")
                until("grep -qx alice /tmp/typed-back")
                machine.fail("test -e /tmp/leaked")
                machine.screenshot("3-desktop-again")

            with subtest("asleep while another terminal has the screen: locked, and still so when back"):
                go("tty3")
                night("away")
                assert "true" in machine.succeed("cat /tmp/asleep"), "asleep, and open"
                events("away")
                back(home)
                assert ask("locked")["locked"], "back, and open"
                machine.sleep(timedelta(seconds=${if slow then "30" else "3"}))
                machine.screenshot("3-locked-back")
                machine.send_chars(PASSWORD + "\n")
                machine.wait_until_fails(f"{alice} scoot msg locked | grep -q true", timeout=PATIENCE)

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
                night(1)
                assert "true" in machine.succeed("cat /tmp/asleep"), "asleep, and open"
                assert ask("locked")["locked"], "awake, and open"
                until(LOCKER)
                until("systemd-inhibit --list --no-pager | grep scoot | grep sleep | grep -q delay")
                machine.sleep(timedelta(seconds=${if slow then "30" else "3"}))
                machine.screenshot("7-woken")
                log = events(1)
                asked = place(log, "locking with `scootlock")
                slept = place(log, "night: the machine would sleep now")
                assert asked < slept, "it slept before the lock was asked for"
                assert "locked without it" not in "".join(log), "the locker was too slow, or failed"
                machine.send_chars(PASSWORD + "\n")
                machine.wait_until_fails(f"{alice} scoot msg locked | grep -q true", timeout=PATIENCE)

            # Only in this machine, which is thrown away: its PAM has no file for the
            # lock any more, so no password could open it.
            with subtest("a locker that could not open the session again is not relied on, and it is said"):
                machine.succeed("rm /etc/pam.d/scootlock")
                said = machine.fail(f"{alice} scootlock --check")
                assert "PAM has no service" in said, said
                machine.succeed(f"{alice} scoot msg reload")
                until("journalctl -b | grep 'cannot lock the session' | grep -q 'PAM has no service'")
                machine.wait_until_fails("systemd-inhibit --list --no-pager | grep scoot | grep sleep | grep -q delay", timeout=PATIENCE)
                until("pgrep -u alice -f scootnotify")
                machine.sleep(timedelta(seconds=${if slow then "30" else "3"}))
                machine.screenshot("8-warned")
                night(2)
                assert "false" in machine.succeed("cat /tmp/asleep"), "locked with a locker that cannot open it"
                machine.sleep(timedelta(seconds=${if slow then "30" else "3"}))
                assert not ask("locked")["locked"], "locked after waking"
                machine.fail(LOCKER)
                events(2)
                machine.send_chars("id -un > /tmp/typed-again\n")
                until("grep -qx alice /tmp/typed-again")
                machine.screenshot("9-still-usable")

            with subtest("put right, it is relied on again"):
                machine.succeed("ln -s /etc/static/pam.d/scootlock /etc/pam.d/scootlock")
                machine.succeed(f"{alice} scoot msg reload")
                until("systemd-inhibit --list --no-pager | grep scoot | grep sleep | grep -q delay")
                until("journalctl -b | grep -q 'works again'")

            with subtest("a locker that is killed is replaced, and the session was never open"):
                machine.succeed(f"{alice} scoot msg lock --wait")
                first = machine.succeed(LOCKER).split()[0]
                machine.succeed(f"kill -9 {first}")
                assert ask("locked")["locked"], "killing the locker opened the session"
                until(f"{LOCKER} | grep -vx {first}")
                machine.sleep(timedelta(seconds=${if slow then "30" else "3"}))
                machine.screenshot("10-another-lock")
                machine.send_chars(PASSWORD + "\n")
                machine.wait_until_fails(f"{alice} scoot msg locked | grep -q true", timeout=PATIENCE)


        def ends():
            with subtest("a session, for the rest"):
                fresh()
                machine.send_chars(PASSWORD + "\n")
                until(f"{alice} systemctl --user is-active scoot-session.target graphical-session.target")
                until("pgrep -u alice -f 'scootbar daemon'")
                until(f"{alice} scoot msg windows | grep -q foot")

            with subtest("logging out ends all of it and brings the login screen back"):
                machine.succeed(f"{alice} scoot msg action quit")
                machine.wait_until_fails("pgrep -u alice -f bin/scoot-session", timeout=PATIENCE)
                greeter_up()
                machine.fail("pgrep -u alice -f 'scootbar|bin/scoot --tty|foot'")
                state = machine.succeed("cat /var/lib/scootgreet/state")
                assert "last-user alice" in state and "scoot" in state, state
                machine.screenshot("11-login-again")

            with subtest("a session started by hand gives its terminal back, also when it is killed"):
                go("tty4")
                machine.wait_until_tty_matches("4", "login: ")
                machine.send_chars("alice\n")
                machine.wait_until_tty_matches("4", "Password: ")
                machine.send_chars(PASSWORD + "\n")
                machine.send_chars("id -un > /tmp/typed-4\n")
                until("grep -qx alice /tmp/typed-4")
                machine.sleep(timedelta(seconds=${if slow then "10" else "1"}))
                before = terminal("tty4")
                assert "graphics 0" in before, before
                # Typed as "scoot", whatever stands before that.
                by_hand = "-u alice -f '^[^ ]*scoot[^ ]* --tty'"
                for how, end in (("quit", f"{alice} scoot msg action quit"), ("kill", f"pkill -9 {by_hand}")):
                    machine.send_chars("scoot --tty -- foot 2> /tmp/by-hand\n")
                    until(f"{alice} scoot msg windows | grep -q foot")
                    machine.sleep(timedelta(seconds=${if slow then "30" else "3"}))
                    machine.screenshot(f"12-by-hand-{how}")
                    assert "graphics 1" in terminal("tty4"), "it does not have the terminal"
                    machine.succeed(f"pgrep {by_hand}")
                    machine.succeed(end)
                    machine.wait_until_fails(f"pgrep {by_hand}", timeout=PATIENCE)
                    # Of one that was killed logind gives the terminal back, a moment later.
                    for _ in range(PATIENCE.seconds):
                        if "graphics 0" in terminal("tty4"):
                            break
                        machine.sleep(timedelta(seconds=1))
                    machine.send_chars(f"id -un > /tmp/after-{how}\n")
                    until(f"grep -qx alice /tmp/after-{how}")
                    machine.sleep(timedelta(seconds=${if slow then "10" else "1"}))
                    machine.screenshot(f"13-after-{how}")
                    after = terminal("tty4")
                    assert after == before, f"after {how}: {after} and before: {before}"
                machine.send_chars("exit\n")

            with subtest("the bar's clock follows the clock, a night and the zone"):
                machine.execute("systemctl stop systemd-timesyncd")
                machine.succeed("install -d -m 700 -o alice /run/clock")
                run = "systemd-run --uid alice -E XDG_RUNTIME_DIR=/run/clock -E SCOOT_SOCKET=/run/clock/ipc.sock -E HOME=/run/clock -E WAYLAND_DISPLAY=wayland-1"
                machine.succeed(f"{run} --unit clock-scoot env -u WAYLAND_DISPLAY $(which scoot) --headless --width 400 --height 60 --socket /run/clock/ipc.sock")
                until("test -S /run/clock/ipc.sock && test -S /run/clock/wayland-1")

                def shown():
                    machine.succeed("runuser -u alice -- env XDG_RUNTIME_DIR=/run/clock SCOOT_SOCKET=/run/clock/ipc.sock scoot msg screenshot --no-cursor --out /tmp/clock.png")
                    return machine.succeed("sha256sum < /tmp/clock.png")

                def soon(what, right, seconds=${if slow then "60" else "5"}):
                    """What is shown once it is right, long before a minute is over."""
                    for _ in range(seconds * 2):
                        now = shown()
                        if right(now):
                            return now
                        machine.sleep(timedelta(seconds=0.5))
                    machine.copy_from_machine("/tmp/clock.png")
                    raise AssertionError(f"the bar does not show {what}")

                bare = shown()
                machine.succeed("date -u -s '2027-03-10 11:11:02'")
                machine.succeed(f"{run} --unit clock-bar $(which scootbar) daemon --height 60 --font-size 40 --center clock --clock-format %H:%M")
                first = soon("a clock", lambda now: now != bare)
                machine.sleep(timedelta(seconds=2))
                first = shown()
                machine.succeed("date -u -s '2027-03-10 04:05:02'")
                early = soon("that the clock was set", lambda now: now != first)
                machine.succeed("date -u -s '2027-03-10 07:30:02'")
                late = soon("that it was set again", lambda now: now != early)
                machine.succeed("date -u -s '2027-03-10 04:05:02'")
                soon("what it did at that time", lambda now: now == early)
                machine.succeed("echo '2027-03-11 07:30:02' > /tmp/woken-at")
                night("clock")
                machine.succeed("rm /tmp/woken-at")
                soon("the time after the night", lambda now: now == late)
                # Only the zone changes: seen when the next minute begins, as in Rust.
                machine.succeed("date -u -s '2027-03-11 19:04:50'")
                soon("the evening", lambda now: now not in (early, late))
                machine.succeed("timedatectl set-timezone Asia/Tokyo")
                soon("the time in Tokyo", lambda now: now == early, ${if slow then "90" else "20"})
                machine.succeed("systemctl stop clock-bar clock-scoot")

            with subtest("a login screen that is killed leaves a text login"):
                machine.succeed(f"pkill -9 -u greeter -f '{GREET}'")
                until("pgrep -x agreety")


        try:
            ${part}()

            with subtest("no password in any log, nothing crashed"):
                journal = machine.succeed("journalctl -b -o cat --no-pager")
                assert "greetd" in journal
                for secret in (PASSWORD, "wrong-battery"):
                    assert secret not in journal, f"{secret} is in the journal"
                machine.fail(f"coredumpctl list --no-pager --since=@{began}")
        except Exception:
            machine.screenshot("failed-here")
            raise
        finally:
            machine.execute("journalctl -b --no-pager -t scootgreet -t scoot-session -t greetd -t scoot -t scootlock -t night -u greetd -u systemd-suspend > /tmp/journal; journalctl -b --no-pager > /tmp/journal-all")
            machine.copy_from_machine("/tmp/journal")
            machine.copy_from_machine("/tmp/journal-all")
      '';
    };
  tests = lib.genAttrs [ "stays" "ends" ] test;
in
# The pictures of both, and each test by its name in `tests`.
pkgs.symlinkJoin {
  name = "scoot-blood-vm";
  paths = lib.attrValues tests;
  passthru = { inherit tests; };
}
