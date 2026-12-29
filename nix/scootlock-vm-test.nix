# scootlock and the session's own screen reader in a NixOS VM:
# `legacyPackages.x86_64-linux.scootlock-vm`, built by CI's
# blood-packages job on x86-64 (it needs KVM, so it stays out of `nix flake
# check`). One machine, nothing faked between the lock screen and the
# screen reader:
#
# - alice's own session: her user manager (lingering) and its session
#   bus, the real at-spi2 bus and registry (`services.gnome.at-spi2-core`),
#   speech-dispatcher, and a headless scoot (no GPU, no seat) as her
#   compositor;
# - a libatspi client (nix/lib/atspi-client.nix) listening on her
#   accessibility bus, and the real Orca, started in her session before
#   the lock, as a user's screen reader is;
# - scootlock locks the session and checks through PAM's `scootlock`
#   service. The client finds its tree (the window, the user's name, the
#   focused password field, no button), listed once, hears the window
#   activated and the field focused, one mask (●) inserted per password
#   key, and a wrong password's refusal spoken without focus moving.
#   Orca's debug log (in the build's output) shows Orca saying the
#   password field, echoing each key as ●, and the refusal, and never a
#   typed password. The right password unlocks (exit 0), and
#   scoot says the session is unlocked.
# - Then with no screen reader running: Super+Alt+S on the lock screen
#   starts Orca (installed, so no setting is needed; `lock.toml` only
#   points its debug log somewhere) in a scope of its own, and Orca says
#   the password field. The key twice at once stops it and starts a new
#   one once it has ended. The reader keeps running after the unlock and
#   after the unit that ran the lock has ended. With `key = false` in
#   `lock.toml`, the key starts nothing.
{
  pkgs,
  lib,
  scoot,
  scootlock,
}:

let
  atspiClient = import ./lib/atspi-client.nix { inherit pkgs; };
  orcaDebug = "/tmp/orca-debug.log";
  # The log of the Orca Super+Alt+S starts from the lock screen.
  lockOrcaDebug = "/tmp/orca-lock.log";
  lockToml = "/home/alice/.config/scoot/lock.toml";
  uid = 1000;
  runtime = "/run/user/${toString uid}";
