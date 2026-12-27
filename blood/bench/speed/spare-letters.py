#!/usr/bin/env python3
"""spare-letters.py BIN FONT WIDE: what a desktop shows of letters that its font lacks.
BIN holds scoot, scootbar, scootlaunch and scootnotify, FONT is the only font by a usual name, WIDE
one with Chinese letters. A word of two of them must not look the same where WIDE is installed as
where it is not, which is two boxes. Each runs in a private headless scoot."""
import os, shutil, sys, tempfile, time
here = os.path.dirname(os.path.realpath(__file__)); BIN, FONT, WIDE = [os.path.realpath(p) for p in sys.argv[1:4]]; sys.argv = [here + "/speed.py", BIN, BIN, "1"]
os.environ["FONT"] = FONT
exec(compile(open(here + "/speed.py").read().split("\nALL = ")[0].replace("os.path.realpath(__file__)", "here + '/speed.py'"), here + "/speed.py", "exec"))
NOTE = "org.freedesktop.Notifications"
def bar(w, word): open(w.dir + "/cfg/scoot/bar.toml", "w").write('left = ["window-title"]\ncenter = []\nright = []\n'); w.start([BIN + "/scootbar", "daemon"]); time.sleep(1); w.start([shutil.which("foot"), "-T", word, shutil.which("cat")])
def launcher(w, word): open(w.dir + "/data/applications/a.desktop", "w").write("[Desktop Entry]\nType=Application\nName=%s\nExec=a\n" % word); w.start([BIN + "/scootlaunch"])
def told(app, title):
    def show(w, word):
        w.start([BIN + "/scootnotify", "daemon"]); time.sleep(1)
        w.call(NOTE, "/org/freedesktop/Notifications", NOTE, "Notify", "susssasa{sv}i", "--", app or word, "0", "", title or word, "b", "0", "0", "0")
    return show
def picture(show, word, wide):
    w = World(bus=True)
    try:
        os.makedirs(w.dir + "/none/fonts"); os.symlink(FONT, w.dir + "/none/fonts/DejaVuSans.ttf")
        if wide: os.symlink(WIDE, w.dir + "/none/fonts/" + os.path.basename(WIDE))
        show(w, word); time.sleep(1.5); w.msg("screenshot", "--out", w.dir + "/shot.png")
        return open(w.dir + "/shot.png", "rb").read()
    finally: w.close()
wrong = 0
for name, show in (("a window's title in the bar", bar), ("a program in the launcher", launcher), ("a notification's title", told("app", "")), ("the app that sent it", told("", "title"))):
    fine = picture(show, "漢字", True) != picture(show, "漢字", False); wrong += not fine
    print("%s %s" % ("ok   " if fine else "WRONG", name), flush=True)
sys.exit(wrong > 0)
