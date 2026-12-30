# scootgreet as greetd's greeter in NixOS VMs: `legacyPackages.x86_64-linux.scootgreet-vm`,
# built by CI's own scootgreet-nixos job (it needs KVM, and boots seven
# VMs, so it stays out of `nix flake check`). In four tests that run
# beside each other (`parts` below; `….scootgreet-vm.parts.reader` builds
# one alone). Nothing faked between greetd and the scripts:
#
# - `afterglow`, the scoot desktop with `greeter.enable` and nothing else
#   of the greeter's set (the default look, afterglow): the real login
#   screen comes up under cage and is still up past its 15 s deadline (so
#   its first frame came in time), wearing the look's backdrop and font
#   file, with no font line in the journal. With `user-list = false` and
#   a remembered state naming someone else, no name reaches the frame or
#   the journal; no screen reader is installed or configured (no Orca on
#   the system, no `[screen-reader]` in greet.toml); a person types their
#   name and password, the session starts, and the state gains only
#   `last-session`;
# - `linen`, the same desktop in the other shipped look, for its picture;
#   then the screen is SIGKILLed while it holds a login half done, and
#   the text login takes over and logs in;
# - `broken`, `programs.scootgreet` alone with a scootgreet that fails at
#   once: the wrapper notes the status in `/var/lib/scootgreet/fallback.log`
#   and greetd's text login takes over and starts the session; with
#   `/var/lib/scootgreet` read-only it still does; with agreety's tries
#   used up, greetd starts a fresh text login that logs in; and a
#   scootgreet that aborts is noted as 134, then the text login;
# - `missing`, a scootgreet package without its binary: noted as 127,
#   then the text login;
# - `nofont`, `programs.scootgreet` alone with no font anywhere: the screen
#   says so in the journal, and stays up; then cage is SIGKILLed, and the
#   console comes back as text with the text login on it (its prompt
#   read from tty1's buffer, the console's text read off the screen by
#   OCR), which a burst of kernel messages leaves in place, and which
#   logs in;
# - `reader`, the same scoot desktop plus `services.orca.enable` and no
#   greeter setting for it (only Orca's debug log kept): Orca on the
#   system, the real AT-SPI bus and registry on the greeter's session
#   bus, and a
#   client (Python, libatspi through GObject introspection, as Orca reads
#   it) that walks the screen's tree, roles and names, hears focus move
#   as keys are pressed, hears a wrong password spoken without focus
#   moving, and never sees a typed character; then Super+Alt+S starts
#   the real Orca, whose debug log (in the build's output) shows it
#   reading the screen, and a login ends it.
# - `people`, the same scoot desktop with its list of two people, against
#   the real greetd and PAM, whose talk is recorded (strace). greetd is
#   stopped (SIGSTOP) while someone types, so that its answer comes after:
#   another is picked while the first one's password is asked for; a typed
#   name is left with Escape for another; and a PAM module asks for a code
#   where a password was typed ahead. Each gets in at the first try, greetd
#   is given these names and answers and no others, and no three letters of
#   a password are in the journal.
#
# `….scootgreet-vm.asleep` is one more, for the night only
# (blood-nightly.yml): in the middle of a password the kernel sleeps for more
# than five minutes, but for the firmware's step (/sys/power/pm_test), and
# what is typed then is the whole password. It ends at greetd's yes.
#
# From sysinit on, before greetd starts, every VM prints the kernel's
# messages on the serial console and tty12, not on tty1, where the logins
# are read (`kernelLinesOffTty1` below); the first subtest checks that on
# each.
#
# The session is a stand-in that marks who logged in, and the desktop's
# compositor and programs are stand-ins too: nothing here starts a
# session for real, so no compositor or bar change builds anything for
# these VMs. The screenshots are in the build's output.
{
  pkgs,
  lib,
  nixosModule,
  scootgreetModule,
  scootgreet,
  scootLook,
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
  # Exits 1 at once, or aborts (status 134) once /run/scootgreet-abort
  # exists.
  failing =
    (pkgs.writeShellScriptBin "scootgreet" ''
      if [ -e /run/scootgreet-abort ]; then kill -ABRT $$; fi
      exit 1
    '').overrideAttrs
      (old: {
        meta = (old.meta or { }) // {
          mainProgram = "scootgreet";
        };
      });
  # A package of scripts named `bins` that do nothing: the desktop
  # profile's programs, which only a session would run.
  standIn =
    name: bins:
    pkgs.runCommand "stand-in-${name}" { meta.mainProgram = name; } ''
      mkdir -p $out/bin
      for bin in ${lib.escapeShellArgs bins}; do
        printf '#!/bin/sh\nexit 0\n' > "$out/bin/$bin"
        chmod +x "$out/bin/$bin"
      done
    '';
  scootlaunch = standIn "scootlaunch" [ "scootlaunch" ];
  scootnotify = standIn "scootnotify" [ "scootnotify" ];
  # A scootgreet package without its binary.
  missingBinary = pkgs.runCommand "scootgreet-without-binary" {
    meta.mainProgram = "scootgreet";
  } "mkdir -p $out/bin";
  # A screen reader's view of the login screen (scripts/… in prose: the
  # module docs above): `walk scootgreet` prints the tree as JSON,
  # `listen FILE` writes each focus, announcement and window event as a
  # JSON line.
  atspiClient = import ./lib/atspi-client.nix { inherit pkgs; };
  orcaDebug = "/var/lib/scootgreet/screen-reader/orca-debug.log";
  # The test driver boots with `console=tty0` and `loglevel=7`
  # (nixos/modules/testing/test-instrumentation.nix), so the kernel prints
  # its messages on the foreground VT, tty1, where the text login's
  # prompts are read: a busy host's "hrtimer: interrupt took ... ns" has
  # landed after a prompt and on the screen OCR reads. This points the VT
  # console at tty12 instead (TIOCL_SETKMSGREDIRECT, which
  # vt_console_print honours once that VT is allocated, as opening it
  # does); the serial console, a console of its own, keeps every message.
  # Before sysinit.target, so before greetd. util-linux's setterm has no
  # option for it.
  kernelLinesOffTty1 = pkgs.writeCBin "kernel-lines-to-tty12" ''
    #include <fcntl.h>
    #include <linux/tiocl.h>
    #include <stdio.h>
    #include <sys/ioctl.h>

    int main(void) {
        char arg[2] = { TIOCL_SETKMSGREDIRECT, 12 };
        int fd = open("/dev/tty12", O_RDWR | O_NOCTTY);
        if (fd < 0 || ioctl(fd, TIOCLINUX, arg) < 0) {
            perror("kernel-lines-to-tty12");
            return 1;
        }
        return 0;
    }
  '';
  # A PAM module that asks for a code, in the open, while /run/ask-code
  # exists.
  asksCode = pkgs.runCommandCC "pam-asks-code" { buildInputs = [ pkgs.pam ]; } ''
    mkdir -p $out/lib/security
    cat > asks.c <<'END'
    #include <security/pam_ext.h>
    #include <security/pam_modules.h>
    #include <stdlib.h>
    #include <string.h>
    #include <unistd.h>

    int pam_sm_authenticate(pam_handle_t *pam, int flags, int argc, const char **argv) {
        char *said = NULL;
        if (access("/run/ask-code", F_OK) != 0) return PAM_IGNORE;
        if (pam_prompt(pam, PAM_PROMPT_ECHO_ON, &said, "Code: ") != PAM_SUCCESS || !said) return PAM_AUTH_ERR;
        int right = strcmp(said, "1234") == 0;
        free(said);
        return right ? PAM_SUCCESS : PAM_AUTH_ERR;
    }

    int pam_sm_setcred(pam_handle_t *pam, int flags, int argc, const char **argv) { return PAM_IGNORE; }
    END
    $CC -shared -fPIC -Wall -Werror -o $out/lib/security/pam_asks_code.so asks.c -lpam
  '';
  common = {
    systemd.services.kernel-lines-to-tty12 = {
      wantedBy = [ "sysinit.target" ];
      before = [ "sysinit.target" ];
      unitConfig.DefaultDependencies = false;
      serviceConfig = {
        Type = "oneshot";
        RemainAfterExit = true;
        ExecStart = lib.getExe kernelLinesOffTty1;
      };
    };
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
  desktop = look: extra: {
    imports = [
      nixosModule
      common
      extra
    ];
    programs.scoot = {
      enable = true;
      desktop.enable = true;
      # Null: the profile's own default look.
      look = lib.mkIf (look != null) look;
      greeter.enable = true;
      # Stand-ins for what only a session runs. The look's renderer
      # (`lookPackage`) and scootgreet stay the flake's own builds, each
      # built alone (nix/blood-apps.nix, `alone`).
      lookPackage = scootLook;
      # Its `scoot-session` is what the text login starts: the stand-in
      # session, so a fallback login is seen to start one.
      package =
        (standIn "scoot" [
          "scoot"
          "scootctl"
        ]).overrideAttrs
          (old: {
            buildCommand = old.buildCommand + ''
              cp ${testSession} $out/bin/scoot-session
            '';
          });
      wallpaper.package = standIn "scootbg" [ "scootbg" ];
      desktop.launcher.package = scootlaunch;
      desktop.clipboard.menuPackage = scootlaunch;
      desktop.apps.network.menuPackage = scootlaunch;
      desktop.apps.bluetooth.menuPackage = scootlaunch;
      desktop.capture.menuPackage = scootlaunch;
      desktop.notifications.package = scootnotify;
      desktop.idle.lock.package = standIn "scootlock" [ "scootlock" ];
    };
    programs.scootnotify.package = scootnotify;
    programs.scootgreet.package = scootgreet;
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
  machines = {
    afterglow = desktop null { };
    linen = desktop "linen" { };
    broken = standalone failing { };
    missing = standalone missingBinary { };
    nofont = standalone scootgreet {
      programs.scootgreet.font = {
        package = null;
        family = "No Such Sans";
      };
      fonts.fontconfig.enable = false;
    };
    people = listed;
    asleep = {
      imports = [ listed ];
      # QEMU's hardware watchdog ends a machine that sleeps for longer than 30 s.
      boot.blacklistedKernelModules = [ "iTCO_wdt" ];
      # What the kernel says while it falls asleep and wakes is in the log.
      boot.kernelParams = [ "no_console_suspend" ];
      # A folder shared with the host (virtiofs) keeps a machine from sleeping.
      virtualisation.useNixStoreImage = true;
      virtualisation.sharedDirectories = lib.mkForce { };
    };
    # A screen reader for the desktop, and nothing else for the login
    # screen: the scoot profile's greeter turns its screen reader on.
    # The desktop's `user-list = false` is the typed name the subtests
    # below walk.
    reader = desktop null {
      services.orca.enable = true;
      # Orca as the module starts it, with its debug log kept.
      programs.scootgreet.settings.screen-reader = {
        start = false;
        command = [
          "${pkgs.coreutils}/bin/env"
          "XDG_DATA_HOME=/var/lib/scootgreet/screen-reader/data"
          "XDG_CONFIG_HOME=/var/lib/scootgreet/screen-reader/config"
          "XDG_CACHE_HOME=/var/lib/scootgreet/screen-reader/cache"
          (lib.getExe pkgs.orca)
          "--debug-file=${orcaDebug}"
        ];
      };
    };
  };

  # No three letters of them in a row are found anywhere else.
  passwords = {
    alice = "zouqev";
    bob = "wuxojt";
  };
  # The desktop with its list of people, alice there from the last time.
  listed = desktop null {
    programs.scootgreet.settings.user-list = lib.mkForce true;
    systemd.services.scootgreet-remembered.script = lib.mkForce ''
      printf 'last-user alice\n' > /var/lib/scootgreet/state
      chown greeter:greeter /var/lib/scootgreet/state
      chmod 0600 /var/lib/scootgreet/state
    '';
    security.pam.services.greetd.rules.auth.asks-code = {
      control = "required";
      modulePath = "${asksCode}/lib/security/pam_asks_code.so";
      order = 1;
    };
    environment.systemPackages = [ pkgs.strace ];
    # What the field holds is read off it.
    services.gnome.at-spi2-core.enable = true;
    users.users = lib.mapAttrs (_: password: { password = lib.mkForce password; }) passwords;
  };

  # What every part below shares.
  prelude = ''
    import os
    from datetime import timedelta

    # One thread for each reading of a picture: tesseract's threads spin, and
    # three tests that read at once on four processors took 280 s for 20.
    os.environ["OMP_THREAD_LIMIT"] = "1"

    # The login screen and its supervisor, never cage: cage's own command
    # line holds "scootgreet greet" too.
    GREET = "^/nix/store/[^ ]*/bin/scootgreet greet "
    SUPERVISOR = "^/nix/store/[^ ]*/bin/scootgreet session "


    def pids(machine, pattern):
        _, out = machine.execute(f"pgrep -u greeter -f '{pattern}'")
        return sorted(out.split())


    def no_core(machine, pid, open_to_its_user=False):
        """A password this process holds is in no core dump; and unless it is a
        program of others, no other of the same user may read its memory:
        the kernel then gives what is in /proc/PID to root."""
        limit = machine.succeed(f"grep '^Max core file size' /proc/{pid}/limits").split()
        assert limit[4:6] == ["0", "0"], f"process {pid} may leave a core: {limit}"
        if not open_to_its_user:
            owner = machine.succeed(f"stat -c %U /proc/{pid}/mem").strip()
            assert owner == "root", f"{owner} may read the memory of process {pid}"


    def last_line(machine):
        lines = [line.rstrip() for line in machine.get_tty_text("1").splitlines()]
        lines = [line for line in lines if line]
        return lines[-1] if lines else ""


    def kernel_lines(machine, count):
        """`count` kernel messages at the level of hrtimer's warning (4,
        under the driver's loglevel=7): each reaches the serial console and
        tty12, and none reaches tty1."""
        tag = f"scootgreet-vm-test kernel line on {machine.name}"
        machine.succeed(f"for i in $(seq {count}); do echo '<4>{tag} '$i > /dev/kmsg; done")
        machine.wait_for_console_text(rf"{tag} {count}\b", timeout=timedelta(seconds=30))
        machine.wait_until_tty_matches("12", rf"{tag} {count}\b", timeout=timedelta(seconds=30))
        on_tty1 = [line for line in machine.get_tty_text("1").splitlines() if tag in line]
        assert not on_tty1, f"kernel messages on tty1: {on_tty1}"


    def wait_prompt(machine, prompt):
        """Until the last line on tty1 ends in `prompt`: what the text login
        asks now, whatever the console held before."""

        def asking(last_try):
            line = last_line(machine)
            if last_try:
                machine.log(f"tty1 ends in {line!r}, not {prompt!r}")
            return line.endswith(prompt)

        retry(asking, timeout=timedelta(seconds=90))


    def text_login(machine, password="foobar"):
        wait_prompt(machine, "login:")
        machine.send_chars("alice\n")
        wait_prompt(machine, "Password:")
        machine.send_chars(f"{password}\n")


    def fell_back(machine, status=1):
        machine.wait_until_succeeds("pgrep -x agreety", timeout=timedelta(seconds=60))
        no_core(machine, machine.succeed("pgrep -x agreety").split()[0], open_to_its_user=True)
        machine.wait_until_succeeds(
            f"grep -q 'scootgreet-greeter: scootgreet session exited with status {status}$' /var/lib/scootgreet/fallback.log"
        )


    def restart_greetd(machine):
        """greetd again on a clean console, no session marked."""
        machine.succeed("systemctl stop greetd")
        machine.succeed("rm -f /tmp/session-alice")
        machine.succeed("printf '\\033c' > /dev/tty1")
        machine.succeed("systemctl start greetd")


    def journal(machine):
        return machine.succeed("journalctl -b -t scootgreet -o cat")


    def screen_up(machine, meanwhile=None):
        """The login screen is there and stays. `meanwhile` reads the screen while its age is waited for:
        OCR takes as long."""
        machine.wait_for_unit("greetd.service")
        machine.wait_until_succeeds(f"pgrep -u greeter -f '{GREET}'", timeout=timedelta(seconds=120))
        screen, supervisor = pids(machine, GREET), pids(machine, SUPERVISOR)
        assert len(screen) == 1 and len(supervisor) == 1, f"screen {screen}, supervisor {supervisor}"
        no_core(machine, screen[0])
        no_core(machine, supervisor[0])
        # Past the supervisor's 15 s first-frame deadline: both are 20 s old, and
        # still the same two below. What another machine's checks took counts.
        def aged(seconds):
            ages = machine.succeed(f"ps -o etimes= -p {screen[0]},{supervisor[0]}").split()
            assert len(ages) == 2, f"ages {ages} of screen {screen} and supervisor {supervisor}"
            machine.sleep(timedelta(seconds=max(0, seconds - min(map(int, ages)))))

        if meanwhile:
            # Drawn by then, or a whole OCR reads an empty screen and another is due.
            aged(5)
            meanwhile()
        aged(20)
        later = (pids(machine, GREET), pids(machine, SUPERVISOR))
        assert later == (screen, supervisor), (
            f"the screen restarted: screen {screen} then {later[0]}, supervisor {supervisor} then {later[1]}"
        )
        machine.fail("pgrep -x agreety")
        machine.fail("test -s /var/lib/scootgreet/fallback.log")
  '';
  # Starts these machines, and looks at each one's console first.
  started = names: ''
    start_all()

    with subtest("kernel messages reach the serial console and tty12, never tty1"):
        for machine in [${lib.concatStringsSep ", " names}]:
            machine.wait_for_unit("kernel-lines-to-tty12.service")
            kernel_lines(machine, 1)
  '';
  # The talk with greetd, off its own system calls.
  talk = ''
    import json
    import re

    ALICES, BOBS = "${passwords.alice}", "${passwords.bob}"


    def greetd(machine):
        return machine.succeed("systemctl show greetd -p MainPID --value").strip()


    def talk(machine):
        """All that greetd was asked and said, off its own system calls:
        [(when, "asked" or "answers", what)]"""
        said = []
        for line in machine.succeed("cat /run/talk").splitlines():
            call = re.match(r'(\d+\.\d+) (\w+)\(.*?(\{\\"type\\".*\})', line)
            if call:
                asked = call[2] in ("read", "recvfrom", "recvmsg")
                said.append((float(call[1]), "asked" if asked else "answers", call[3].replace('\\"', '"')))
        return said


    def wait_said(machine, what, count=1):
        """Until greetd was told or said `what` so many times."""

        def there(last_try):
            said = talk(machine)
            if last_try:
                machine.log(f"never {count} times {what}: {said}")
            return sum(what in words for _, _, words in said) >= count

        retry(there, timeout=timedelta(seconds=60))


    def wait_field(machine, role, name, text):
        """Until the login screen tells a screen reader of this field, with this in it.
        A password is told as a mark for each letter."""
        screen = pids(machine, GREET)[0]
        environ = machine.succeed(f"tr '\\0' '\\n' < /proc/{screen}/environ")
        values = dict(line.split("=", 1) for line in environ.splitlines() if "=" in line)
        runtime = values.get("XDG_RUNTIME_DIR", "")
        bus = values.get("DBUS_SESSION_BUS_ADDRESS") or f"unix:path={runtime}/bus"
        client = f"runuser -u greeter -- env XDG_RUNTIME_DIR={runtime} DBUS_SESSION_BUS_ADDRESS={bus} ${atspiClient}"

        def there(last_try):
            _, out = machine.execute(f"{client} walk scootgreet")
            fields = [
                (node["role"], node["name"], node["text"])
                for node in (json.loads(out or "null") or [])
                if node["showing"] and node["role"] in ("entry", "password text")
            ]
            if last_try:
                machine.log(f"not {(role, name, text)}, but {fields}")
            return fields == [(role, name, text)]

        retry(there, timeout=timedelta(seconds=30))


    def types(machine, password):
        """Types it, and Enter when all of it is there."""
        machine.send_chars(password)
        wait_field(machine, "password text", "Password", "●" * len(password))
        machine.send_chars("\n")


    def holds(machine):
        """greetd answers nothing until `goes_on`: by itself it takes milliseconds, and
        nobody types as fast."""
        machine.succeed(f"kill -STOP {greetd(machine)}")


    def goes_on(machine):
        """When greetd went on, by the clock of its talk."""
        machine.sleep(timedelta(seconds=1))
        when = float(machine.succeed("date +%s.%N"))
        machine.succeed(f"kill -CONT {greetd(machine)}")
        return when


    def let_go(machine, who):
        """When greetd had given up the login of `who` that waited for a password."""
        said = iter(talk(machine))
        when = 0.0
        for by, what in (("asked", f'"username":"{who}"'), ("answers", "auth_message"), ("asked", "cancel_session"), ("answers", "success")):
            before, when = when, next(at for at, way, words in said if way == by and what in words)
        machine.log(f"greetd took {when - before:.4f} s to let go of {who}")
        return when


    def picks(machine, *keys):
        """From the field to the row of people, its list, and someone there."""
        for key in ("esc", "ret", *keys):
            machine.send_key(key)
            machine.sleep(timedelta(seconds=0.3))
        machine.send_key("ret")


    def signed_in(machine, who, names, answers, begins=True):
        """They are in at the first try, and greetd was given these names and these answers,
        and no others. Unless it `begins`, their session is only asked for."""
        try:
            wait_said(machine, "start_session")
            if begins:
                machine.wait_for_file(f"/tmp/session-{who}", timeout=timedelta(seconds=60))
        finally:
            said = talk(machine)
            machine.log("\n".join(f"{when:.3f} {way} {words}" for when, way, words in said))
        assert not any("auth_error" in words for _, _, words in said), "a wrong try"
        asked = [json.loads(words) for _, way, words in said if way == "asked"]
        named = [one["username"] for one in asked if one["type"] == "create_session"]
        assert named == names, f"names: {named}"
        answered = [one["response"] for one in asked if one["type"] == "post_auth_message_response"]
        assert answered == answers, f"answers: {answered}"
        everything = machine.succeed("journalctl -b -o cat")
        for secret in (ALICES, BOBS):
            for i in range(len(secret) - 2):
                assert secret[i:i + 3] not in everything, f"{secret[i:i + 3]}, of a password, is in the journal"
        assert "authentication failure" not in everything, "PAM was told a wrong password"


    def at_alice(machine):
        """A new login screen that has asked for alice's password, and greetd's talk from
        its first word on."""
        machine.wait_for_unit("greetd.service")
        machine.succeed("systemctl stop greetd")
        machine.succeed("rm -f /run/talk /tmp/session-*")
        machine.succeed("systemctl start greetd")
        machine.succeed(
            "strace -qq -ttt -s 4096 -e trace=read,write,recvfrom,sendto,recvmsg,sendmsg,writev"
            f" -o /run/talk -p {greetd(machine)} >/dev/null 2>&1 &"
        )
        machine.wait_until_succeeds("test -e /run/talk", timeout=timedelta(seconds=10))
        wait_said(machine, "Password: ")
        wait_field(machine, "password text", "Password", "")
  '';
  looks = ''
    import re


    def wears_the_look(machine):
        """The login screen of a desktop, as it should be; returns what is read
        off it."""
        with subtest(f"{machine.name}: the login screen comes up, stays and wears the look"):
            texts = []

            def drawn(last_try):
                # wait_for_text, but it keeps what was read: 20 s of OCR.
                texts[:] = machine.get_screen_text_variants()
                if last_try:
                    machine.log(f"the screen reads {texts}")
                return any(re.search(r"(?i)user ?name|sign ?in", text) for text in texts)

            screen_up(machine, lambda: retry(drawn, timeout=timedelta(seconds=120)))
            machine.succeed("test -f /etc/scoot/look/greet.toml && test ! -L /etc/scoot/look/greet.toml")
            machine.succeed("grep -q '^font = \"Inter\"$' /etc/scoot/look/greet.toml")
            machine.succeed("grep -q '^font-file = \"/nix/store/[^\"]*/InterVariable.ttf\"$' /etc/scoot/look/greet.toml")
            image = machine.succeed("sed -n 's/^image = \"\\(.*\\)\"$/\\1/p' /etc/scoot/greet.toml").strip()
            assert image.endswith(".png"), f"backdrop: {image!r}"
            machine.succeed(f"test -s '{image}'")
            font_lines = re.findall(r"scootgreet: (?:no font|font:).*", journal(machine))
            assert not font_lines, f"font lines: {font_lines}"
            machine.screenshot(f"{machine.name}-login")
        return texts
  '';

  # A test machine of its own for each part, so that Nix runs them beside each
  # other: a machine waits for nothing that is done to one of another part.
  part =
    name: names: script:
    pkgs.testers.runNixOSTest {
      name = "scootgreet-${name}";
      enableOCR = true;
      nodes = lib.genAttrs names (machine: machines.${machine});
      testScript = lib.concatStringsSep "\n\n" ([ prelude ] ++ script names);
    };
  parts = {
    afterglow = part "afterglow" [ "afterglow" ] (names: [
      looks
      (started names)
      ''
        texts = wears_the_look(afterglow)

        with subtest("afterglow: no screen reader unless one is installed"):
            afterglow.fail("test -e /run/current-system/sw/bin/orca")
            afterglow.fail("grep -q 'screen-reader' /etc/scoot/greet.toml")
            afterglow.fail("pgrep -f 'bin/(\\.)?orca'")

        with subtest("afterglow: no name on the screen or in the journal"):
            # Of the very picture that shows the login screen, read above.
            for text in texts:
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

        with subtest("afterglow: a broken look draws the defaults, and a typed login still works"):
            notes = len(re.findall(r"scootgreet: settings: ", journal(afterglow)))
            afterglow.succeed("printf 'font = [not toml\\n' > /run/broken-look.toml")
            afterglow.succeed("chmod 0444 /run/broken-look.toml")
            afterglow.succeed("mount --bind /run/broken-look.toml /etc/scoot/look/greet.toml")
            restart_greetd(afterglow)
            screen_up(
                afterglow,
                lambda: afterglow.wait_for_text(r"(?i)user ?name|sign ?in", timeout=timedelta(seconds=120)),
            )
            later = len(re.findall(r"scootgreet: settings: ", journal(afterglow)))
            assert later > notes, "no note for the broken look in the journal"
            afterglow.send_chars("alice\n")
            afterglow.send_chars("foobar\n")
            afterglow.wait_for_file("/tmp/session-alice", timeout=timedelta(seconds=60))
      ''
    ]);
    fallbacks = part "fallbacks" [ "linen" "broken" "missing" ] (names: [
      looks
      (started names)
      ''
        wears_the_look(linen)

        with subtest("linen: the screen SIGKILLed mid-login: the text login takes over"):
            workers = int(linen.succeed("pgrep -c -x greetd").strip())
            linen.send_chars("alice\n")
            # greetd forks a worker for the login the name opened: the screen
            # is now waiting for the password.
            linen.wait_until_succeeds(
                f"[ $(pgrep -c -x greetd) -gt {workers} ]", timeout=timedelta(seconds=30)
            )
            screen = pids(linen, GREET)
            assert len(screen) == 1, f"screen {screen}"
            linen.succeed(f"kill -9 {screen[0]}")
            fell_back(linen)
            text_login(linen)
            linen.wait_for_file("/tmp/session-alice", timeout=timedelta(seconds=60))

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

        with subtest("broken: agreety's tries used up: greetd starts a fresh text login"):
            broken.succeed("systemctl stop greetd")
            broken.succeed("rm /tmp/session-alice")
            broken.succeed("umount /var/lib/scootgreet")
            broken.succeed("printf '\\033c' > /dev/tty1")
            broken.succeed("systemctl start greetd")
            restarts = int(broken.succeed("systemctl show greetd -p NRestarts --value").strip())
            first = broken.wait_until_succeeds("pgrep -x agreety", timeout=timedelta(seconds=60)).split()
            # agreety's own limit: five wrong passwords, then it exits 0 with
            # no session, greetd with it, and systemd starts greetd again.
            for _ in range(5):
                text_login(broken, password="wrong")
            broken.wait_until_succeeds(
                f"[ $(systemctl show greetd -p NRestarts --value) -gt {restarts} ]",
                timeout=timedelta(seconds=90),
            )
            broken.wait_until_succeeds("pgrep -x agreety", timeout=timedelta(seconds=60))
            fresh = broken.succeed("pgrep -x agreety").split()
            assert fresh != first, f"the same text login: {first} then {fresh}"
            text_login(broken)
            broken.wait_for_file("/tmp/session-alice", timeout=timedelta(seconds=60))

        with subtest("broken: the supervisor aborting is noted as 134, then a text login"):
            broken.succeed("touch /run/scootgreet-abort")
            restart_greetd(broken)
            fell_back(broken, status=134)
            text_login(broken)
            broken.wait_for_file("/tmp/session-alice", timeout=timedelta(seconds=60))

        with subtest("missing: no scootgreet binary is noted as 127, then a text login"):
            missing.wait_for_unit("greetd.service")
            fell_back(missing, status=127)
            text_login(missing)
            missing.wait_for_file("/tmp/session-alice", timeout=timedelta(seconds=60))
      ''
    ]);
    reader = part "reader" [ "reader" "nofont" ] (names: [
      (started names)
      ''
        import re


        def greeter_bus(machine):
            """The login screen's own session bus, as env assignments."""
            screen = pids(machine, GREET)[0]
            environ = machine.succeed(f"tr '\\0' '\\n' < /proc/{screen}/environ")
            values = dict(line.split("=", 1) for line in environ.splitlines() if "=" in line)
            runtime = values.get("XDG_RUNTIME_DIR", "")
            bus = values.get("DBUS_SESSION_BUS_ADDRESS") or f"unix:path={runtime}/bus"
            machine.log(f"the screen's runtime directory {runtime!r}, session bus {bus!r}")
            return f"XDG_RUNTIME_DIR={runtime} DBUS_SESSION_BUS_ADDRESS={bus}"


        def heard(machine):
            import json

            text = machine.succeed("cat /tmp/heard.jsonl || true")
            return [json.loads(line) for line in text.splitlines() if line.strip()]


        # What the message row says to a wrong password after a typed name
        # (scootui's FAILED_TYPED_NAME), and so the screen reader: "Signing
        # in…" comes first, and must not pass for it.
        REFUSAL = "Wrong username or password"


        def wait_heard(machine, what, want, since=0):
            """Until an event heard after the first `since` matches `want`;
            returns it."""
            match = []

            def found(last_try):
                events = heard(machine)[since:]
                if last_try:
                    machine.log(f"never heard {what} after event {since}: {events}")
                match[:] = [event for event in events if want(event)][:1]
                return bool(match)

            retry(found, timeout=timedelta(seconds=60))
            return match[0]


        with subtest("reader: a screen reader walks the login screen's tree"):
            import json

            # `services.orca.enable` alone: Orca on the system, and the
            # login screen told about it.
            reader.succeed("test -x /run/current-system/sw/bin/orca")
            reader.succeed("grep -q '^\\[screen-reader\\]' /etc/scoot/greet.toml")
            screen_up(reader)
            reader.log(reader.succeed("ls -la /run/user/ /run/user/* || true"))
            reader.log(reader.succeed("journalctl -b -t scootgreet -o cat | grep -i 'screen reader' || true"))
            bus = greeter_bus(reader)
            client = f"runuser -u greeter -- env {bus} ${atspiClient}"

            def walked(last_try):
                out = reader.succeed(f"{client} walk scootgreet").strip()
                if last_try:
                    reader.log(f"the tree: {out}")
                return out != "null"

            retry(walked, timeout=timedelta(seconds=60))
            tree = json.loads(reader.succeed(f"{client} walk scootgreet"))
            reader.log(json.dumps(tree, indent=1))
            kinds = [(node["role"], node["name"]) for node in tree]
            assert kinds[0] == ("application", "scootgreet"), kinds
            assert ("frame", "Login") in kinds, kinds
            field = [node for node in tree if node["role"] == "entry"]
            assert field and field[0]["name"] == "Username" and field[0]["focused"], tree
            assert field[0]["text"] == "", "the name field holds nothing yet"
            assert not any(node["text"] for node in tree), "a node offers text nothing typed"
            # Registered once: the bus started the registry for the screen's
            # first call, and that start is not a restart to join again.
            listed = reader.succeed(f"{client} count scootgreet").strip()
            assert listed == "1", f"the desktop lists the screen {listed} times"

        with subtest("reader: focus moves are heard in order, a refusal is spoken, no password is"):
            reader.succeed(f"{client} listen /tmp/heard.jsonl > /tmp/listen.log 2>&1 &")
            wait_heard(reader, "the listener", lambda e: e["type"] == "listening")

            def inserted(role, since=0):
                # What a field's insertions said, in order: a run of keys can
                # come as one.
                return "".join(
                    e.get("data", "")
                    for e in heard(reader)[since:]
                    if e["type"] == "object:text-changed:insert" and e["role"] == role
                )

            def wait_inserted(what, role, want, since=0):
                def found(last_try):
                    said = inserted(role, since)
                    if last_try:
                        reader.log(f"never heard {what}: the {role} said {said!r}")
                    return said == want

                retry(found, timeout=timedelta(seconds=60))

            # The name as typed, as any GTK entry says it.
            reader.send_chars("alice")
            wait_inserted("the name typed", "entry", "alice")
            reader.send_chars("\n")
            wait_heard(
                reader,
                "the password field focused",
                lambda e: e["type"].endswith("focused") and e["detail1"] == 1 and e["role"] == "password text",
            )
            # Shift+Tab from a typed name's password goes back to the name,
            # and Enter on it forward again: each move heard where it lands.
            before = len(heard(reader))
            reader.send_key("shift-tab")
            wait_heard(
                reader,
                "Shift+Tab back to the name",
                lambda e: e in heard(reader)[before:] and e["role"] == "entry" and e["detail1"] == 1,
            )
            before = len(heard(reader))
            reader.send_chars("\n")
            wait_heard(
                reader,
                "the password again",
                lambda e: e in heard(reader)[before:] and e["role"] == "password text" and e["detail1"] == 1,
            )
            marked = len(heard(reader))
            # The password as GTK's password entry says one: a mask character
            # per key, its length and nothing else.
            reader.send_chars("wrong-battery")
            wait_inserted("a mask per key", "password text", "\u25cf" * len("wrong-battery"), since=marked)
            reader.send_chars("\n")
            wait_heard(
                reader,
                "the refusal spoken",
                lambda e: e["type"] == "object:announcement" and e.get("data", "").startswith(REFUSAL),
                since=marked,
            )
            moved = [
                e for e in heard(reader)[marked:]
                if e["type"].endswith("focused") and e["detail1"] == 1 and e["role"] != "password text"
            ]
            assert not moved, f"the refusal moved focus: {moved}"
            tree = json.loads(reader.succeed(f"{client} walk scootgreet"))
            everything = reader.succeed("cat /tmp/heard.jsonl") + json.dumps(tree)
            assert "wrong-battery" not in everything, "a typed password reached the screen reader"

        with subtest("reader: Super+Alt+S starts Orca, which speaks the focused field, never a password, and a login ends it"):
            reader.send_key("meta_l-alt-s")
            reader.wait_until_succeeds("pgrep -u greeter -f 'bin/(\\.)?orca'", timeout=timedelta(seconds=60))
            reader.wait_until_succeeds("test -s ${orcaDebug}", timeout=timedelta(seconds=60))

            def speaking() -> list[str]:
                # Orca's debug log, one line per utterance it sends speech-dispatcher.
                log = reader.succeed("cat ${orcaDebug}")
                return [line for line in log.splitlines() if "SPEECH DISPATCHER: Speaking '" in line]

            # Orca says its own start-up lines first; wait for them to settle.
            def settled(last_try: bool) -> bool:
                before = len(speaking())
                reader.sleep(timedelta(seconds=2))
                return before > 0 and len(speaking()) == before

            retry(settled, timeout=timedelta(seconds=60))
            mark = len(speaking())
            # Focus back to the name, then on to the password, as the
            # listener heard it above: Orca must say each field by its name,
            # in lines of their own made after each move.
            def says(what: str, since: int) -> int:
                def named(last_try: bool) -> bool:
                    said = speaking()[since:]
                    if last_try:
                        reader.log("\n".join(said) or f"Orca said nothing since line {since}")
                    return any(re.search(rf"Speaking '[^']*\b{what}\b", line) for line in said)

                retry(named, timeout=timedelta(seconds=60))
                return len(speaking())

            reader.send_key("shift-tab")
            mark = says("Username", mark)
            # A letter typed into the name is echoed as itself, as a GTK
            # entry's is; then it goes again.
            reader.send_chars("q")
            mark = says("q", mark)
            reader.send_key("backspace")
            reader.send_chars("\n")
            says("Password", mark)
            reader.log("\n".join(speaking()))
            # A wrong password typed while Orca runs: the refusal reaches the
            # listener and Orca says it, and the typed text is nowhere in
            # Orca's log.
            marked = len(heard(reader))
            mark = len(speaking())

            # Each password key, typed at a person's pace, is echoed as GTK's
            # password entry has Orca echo it: as its mask, never itself.
            def echoes(since: int) -> int:
                return sum("Speaking '\u25cf'" in line for line in speaking()[since:])

            def orca_keys() -> str:
                # What Orca made of the keys and the insertions, when it says
                # nothing: its input and text-event lines.
                log = reader.succeed("cat ${orcaDebug}")
                wanted = ("KEYBOARD", "INPUT EVENT", "AXDeviceManager", "key watcher", "Reason for", "Insertion")
                return "\n".join([line for line in log.splitlines() if any(w in line for w in wanted)][-200:])

            try:
                for typed, key in enumerate("orca-heard-7", start=1):
                    reader.send_chars(key)

                    def echoed(last_try: bool) -> bool:
                        if last_try:
                            reader.log("\n".join(speaking()[mark:]) or f"Orca said nothing since line {mark}")
                            reader.log(orca_keys())
                        return echoes(mark) >= typed

                    retry(echoed, timeout=timedelta(seconds=30))
            finally:
                reader.copy_from_machine("${orcaDebug}")
            reader.send_chars("\n")
            refusal = wait_heard(
                reader,
                "the second refusal spoken",
                lambda e: e["type"] == "object:announcement" and e.get("data", "").startswith(REFUSAL),
                since=marked,
            )["data"]

            # Its first sentence, as Orca hands it to speech.
            first = refusal.split(". ")[0]

            def refusal_said(last_try: bool) -> bool:
                said = speaking()[mark:]
                if last_try:
                    reader.log("\n".join(said) or f"Orca said nothing since line {mark}")
                return any(f"Speaking '{first}" in line for line in said)

            retry(refusal_said, timeout=timedelta(seconds=60))
            reader.sleep(timedelta(seconds=2))
            orca_log = reader.succeed("cat ${orcaDebug}")
            reader.log("\n".join(speaking()[mark:]))
            assert "orca-heard-7" not in orca_log, "Orca was told the password"
            reader.copy_from_machine("${orcaDebug}")
            reader.send_chars("foobar\n")
            reader.wait_for_file("/tmp/session-alice", timeout=timedelta(seconds=60))
            reader.wait_until_fails("pgrep -u greeter -f 'bin/(\\.)?orca'", timeout=timedelta(seconds=30))

        with subtest("nofont: the screen says it has no font, and stays up"):
            screen_up(nofont)
            assert "scootgreet: no font" in journal(nofont), "no 'no font' line in the journal"

        with subtest("nofont: cage SIGKILLed: the console comes back as text, with a text login"):
            # cage's process name, wrapped by nixpkgs or not.
            nofont.succeed("pkill -9 -u greeter -x 'cage|\\.cage-wrapped'")
            fell_back(nofont)
            wait_prompt(nofont, "login:")
            # More than a screen of them, as a loaded host can print: none
            # scrolls the prompt away.
            kernel_lines(nofont, 100)
            line = last_line(nofont)
            assert line.endswith("login:"), f"tty1 ends in {line!r} after the kernel's messages"
            # And off the screen: a console left in graphics mode would show
            # none of what was written after cage died, whatever tty1's buffer
            # holds, and fbcon draws all of it once the console is text again.
            # Any of it will do, as OCR reads a word here and there wrong: the
            # screen's own last message, or the text login's prompt.
            nofont.wait_for_text(r"killed by signal|text login|login:", timeout=timedelta(seconds=90))
            nofont.screenshot("nofont-text-login")
            text_login(nofont)
            nofont.wait_for_file("/tmp/session-alice", timeout=timedelta(seconds=60))
      ''
    ]);
    people = part "people" [ "people" ] (names: [
      talk
      (started names)
      ''
        with subtest("people: bob is picked, and types before greetd let go of alice"):
            at_alice(people)
            people.screenshot("people-alice")
            holds(people)
            picks(people, "b")
            types(people, BOBS)
            typed = goes_on(people)
            signed_in(people, "bob", ["alice", "bob"], [BOBS])
            assert let_go(people, "alice") > typed

        with subtest("people: Escape leaves a typed name, and another is typed before greetd let go of it"):
            at_alice(people)
            picks(people, "down", "down")
            people.send_chars("bob\n")
            wait_said(people, "Password: ", 2)
            wait_field(people, "password text", "Password", "")
            holds(people)
            # What was typed stays there, to be mended.
            people.send_key("esc")
            wait_field(people, "entry", "Username", "bob")
            people.send_key("ctrl-u")
            people.send_chars("alice")
            wait_field(people, "entry", "Username", "alice")
            people.send_chars("\n")
            types(people, ALICES)
            typed = goes_on(people)
            signed_in(people, "alice", ["alice", "bob", "alice"], [ALICES])
            assert let_go(people, "bob") > typed

        with subtest("people: a code is asked for first, with the password typed ahead"):
            at_alice(people)
            people.succeed("touch /run/ask-code")
            holds(people)
            picks(people, "b")
            types(people, BOBS)
            typed = goes_on(people)
            wait_said(people, "Code: ")
            wait_field(people, "entry", "Code", "")
            people.screenshot("people-code")
            people.send_chars("1234\n")
            wait_said(people, "Password: ", 2)
            types(people, BOBS)
            signed_in(people, "bob", ["alice", "bob"], ["1234", BOBS])
            assert let_go(people, "alice") > typed
      ''
    ]);
  };
  # Not of `parts`: it takes the five minutes that it sleeps.
  asleep = part "asleep" [ "asleep" ] (names: [
    talk
    (started names)
    ''
      def slept():
          """How far the clock that counts sleep is ahead of the other, in seconds."""
          up = float(asleep.succeed("cut -d' ' -f1 /proc/uptime"))
          awake = int(asleep.succeed("sed -n 's/^now at \\([0-9]*\\) nsecs$/\\1/p' /proc/timer_list")) / 1e9
          return up - awake


      with subtest("asleep: half a password from before a sleep is no part of what is typed after it"):
          at_alice(asleep)
          # All of a sleep but its last step, the firmware's: the programs are frozen, the
          # devices suspended and the clocks stopped, for so many seconds. A runner of
          # GitHub, a virtual machine too, does not bring one of its own back from that step.
          asleep.succeed("echo core > /sys/power/pm_test; echo 310 > /sys/module/suspend/parameters/pm_test_delay")
          before = slept()
          asleep.send_chars(ALICES[:3])
          wait_field(asleep, "password text", "Password", "●" * 3)
          asleep.succeed("echo mem > /sys/power/state", timeout=timedelta(seconds=600))
          gone = slept() - before
          asleep.log(f"slept for {gone} s")
          assert gone > 300, f"slept for {gone} s only"
          # cage has its screen again, and a moment later the keyboard: a key before that is lost.
          asleep.wait_until_succeeds("journalctl -b -o cat -t scootgreet | grep 'DRM FD resumed'", timeout=timedelta(seconds=60))
          asleep.sleep(timedelta(seconds=3))
          wait_field(asleep, "password text", "Password", "")
          asleep.screenshot("asleep-after")
          types(asleep, ALICES)
          # The session itself does not begin here: when cage ends after a sleep, the kernel's
          # virtio_gpu hangs while it brings the text console back, and logind and greetd wait for it.
          signed_in(asleep, "alice", ["alice"], [ALICES], begins=False)
    ''
  ]);
in
# The pictures and the log of all parts in one folder.
pkgs.runCommand "scootgreet-vm" { passthru = { inherit parts asleep; }; } ''
  mkdir $out
  for part in ${lib.escapeShellArgs (lib.attrValues parts)}; do
    cp -L "$part"/*.png $out/
    if [ -e "$part"/orca-debug.log ]; then cp -L "$part"/orca-debug.log $out/; fi
  done
''
