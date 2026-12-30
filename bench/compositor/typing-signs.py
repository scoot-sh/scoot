#!/usr/bin/env python3
"""typing-signs.py SCOOT...: what a client gets when text is typed for it, on many keyboards.

Each scoot runs headless with a foot of its own in folders that go away again.
Every sign is typed by itself with "scoot msg type" and compared with what
arrives. A sign the program refuses is counted, not wrong; one that arrives as
another is. With two programs it also says what they do not agree on.
"""
import json, os, pathlib, shutil, socket, subprocess, sys, tempfile, time
sys.path.append(os.path.dirname(os.path.abspath(__file__)) + "/.."); import stopped

LATIN = "".join(map(chr, range(0x20, 0x7f))) + "".join(map(chr, range(0xa1, 0x180))) + "€„“”‚‘’–—…«»№•·√ẞșțȘȚŷŵẃẁẅỳ"
CYRILLIC = "".join(map(chr, range(0x400, 0x460))) + "ґҐ"
# Name, layout, variant, options, how often the layout is switched on, more signs.
BOARDS = [("us", "us", "", "", 0, ""), ("de", "de", "", "", 0, ""), ("fr", "fr", "", "", 0, ""), ("ch", "ch", "", "", 0, ""),
    ("ch(fr)", "ch", "fr", "", 0, ""), ("pl", "pl", "", "", 0, ""), ("cz", "cz", "", "", 0, ""), ("us(intl)", "us", "intl", "", 0, ""),
    ("ru", "ru", "", "", 0, CYRILLIC), ("us,de second", "us,de", "", "grp:caps_toggle", 1, ""),
    ("us,ru second", "us,ru", "", "grp:caps_toggle", 1, CYRILLIC), ("de,us first again", "de,us", "", "grp:caps_toggle", 2, "")]

class Session:
    def __init__(self, scoot, board):
        _, layout, variant, options, turns, _ = board
        self.top = tempfile.mkdtemp(prefix="blood-keys-", dir="/tmp")
        for d in ("run", "config", "data", "state", "cache"): os.mkdir(self.top + "/" + d, 0o700)
        keep = {k: v for k, v in os.environ.items() if k in ("PATH", "HOME", "FONTCONFIG_FILE")}
        env = dict(keep, LANG="C.UTF-8", XDG_RUNTIME_DIR=self.top + "/run", XDG_CONFIG_HOME=self.top + "/config", XDG_DATA_HOME=self.top + "/data",
            XDG_STATE_HOME=self.top + "/state", XDG_CACHE_HOME=self.top + "/cache", XKB_DEFAULT_LAYOUT=layout, XKB_DEFAULT_VARIANT=variant, XKB_DEFAULT_OPTIONS=options)
        self.path, self.got = self.top + "/s", self.top + "/got"
        self.log = open(self.top + "/log", "w")
        self.p = subprocess.Popen([scoot, "--headless", "--socket", self.path, "--", "foot", "-c", "/dev/null", "sh", "-c", 'stty raw -echo; : > "$0"; exec cat >> "$0"', self.got],
            env=env, stdout=self.log, stderr=self.log, start_new_session=True, preexec_fn=stopped.tied())
        end = time.time() + 15
        while time.time() < end and not (os.path.exists(self.got) and self.ask({"type": "windows"}).get("windows")): time.sleep(.05)
        if not os.path.exists(self.got): raise SystemExit("no foot: " + pathlib.Path(self.top + "/log").read_text())
        time.sleep(.2)
        for _ in range(turns): self.ask({"type": "key", "keys": "ISO_Next_Group"})
        # Or everything below would be asked of the first layout.
        if turns and self.ask({"type": "keyboard"}).get("index") != turns % 2: raise SystemExit("the layout did not change")
    def ask(self, r):
        try:
            s = socket.socket(socket.AF_UNIX); s.settimeout(20); s.connect(self.path); s.sendall(json.dumps(r).encode() + b"\n"); d = b""
            while not d.endswith(b"\n"):
                more = s.recv(1 << 16)
                if not more: break
                d += more
            s.close(); return json.loads(d)
        except (OSError, ValueError) as e: return {"type": "error", "message": str(e)}
    def typed(self, text):
        """What the program answered, and what arrived up to a line end typed after it."""
        before = os.path.getsize(self.got); a = self.ask({"type": "type", "text": text}); self.ask({"type": "type", "text": "\n"})
        end = time.time() + 5; d = b""
        while time.time() < end:
            with open(self.got, "rb") as f: f.seek(before); d = f.read()
            if d.endswith(b"\r"): break
            time.sleep(.002)
        return a, d[:-1].decode(errors="replace")
    def close(self):
        os.killpg(self.p.pid, 15)
        try: self.p.wait(5)
        except subprocess.TimeoutExpired: os.killpg(self.p.pid, 9); self.p.wait()
        self.log.close(); shutil.rmtree(self.top, ignore_errors=True)

def look(scoot, board):
    s = Session(scoot, board); out = {}
    try:
        name = s.ask({"type": "keyboard"})
        for c in dict.fromkeys(LATIN + board[5]):
            a, got = s.typed(c)
            out[c] = "wrong: " + repr(got) if a["type"] != "error" and got != c or a["type"] == "error" and got else "typed" if a["type"] != "error" else "refused: " + a["message"]
    finally: s.close()
    return name, out

if __name__ == "__main__":
    bad = 0; only = os.environ.get("BOARDS", "").split(";") if os.environ.get("BOARDS") else None
    for b in BOARDS:
        if only and b[0] not in only: continue
        all_ = [look(p, b) for p in sys.argv[1:]]
        for p, (name, out) in zip(sys.argv[1:], all_):
            wrong = {c: v for c, v in out.items() if v.startswith("wrong")}; bad += len(wrong)
            print("%-18s %-40s %s: typed %d, refused %d, wrong %d %s" % (b[0], p[-40:], name.get("name"), sum(v == "typed" for v in out.values()), sum(v.startswith("ref") for v in out.values()), len(wrong), dict(list(wrong.items())[:6]) or ""))
        if len(all_) == 2:
            x, y = all_[0][1], all_[1][1]; diff = [c for c in x if x[c] != y[c]]
            print("%-18s not the same: %d %s" % ("", len(diff), "".join(diff[:60])))
        sys.stdout.flush()
    sys.exit(bad != 0)
