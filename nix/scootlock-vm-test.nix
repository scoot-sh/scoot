# scootlock and the session's own screen reader in a NixOS VM:
# `legacyPackages.x86_64-linux.scootlock-vm`, built by CI's
# scootlock-nixos job (it needs KVM, so it stays out of `nix flake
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
{
  pkgs,
  lib,
  scoot,
  scootlock,
}:

let
  atspiClient = import ./lib/atspi-client.nix { inherit pkgs; };
  orcaDebug = "/tmp/orca-debug.log";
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


    def speaking():
        # Orca's debug log, one line per utterance it sends speech-dispatcher.
        log = machine.succeed("cat ${orcaDebug} || true")
        return [line for line in log.splitlines() if "SPEECH DISPATCHER: Speaking '" in line]


    def says(what, since):
        """Waits for Orca to say `what` (a regex) after line `since`."""

        def said(last_try):
            lines = speaking()[since:]
            if last_try:
                machine.log("\n".join(lines) or f"Orca said nothing since line {since}")
            return any(re.search(what, line) for line in lines)

        retry(said, timeout=timedelta(seconds=60))
        return len(speaking())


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
            assert keysyms <= {0x10025CF, 0xFF0D}, f"a key went that is neither the mask nor Enter: {keysyms}"
            # A refusal is said once, as an announcement: no invalid state
            # on the field, so no "invalid entry" after it and no "Entry
            # valid." at the next key, which would sound like a yes.
            said = speaking()
            for wrong in ("invalid entry", "Entry valid"):
                assert not any(wrong in line for line in said), f"Orca said {wrong!r}: {said}"
    finally:
        try:
            machine.log("\n".join(speaking()))
            machine.copy_from_machine("${orcaDebug}")
        except Exception as e:
            machine.log(f"could not read Orca's log: {e}")
  '';
}
