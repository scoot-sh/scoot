#!/usr/bin/env python3
"""Whether `scoot look apply` tells the programs in a terminal to read their theme
again: helix and btop, by the signal that each waits for and no other.

    terminals.py RUST BLOOD LOOKS

Stand-ins of those names write down every signal they get. One is a wrapper of Nix, and one
only begins with the name and is to hear nothing. Both programs of scoot have to
reach the same ones and say the same. Needs `cc`. It ends at once when a real helix or btop
of yours runs, for that would be told too.
"""
import os
import shutil
import signal
import subprocess
import sys
import tempfile
import time

EAR = r"""
#include <signal.h>
#include <stdio.h>
#include <unistd.h>
static int out;
static void on(int n) { char s[8]; write(out, s, snprintf(s, 8, "%d\n", n)); }
int main(int argc, char **argv) {
    out = dup(1);
    for (int n = 1; n < 32; n++) if (n != SIGKILL && n != SIGSTOP) signal(n, on);
    write(out, "up\n", 3);
    alarm(60);
    for (;;) pause();
}
"""
NAMES = ["hx", ".hx-wrapped", "btop", "hx-more"]
WANTED = {"hx": [signal.SIGUSR1], ".hx-wrapped": [signal.SIGUSR1], "btop": [signal.SIGUSR2], "hx-more": []}


def others():
    table = subprocess.run(["ps", "-e", "-o", "uid=", "-o", "comm="], capture_output=True, text=True, check=True)
    for line in table.stdout.splitlines():
        words = line.split(None, 1)
        if len(words) == 2 and words[0] == str(os.getuid()) and os.path.basename(words[1]) in NAMES[:3]:
            return words[1]
    return None


def apply(scoot, looks, folder, ear):
    """What it says of the two, and the signals that each stand-in got."""
    # Without a runtime folder of its own it would ask the bar of whoever runs this.
    home, runtime = os.path.join(folder, "home"), os.path.join(folder, "run")
    os.makedirs(home)
    os.mkdir(runtime, 0o700)
    children = {}
    for name in NAMES:
        at = os.path.join(folder, name)
        shutil.copy(ear, at)
        heard = open(at + ".heard", "w+")
        children[name] = (subprocess.Popen([at], stdout=heard), heard)
    try:
        for name in NAMES:
            until = time.time() + 10
            while os.path.getsize(os.path.join(folder, name + ".heard")) == 0:
                if time.time() > until:
                    sys.exit(f"the stand-in {name} did not start")
                time.sleep(0.01)
        env = {"HOME": home, "XDG_RUNTIME_DIR": runtime, "PATH": os.environ["PATH"], "SCOOT_LOOKS_DIR": looks}
        ran = subprocess.run([scoot, "look", "apply", "linen"], env=env, capture_output=True, text=True, timeout=120)
        time.sleep(0.3)
        got = {}
        for name, (_, heard) in children.items():
            heard.seek(0)
            got[name] = [int(n) for n in heard.read().split()[1:]]
    finally:
        for child, heard in children.values():
            child.kill()
            child.wait()
            heard.close()
    said = [line for line in (ran.stdout + ran.stderr).splitlines() if "helix" in line or "btop" in line]
    return got, ran.returncode, [line.replace(folder, "@") for line in said]


def main():
    if len(sys.argv) != 4:
        sys.exit(__doc__)
    if others() is not None:
        sys.exit(f"{others()} runs, and would be told too")
    rust, blood, looks = (os.path.abspath(p) for p in sys.argv[1:])
    wrong = 0
    with tempfile.TemporaryDirectory() as top:
        top = os.path.realpath(top)
        source = os.path.join(top, "ear.c")
        with open(source, "w") as f:
            f.write(EAR)
        ear = os.path.join(top, "ear")
        subprocess.run(["cc", "-o", ear, source], check=True)
        runs = {}
        for who, scoot in (("rust", rust), ("blood", blood)):
            folder = os.path.join(top, who)
            os.mkdir(folder)
            runs[who] = apply(scoot, looks, folder, ear)
            for name in NAMES:
                good = runs[who][0][name] == WANTED[name]
                wrong += not good
                print(f"{'ok   ' if good else 'WRONG'} {who}: {name} got {runs[who][0][name]}")
        same = runs["rust"][1:] == runs["blood"][1:]
        wrong += not same
        print("ok    both say the same" if same else f"WRONG\n  rust  {runs['rust'][1:]}\n  blood {runs['blood'][1:]}")
    return 1 if wrong else 0


if __name__ == "__main__":
    sys.exit(main())
