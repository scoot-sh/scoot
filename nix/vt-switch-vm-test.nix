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
    services.greetd = {
      enable = true;
      settings.default_session = {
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


    def shown(machine, tty):
        machine.wait_until_succeeds(f"grep -qx {tty} /sys/class/tty/tty0/active", timeout=timedelta(seconds=20))


    def typed(machine, since):
        """What came in after so many keys: when, and which."""
        lines = machine.succeed(f"tail -n +{since + 1} /tmp/keys").splitlines()
        return [(float(x.split()[0]), x.split()[1]) for x in lines]


    def play(machine, who):
        """Keys that went missing in each round, and what else is wrong."""
        machine.start()
        machine.wait_until_succeeds("test -e /tmp/keys", timeout=timedelta(seconds=120))
        machine.sleep(timedelta(seconds=5))
        machine.send_chars("x")
        machine.wait_until_succeeds("grep -q x /tmp/keys", timeout=timedelta(seconds=20))
        pid = machine.succeed("pgrep -u alice -o -f -- --tty").strip()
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
            missing.append(len(LETTERS) - len(letters))
            machine.log(f"{who}, round {n}: '{letters}' came, {missing[-1]} are missing")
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
        machine.log(f"{who}'s journal:\n" + machine.succeed("journalctl -b --no-pager -o short-precise -t scoot -t systemd-logind | tail -n 120"))
        machine.shutdown()
        return missing, wrong


    start = {"rust": play(rust, "rust"), "blood": play(blood, "blood")}
    for who, (missing, wrong) in start.items():
        print(f"{who}: of {len(LETTERS)} keys typed at once these went missing, round by round: {missing}; wrong: {wrong or 'nothing'}")
    assert not start["blood"][1], start["blood"][1]
    assert max(start["blood"][0]) <= max(start["rust"][0]) + 1, "Blood loses more keys than Rust"
  '';
}