in
pkgs.testers.runNixOSTest {
  name = "scootlock";
  nodes.machine = {
    users.users.alice = {
      isNormalUser = true;
      inherit uid;
      description = "Alice Liddell";
      password = "foobar";
      # Her user manager and session bus from boot, with no login.
      linger = true;
    };
    security.pam.services.scootlock = { };
    services.gnome.at-spi2-core.enable = true;
    services.speechd.enable = true;
    fonts.packages = [ pkgs.inter ];
    environment.systemPackages = [
      scoot
      scootlock
      pkgs.orca
    ];
    # The compositor's config: none, the defaults.
    environment.etc."scoot-vm/config.toml".text = "";
    # alice's lock.toml for the Super+Alt+S subtests. Orca needs no
    # setting to start; this only gives it a debug log of its own.
    environment.etc."scoot-vm/lock-reader.toml".text = ''
      [screen-reader]
      command = ["orca", "--debug-file=${lockOrcaDebug}"]
    '';
    environment.etc."scoot-vm/lock-off.toml".text = ''
      [screen-reader]
      key = false
      command = ["orca", "--debug-file=${lockOrcaDebug}"]
    '';
    virtualisation.memorySize = 2048;
  };
  testScript = ''
    import json
    import re
    import time
    from datetime import timedelta

    alice = "runuser -u alice -- env XDG_RUNTIME_DIR=${runtime} DBUS_SESSION_BUS_ADDRESS=unix:path=${runtime}/bus"
    scoot = "${lib.getExe scoot}"
    client = "${atspiClient}"


    def as_alice(command):
        return machine.succeed(f"{alice} {command}")


    def heard():
        text = machine.succeed("cat /tmp/heard.jsonl || true")
        return [json.loads(line) for line in text.splitlines() if line.strip()]


    def wait_heard(what, want, since=0):
        def found(last_try):
            events = heard()[since:]
            if last_try:
                machine.log(f"never heard {what}: {events}")
            return any(want(event) for event in events)

        retry(found, timeout=timedelta(seconds=60))


    def speaking(log="${orcaDebug}"):
        # Orca's debug log, one line per utterance it sends speech-dispatcher.
        text = machine.succeed(f"cat {log} || true")
        return [line for line in text.splitlines() if "SPEECH DISPATCHER: Speaking '" in line]


    def says(what, since, log="${orcaDebug}"):
        """Waits for Orca to say `what` (a regex) after line `since`."""

        def said(last_try):
            lines = speaking(log)[since:]
            if last_try:
                machine.log("\n".join(lines) or f"Orca said nothing since line {since}")
            return any(re.search(what, line) for line in lines)

        retry(said, timeout=timedelta(seconds=60))
        return len(speaking(log))


    def lock_screen_orca():
        """The live processes in the lock screen's reader scopes. Not by
        name or command line: Orca rewrites its process title."""
        out = machine.succeed("grep -l 'app-scootlock-screenreader-' /proc/[0-9]*/cgroup 2>/dev/null || true")
        pids = []
        for path in out.split():
            pid = path.split("/")[2]
            state = machine.execute(f"awk '{{print $3}}' /proc/{pid}/stat")[1].strip()
            if state and state != "Z":
                pids.append(pid)
        return pids


    def lock(tag):
        """Locks from a unit of its own, as an idle daemon's service does:
        when scootlock exits the unit ends and everything left in its
        cgroup is stopped, so a reader that survives it lives in a scope
        of its own."""
        as_alice(
            f"systemd-run --user --unit=lock-{tag} {session} "
            "--setenv=PATH=/run/current-system/sw/bin -- ${pkgs.runtimeShell} -c "
            f"'${lib.getExe scootlock} --ready-fd 3 3>/tmp/lock-ready-{tag}; echo $? > /tmp/lock-exit-{tag}'"
        )
        machine.wait_until_succeeds(f"test -s /tmp/lock-ready-{tag}", timeout=timedelta(seconds=60))
        assert locked(), f"{tag}: not locked"


    def unlock(tag):
        as_alice(f"{scoot} msg type foobar")
        as_alice(f"{scoot} msg key Return")
        machine.wait_until_succeeds(f"grep -qx 0 /tmp/lock-exit-{tag}", timeout=timedelta(seconds=60))
        assert not locked(), f"{tag}: still locked after scootlock exited 0"


    def locked():
        out = machine.execute(f"{alice} {scoot} msg locked")[1]
        return json.loads(out)["locked"]


    machine.wait_for_unit("multi-user.target")
    machine.wait_for_unit("user@${toString uid}.service")
    machine.wait_until_succeeds("test -S ${runtime}/bus", timeout=timedelta(seconds=60))

    # Orca's log goes to the build log and the output whatever happens: on a
    # failure the output is thrown away, and the build log is what is left.
    try:
        with subtest("the session: a headless scoot, the accessibility bus, a listener and Orca"):
            as_alice(f"systemd-run --user --unit=scoot-headless -- {scoot} --headless --outputs 1 --config /etc/scoot-vm/config.toml")
            machine.wait_until_succeeds("test -S ${runtime}/scoot.sock", timeout=timedelta(seconds=60))
            display = machine.succeed("cd ${runtime} && ls | grep -E '^wayland-[0-9]+$' | head -n1").strip()
            assert display, "scoot made no Wayland socket"
            session = f"--setenv=WAYLAND_DISPLAY={display} --setenv=XDG_SESSION_TYPE=wayland"
            a11y_bus = as_alice("busctl --user call org.a11y.Bus /org/a11y/bus org.a11y.Bus GetAddress")
            machine.log(a11y_bus)
            # The keys on the accessibility bus, for a failure to show: what
            # the lock screen hands the registry and what the registry hands
            # Orca.
            address = a11y_bus.split('"')[1]
            as_alice(
                f"systemd-run --user --unit=a11y-monitor -- ${pkgs.runtimeShell} -c "
                f"'${pkgs.dbus}/bin/dbus-monitor --address {address} > /tmp/a11y-monitor.log 2>&1'"
            )
            as_alice(f"systemd-run --user --unit=listener -- {client} listen /tmp/heard.jsonl")
            wait_heard("the listener", lambda e: e["type"] == "listening")
            # Not --unit=orca: the Orca package ships its own orca.service.
            as_alice(f"systemd-run --user --unit=orca-reader {session} -- ${lib.getExe pkgs.orca} --debug-file=${orcaDebug}")
            machine.wait_until_succeeds("test -s ${orcaDebug}", timeout=timedelta(seconds=60))

            # Orca says its own start-up lines first; wait for them to settle.
            def settled(last_try):
                before = len(speaking())
                machine.sleep(timedelta(seconds=2))
                return before > 0 and len(speaking()) == before

            retry(settled, timeout=timedelta(seconds=60))
            assert not locked(), "locked before scootlock ran"

        with subtest("scootlock locks, and the screen reader finds its tree"):
            mark = len(speaking())
            marked = len(heard())
            started = time.monotonic()
            as_alice(
                f"systemd-run --user --unit=lock {session} -- ${pkgs.runtimeShell} -c "
                "'${lib.getExe scootlock} --ready-fd 3 3>/tmp/lock-ready; echo $? > /tmp/lock-exit'"
            )
            machine.wait_until_succeeds("test -s /tmp/lock-ready", timeout=timedelta(seconds=60))
            machine.log(f"the lock screen was up {time.monotonic() - started:.2f} s after systemd-run")
            assert locked(), "scoot does not say the session is locked"

            # What is typed there is in no core dump of either, and no other of
            # alice's programs may read their memory: the kernel then gives what
            # is in /proc/PID to root.
            for name in ["scootlock", "scootlock-check"]:
                pid = machine.wait_until_succeeds(f"pgrep -u alice -x {name}", timeout=timedelta(seconds=10)).split()[0]
                limit = machine.succeed(f"grep '^Max core file size' /proc/{pid}/limits").split()
                assert limit[4:6] == ["0", "0"], f"{name} may leave a core: {limit}"
                owner = machine.succeed(f"stat -c %U /proc/{pid}/mem").strip()
                assert owner == "root", f"{owner} may read the memory of {name}"

            def walked(last_try):
                out = as_alice(f"{client} walk scootlock").strip()
                if last_try:
                    machine.log(f"the tree: {out}")
                return out != "null" and any(n["role"] == "password text" and n["focused"] for n in json.loads(out))

            retry(walked, timeout=timedelta(seconds=60))
            tree = json.loads(as_alice(f"{client} walk scootlock"))
            machine.log(json.dumps(tree, indent=1))
            roles = [(n["role"], n["name"]) for n in tree]
            assert ("frame", "Lock screen") in roles, roles
            assert ("heading", "Alice Liddell") in roles, roles
            field = next(n for n in tree if n["role"] == "password text")
            assert field["name"] == "Password" and field["focused"], field
            assert field["description"] == "Type your password to unlock", field
            assert not any(n["role"] == "push button" for n in tree), roles
            assert not any(n["text"] for n in tree), "a node offers text nothing typed"
            # Registered once: one lock screen, one application.
            listed = as_alice(f"{client} count scootlock").strip()
            assert listed == "1", f"the desktop lists the lock screen {listed} times"
            assert all(n["showing"] for n in tree), tree
            wait_heard(
                "the lock screen's window activated",
                lambda e: e["type"] == "window:activate" and e.get("name") == "Lock screen",
                marked,
            )
            wait_heard(
                "the password field focused",
                lambda e: e["type"] == "object:state-changed:focused" and e.get("role") == "password text" and e["detail1"] == 1,
                marked,
            )

        with subtest("Orca, already running in the session, says the password field"):
            mark = says(r"Speaking '[^']*\bPassword\b", mark)

        with subtest("a wrong password: each key is echoed as a dot, the refusal is spoken, focus stays"):
            marked = len(heard())

            def inserted():
                return "".join(
                    e.get("data", "")
                    for e in heard()[marked:]
                    if e["type"] == "object:text-changed:insert" and e.get("role") == "password text"
                )

            def echoes():
                return sum("Speaking '\u25cf'" in line for line in speaking()[mark:])

            # Each key at a person's pace, as GTK's password entry has Orca
            # echo it: its mask, never itself.
            for typed, key in enumerate("orca-heard-7", start=1):
                as_alice(f"{scoot} msg type {key}")

                def echoed(last_try):
                    if last_try:
                        machine.log("\n".join(speaking()[mark:]) or f"Orca said nothing since line {mark}")
                        machine.log(f"the field said {inserted()!r}")
                        machine.log(machine.succeed("grep -n -A12 -E 'DeviceEvent|Keystroke' /tmp/a11y-monitor.log | tail -n 300 || true"))
                        wanted = ("AXDeviceManager", "INPUT EVENT", "KEYBOARD", "key watcher", "Insertion", "Reason for")
                        log = machine.succeed("cat ${orcaDebug} || true")
                        machine.log("\n".join([line for line in log.splitlines() if any(w in line for w in wanted)][-200:]))
                    return echoes() >= typed and inserted() == "\u25cf" * typed

                retry(echoed, timeout=timedelta(seconds=30))
            field = next(n for n in json.loads(as_alice(f"{client} walk scootlock")) if n["role"] == "password text")
            assert field["text"] == "\u25cf" * len("orca-heard-7"), field
            # Backspace takes the last dot off, and Orca says the dot it
            # took, as it does for any password field.
            typed = echoes()
            as_alice(f"{scoot} msg key BackSpace")

            def backspaced(last_try):
                deleted = [
                    e
                    for e in heard()[marked:]
                    if e["type"] == "object:text-changed:delete" and e.get("role") == "password text"
                ]
                if last_try:
                    machine.log("\n".join(speaking()[mark:]))
                    machine.log(f"deletions heard: {deleted}")
                return echoes() > typed and [e.get("data") for e in deleted] == ["\u25cf"]

            retry(backspaced, timeout=timedelta(seconds=30))
            field = next(n for n in json.loads(as_alice(f"{client} walk scootlock")) if n["role"] == "password text")
            assert field["text"] == "\u25cf" * (len("orca-heard-7") - 1), field
            as_alice(f"{scoot} msg key Return")
            wait_heard(
                "the refusal spoken",
                lambda e: e["type"] == "object:announcement" and "work" in e.get("data", ""),
                marked,
            )
            moved = [
                e
                for e in heard()[marked:]
                if e["type"] == "object:state-changed:focused" and e["detail1"] == 1 and e.get("role") != "password text"
            ]
            assert not moved, f"the refusal moved focus: {moved}"
            mark = says(r"Speaking '.*didn.t work", mark)
            machine.sleep(timedelta(seconds=2))
            everything = machine.succeed("cat ${orcaDebug} /tmp/heard.jsonl") + as_alice(f"{client} walk scootlock")
            assert "orca-heard-7" not in everything, "a typed password reached the screen reader"
            assert locked(), "a wrong password unlocked"

        with subtest("the right password unlocks"):
            as_alice(f"{scoot} msg type foobar")
            as_alice(f"{scoot} msg key Return")
            machine.wait_until_succeeds("grep -qx 0 /tmp/lock-exit", timeout=timedelta(seconds=60))
            assert not locked(), "still locked after scootlock exited 0"
            machine.sleep(timedelta(seconds=2))
            everything = machine.succeed("cat ${orcaDebug} /tmp/heard.jsonl")
            assert "foobar" not in everything, "the password reached the screen reader"
            # Nor any key of it as itself: each key handed to the registry
            # was the mask or Enter.
            monitor = machine.succeed("cat /tmp/a11y-monitor.log")
            keysyms = {
                int(k)
                for k in re.findall(r"member=NotifyListenersSync\n\s+struct \{\n\s+uint32 \d+\n\s+int32 (-?\d+)", monitor)
            }
            machine.log(f"keysyms handed to the registry: {sorted(keysyms)}")
            assert keysyms, "no key reached the registry"
            assert not keysyms & {ord(c) for c in "orca-heard-7foobar"}, f"a password key went as itself: {keysyms}"
            assert keysyms <= {0x10025CF, 0xFF0D, 0xFF08}, f"a key went that is neither the mask, Enter nor BackSpace: {keysyms}"
            # A refusal is said once, as an announcement: no invalid state
            # on the field, so no "invalid entry" after it and no "Entry
            # valid." at the next key, which would sound like a yes.
            said = speaking()
            for wrong in ("invalid entry", "Entry valid"):
                assert not any(wrong in line for line in said), f"Orca said {wrong!r}: {said}"

        with subtest("no screen reader running: Super+Alt+S on the lock screen starts Orca, which says the password field"):
            # Nothing listens on the accessibility bus any more, so the key
            # is the lock screen's to start a reader with. `stop` waits for
            # both to end.
            as_alice("systemctl --user stop orca-reader listener")
            as_alice("mkdir -p /home/alice/.config/scoot")
            as_alice("install -m 0644 /etc/scoot-vm/lock-reader.toml ${lockToml}")
            lock("reader")
            assert not lock_screen_orca(), "a screen reader started before the key"
            as_alice(f"{scoot} msg key super+alt+s")
            retry(lambda last_try: bool(lock_screen_orca()), timeout=timedelta(seconds=60))
            first = lock_screen_orca()
            machine.log(f"the lock screen's Orca: {first}")
            machine.log(as_alice("systemctl --user list-units --type=scope --all 'app-scootlock-screenreader-*'"))
            says(r"Speaking '[^']*\bPassword\b", 0, "${lockOrcaDebug}")

        with subtest("Super+Alt+S twice at once: Orca stops, and a new one starts once it has ended"):
            as_alice(f"{scoot} msg key super+alt+s")
            as_alice(f"{scoot} msg key super+alt+s")

            def replaced(last_try):
                now = lock_screen_orca()
                if last_try:
                    machine.log(f"the lock screen's Orca: {now} (first {first})")
                return bool(now) and not set(now) & set(first)

            retry(replaced, timeout=timedelta(seconds=60))
            again = lock_screen_orca()
            machine.log(f"the new Orca: {again}")

        with subtest("the reader outlives the unlock and the unit that ran the lock"):
            unlock("reader")
            # The lock's unit has ended with scootlock; make sure of it.
            machine.execute(f"{alice} systemctl --user stop lock-reader")
            machine.sleep(timedelta(seconds=2))
            assert lock_screen_orca() == again, f"the screen reader ended with the lock: {lock_screen_orca()} != {again}"
            for pid in again:
                machine.execute(f"kill {pid}")
            retry(lambda last_try: not lock_screen_orca(), timeout=timedelta(seconds=60))

        with subtest("key = false: Super+Alt+S starts nothing"):
            # Store files are read-only, so copy without keeping the mode.
            as_alice("install -m 0644 /etc/scoot-vm/lock-off.toml ${lockToml}")
            lock("off")
            as_alice(f"{scoot} msg key super+alt+s")
            machine.sleep(timedelta(seconds=5))
            assert not lock_screen_orca(), "the key started a screen reader while turned off"
            unlock("off")
    finally:
        try:
            machine.log("\n".join(speaking()))
            machine.copy_from_machine("${orcaDebug}")
            machine.log("\n".join(speaking("${lockOrcaDebug}")))
            machine.copy_from_machine("${lockOrcaDebug}")
        except Exception as e:
            machine.log(f"could not read Orca's log: {e}")
  '';
}
