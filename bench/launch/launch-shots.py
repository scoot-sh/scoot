#!/usr/bin/env python3
"""launch-shots.py SCOOT LAUNCH [WINDOWS]: what the window switcher costs with that many
terminals, each half a screen of 1920 by 1080, on a headless scoot without a GPU: the
processor time of scoot and of the switcher, in milliseconds, for an opening that is held, for
a quick tap, while it stays open and while it is closed; and the memory of both. Needs foot.
Hold two builds against each other for what the pictures on the cards cost."""
import json, os, shutil, subprocess, sys, tempfile, time
scoot, launch = map(os.path.abspath, sys.argv[1:3]); count = int(sys.argv[3]) if len(sys.argv) > 3 else 64
top = tempfile.mkdtemp(prefix="shots-")
for d in ("run", "cfg/scoot", "bin"): os.makedirs(f"{top}/{d}")
os.chmod(top + "/run", 0o700); open(top + "/cfg/scoot/config.toml", "w").close()
env = {"HOME": top, "PATH": os.environ["PATH"], "XDG_RUNTIME_DIR": top + "/run", "XDG_CONFIG_HOME": top + "/cfg", "LANG": "C.UTF-8", "SCOOT_SOCKET": top + "/run/ipc"}
for k in ("FONTCONFIG_FILE",):
    if k in os.environ: env[k] = os.environ[k]
log = open(top + "/log", "w")
def msg(*a): return subprocess.run([scoot, "msg", *map(str, a)], env=env, capture_output=True, text=True).stdout
def ran(p): return int(open(f"/proc/{p.pid}/schedstat").read().split()[0]) / 1e6
def memory(p): return {k: int(v.split()[0]) for k, v in (l.split(":", 1) for l in open(f"/proc/{p.pid}/status")) if k in ("VmRSS", "VmHWM")}
def woken(p): return sum(int(l.split()[1]) for l in open(f"/proc/{p.pid}/status") if "ctxt" in l)
server = subprocess.Popen([scoot, "--headless", "--width", "1920", "--height", "1080", "--", "true"], env={**env, "PATH": "/var/empty"}, stdout=log, stderr=log)
feet, ui = [], None
try:
    while not msg("version"): time.sleep(.05)
    env["WAYLAND_DISPLAY"] = next(n for n in sorted(os.listdir(top + "/run")) if n.startswith("wayland-") and "." not in n)
    for i in range(count):
        feet.append(subprocess.Popen(["foot", "-c", "/dev/null", "sh", "-c", "seq 400; sleep 3000"], env=env, stdout=log, stderr=log))
        if i % 8 == 7: time.sleep(.4)
    while len(json.loads(msg("windows"))["windows"]) < count: time.sleep(.1)
    ui = subprocess.Popen([launch, "--switcher"], env=env, stdout=log, stderr=log); time.sleep(1.5)
    both = (server, ui)
    def cost(what, times, act):
        was = [ran(p) for p in both], [woken(p) for p in both]
        for _ in range(times): act()
        now = [ran(p) for p in both], [woken(p) for p in both]
        print(f"{what}: scoot {(now[0][0]-was[0][0])/times:.2f} ms, switcher {(now[0][1]-was[0][1])/times:.2f} ms, woken {(now[1][0]-was[1][0])/times:.0f} and {(now[1][1]-was[1][1])/times:.0f} times", flush=True)
    def act(a): msg("action", "switcher", a)
    def held(): act("next"); time.sleep(.45); act("cancel"); time.sleep(.1)
    def tap(): act("next"); act("cancel"); time.sleep(.1)
    print(f"{count} windows; memory in KB at rest: scoot {memory(server)}, switcher {memory(ui)}")
    cost("closed for 3 s", 1, lambda: time.sleep(3))
    tap(); cost("a tap", 20, tap)
    held(); cost("held for 0.45 s", 15, held)
    def steps(): act("next"); time.sleep(.4); [(act("next"), time.sleep(.06)) for _ in range(20)]; act("cancel"); time.sleep(.1)
    cost("held, and 20 steps", 3, steps)
    act("next"); time.sleep(1); cost("open for 3 s", 1, lambda: time.sleep(3)); act("cancel"); time.sleep(.5)
    print(f"memory in KB after: scoot {memory(server)}, switcher {memory(ui)}")
finally:
    for p in [ui, *feet, server]:
        if p: p.terminate()
    for p in [ui, *feet, server]:
        if p: p.wait()
    shutil.rmtree(top, ignore_errors=True)
