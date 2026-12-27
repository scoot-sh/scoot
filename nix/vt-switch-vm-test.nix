# To another terminal and back while somebody goes on typing, with scoot in Rust
# and in Blood on the same machine, a real logind, libseat and libinput between
# them and the VM's keyboard: `legacyPackages.<system>.scoot-vt-switch-vm`.
#
# Nobody waits for a session to be ready before he types, so keys go missing
# after a switch; this says how many, for both. Blood must have its keyboard back
# as soon as Rust has, give or take a key, and must never stay deaf or dark.
#
# Run by hand, not by CI: it builds both compositors. The table is in the log.
{
  pkgs,
  lib,
  packages,
}:

let
  mine = packages.${pkgs.stdenv.hostPlatform.system};
  # Every byte that the terminal gets, and when.
  notes = pkgs.writeShellScript "notes" ''
    stty -icanon -echo min 1
    exec ${pkgs.perl}/bin/perl -MTime::HiRes=time -e 'open L, ">", "/tmp/keys"; L->autoflush(1); $| = 1; while (sysread STDIN, $c, 1) { printf L "%.3f %s\n", time, $c; print $c }'
  '';
  # What the kernel, logind and scoot hold of the switch, each time it changes.
  watch = pkgs.writeText "watch.pl" ''
    use Time::HiRes qw(time sleep);
    my ($seconds, $pid) = @ARGV;
    my $end = time + $seconds;
    my $was = "";
    $| = 1;
    sub text { open my $f, "<", $_[0] or return ""; local $/; my $t = <$f>; $t // "" }
    while (time < $end) {
      my $vt = text("/sys/class/tty/tty0/active"); chomp $vt;
      my @on = map { my $t = text($_); $t =~ /^VTNR=(\d+)/m ? ($t =~ /^ACTIVE=1/m ? "tty$1" : ()) : () } glob "/run/systemd/sessions/*";
      my @fds = map { readlink($_) // "" } glob "/proc/$pid/fd/*";
      my $now = "kernel shows $vt, logind says active: @on, scoot has " . grep(m{/dev/input/}, @fds) . " input devices";
      printf "%.3f %s\n", time, $now if $now ne $was;
      $was = $now;
      sleep 0.005;
    }
  '';
  machine = scoot: {
    users.users.alice = {
      isNormalUser = true;
      extraGroups = [ "systemd-journal" ];
    };
    hardware.graphics.enable = true;
    fonts.packages = [ pkgs.dejavu_fonts ];
    environment.systemPackages = [
      scoot
      pkgs.perl
    ];
    # Without it logind lets nobody but root ask for another terminal.
    security.polkit.enable = true;
    services.greetd = {
      enable = true;
      # greetd wants to know what comes after it as well.
      settings.default_session.command = "${pkgs.greetd}/bin/agreety --cmd /bin/sh";
      # A session of class "user", as after a login.
      settings.initial_session = {
        user = "alice";
        command = "${pkgs.writeShellScript "session" "exec systemd-cat -t scoot ${scoot}/bin/scoot --tty -- ${pkgs.foot}/bin/foot ${notes}"}";
      };
    };
    virtualisation.memorySize = 1536;
    virtualisation.cores = 2;
    boot.initrd.kernelModules = [
      "virtio_gpu"
      "virtio_input"
    ];
    virtualisation.qemu.options = lib.mkIf pkgs.stdenv.hostPlatform.isx86_64 [
      "-vga none -device virtio-gpu-pci"
    ];
  };
in
pkgs.testers.runNixOSTest {
  name = "scoot-vt-switch";
  globalTimeout = 1200;
  nodes = {
    rust = machine mine.scoot;
    blood = machine mine.scoot-blood;
  };
  testScript = ''
    import hashlib
    from datetime import timedelta

    LETTERS = "abcdefghijklmnopqrstuvwxyz"
    ROUNDS = 6


    def picture(machine, name):
        machine.screenshot(name)
        return hashlib.sha256((machine.out_dir / f"{name}.png").read_bytes()).hexdigest()


    def until(machine, command, seconds=20):
        """Waits for it, and says what there was instead."""
        try:
            machine.wait_until_succeeds(command, timeout=timedelta(seconds=seconds))
        except Exception:
            for ask in (
                command.replace("grep -q", "grep "),
                "cat /sys/class/tty/tty0/active; tail -n 5 /tmp/keys",
                "loginctl list-sessions; loginctl show-seat seat0; loginctl show-session $(loginctl show-seat seat0 -p ActiveSession --value)",
                "ps -u alice -o pid,etimes,args",
                "journalctl -b --no-pager -o short-precise -t scoot -t systemd-logind -t greetd -t polkitd | tail -n 60",
            ):
                machine.log(f"waited for '{command}' and saw, of '{ask}':\n{machine.execute(ask)[1]}")
            machine.screenshot("gave-up")
            raise


    def shown(machine, tty):
        until(machine, f"grep -qx {tty} /sys/class/tty/tty0/active")


    def typed(machine, since):
        """What came in after so many keys: when, and which."""
        lines = machine.succeed(f"tail -n +{since + 1} /tmp/keys").splitlines()
        return [(float(x.split()[0]), (x.split() + ["?"])[1]) for x in lines]


    def play(machine, who):
        """Keys that went missing in each round, and what else is wrong."""
        machine.start()
        until(machine, "test -e /tmp/keys", 120)
        # The keyboard may come seconds after the screen.
        for _ in range(30):
            machine.send_chars("x")
            machine.sleep(timedelta(seconds=1))
            if machine.execute("grep -q x /tmp/keys")[0] == 0:
                break
        until(machine, "grep -q x /tmp/keys", 5)
        machine.sleep(timedelta(seconds=3))
        pid = machine.succeed("pgrep -u alice -o -f -- '--tty -- '").strip()
        home = machine.succeed("cat /sys/class/tty/tty0/active").strip()
        missing, wrong = [], []
        for n in range(ROUNDS):
            since = int(machine.succeed("wc -l < /tmp/keys"))
            machine.send_key("ctrl-alt-f3")
            shown(machine, "tty3")
            machine.sleep(timedelta(seconds=3))
            other = picture(machine, f"{who}-{n}-tty3")
            machine.execute(f"perl ${watch} 8 {pid} > /tmp/watch 2>&1 &")
            machine.sleep(timedelta(seconds=0.5))
            machine.send_key(f"ctrl-alt-f{home[3:]}")
            shown(machine, home)
            # At first only whether it hears and draws at all, some time later.
            if n > 0:
                machine.send_chars(LETTERS)
            machine.sleep(timedelta(seconds=4))
            machine.send_chars("1")
            machine.sleep(timedelta(seconds=1))
            before = picture(machine, f"{who}-{n}-back")
            machine.sleep(timedelta(seconds=5))
            machine.send_chars("2")
            machine.sleep(timedelta(seconds=1))
            after = picture(machine, f"{who}-{n}-typed")
            got = typed(machine, since)
            letters = "".join(k for _, k in got if k in LETTERS)
            if n > 0:
                missing.append(len(LETTERS) - len(letters))
            later = "".join(k for _, k in got if k not in LETTERS)
            machine.log(f"{who}, round {n}: '{letters}' of the letters came, and '{later}' later")
            machine.log("\n".join(machine.succeed("cat /tmp/watch").splitlines() + [f"{t:.3f} key {k}" for t, k in got]))
            for what, bad in {
                "deaf after 4 s": "1" not in [k for _, k in got],
                "deaf after 10 s": "2" not in [k for _, k in got],
                "still the other terminal's picture": before == other,
                "nothing new is drawn": before == after,
                "the control socket is silent": machine.execute("runuser -u alice -- env XDG_RUNTIME_DIR=/run/user/1000 timeout 5 scoot msg version")[0] != 0,
            }.items():
                if bad:
                    wrong.append(f"round {n}: {what}")
            machine.log(f"{who}, round {n}: wrong so far: {wrong or 'nothing'}")
        machine.log(f"{who}'s journal:\n" + machine.succeed("journalctl -b --no-pager -o short-precise -t scoot -t systemd-logind | tail -n 120"))
        machine.shutdown()
        return missing, wrong


    def both():
        """Each has its say, also when the other's machine breaks."""
        start = {}
        for who, machine in (("blood", blood), ("rust", rust)):
            try:
                start[who] = play(machine, who)
            except Exception as broke:
                start[who] = ([len(LETTERS)], [f"it broke: {broke}"])
                machine.crash()
        return start


    start = both()
    for who, (missing, wrong) in start.items():
        print(f"{who}: of {len(LETTERS)} keys typed at once these went missing, round by round: {missing}; wrong: {wrong or 'nothing'}")
    assert not start["blood"][1], start["blood"][1]
    assert not start["rust"][1], start["rust"][1]
    assert max(start["blood"][0]) <= max(start["rust"][0]) + 1, "Blood loses more keys than Rust"
  '';
}
