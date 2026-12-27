#!/usr/bin/env python3
"""stopped-test.py [FOLDER]: whether a scene that is told to stop, at any moment of its
wait for a program, ends that program, cleans up and ends itself. FOLDER: where the
stopped.py to try is."""
import os, random, subprocess, sys, time
AT = os.path.realpath(sys.argv[1] if sys.argv[1:] else os.path.dirname(__file__))
SCENE = '''
import atexit, os, signal, subprocess, sys
sys.path.insert(0, sys.argv[1]); import stopped; stopped.on_term()
# Not with our pipe: left behind, it would look as if the scene hung.
p = subprocess.Popen(["sleep", "30"], stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
atexit.register(lambda: print("cleaned up", flush=True))
def clean():
    if p.poll() is None: p.kill(); p.wait()
atexit.register(clean)
# Only now: told to stop before, on a busy machine, it had nothing yet that cleans up.
print(p.pid, flush=True)
if sys.argv[2] == "held": p._waitpid_lock.acquire(); os.kill(os.getpid(), signal.SIGTERM)
while True: p.poll()
'''


def tried(how):
    # -P: not the stopped.py of the folder where this was started.
    c = subprocess.Popen([sys.executable, "-P", "-c", SCENE, AT, how], stdout=subprocess.PIPE, stderr=subprocess.PIPE, text=True)
    # Byte by byte: what readline() reads beyond the line, communicate() does not find.
    kid = ""
    while (x := os.read(c.stdout.fileno(), 1)) not in (b"", b"\n"): kid += x.decode()
    if not kid: return "it did not start: " + c.stderr.read()[-200:]
    if how != "held": time.sleep(random.random() * .003); c.terminate()
    try: out, err = c.communicate(timeout=5)
    except subprocess.TimeoutExpired: c.kill(); c.wait(); subprocess.run(["kill", "-9", kid], stderr=subprocess.DEVNULL); return "it hangs"
    left = os.path.exists(f"/proc/{kid}")
    if left: subprocess.run(["kill", "-9", kid], stderr=subprocess.DEVNULL)
    return "ok" if out == "cleaned up\n" and c.returncode == 1 and not left else f"exit {c.returncode}, said {out!r}, {err[-200:]!r}, its program {'lives' if left else 'is gone'}"


bad = 0
for how, times in (("held", 1), ("at any moment", 60)):
    ends = [tried(how) for _ in range(times)]; wrong = [e for e in ends if e != "ok"]; bad += len(wrong)
    print(f"{'BAD ' if wrong else 'ok  '} told to stop, {how}: {len(wrong)} of {times} wrong {wrong[:1] or ''}", flush=True)
sys.exit(bad > 0)
