"""The popup of the bar's `looks` module: what it lists, what is worn, its pages, and
what it starts. The `scoot` it finds only writes down how it is called. See popups.py;
this needs LOOKS and WEAR."""
import os, shutil, subprocess, time
from popup_scenes import config


def folder(r, names):
    """The looks there are: each a copy of one that ships."""
    at = r.dir + "/looks"
    shutil.rmtree(at, True)
    os.makedirs(at)
    for n in names:
        shutil.copytree(os.environ["LOOKS"] + "/afterglow", f"{at}/{n}")
        text = open(f"{at}/{n}/look.toml").read()
        open(f"{at}/{n}/look.toml", "w").write(text.replace('name = "afterglow"', f'name = "{n}"'))


def put_on(r, name):
    env = dict(r.env, WAYLAND_DISPLAY="", SCOOT_SOCKET=r.dir + "/none")
    p = subprocess.run([os.environ["WEAR"], "look", "apply", name, "--no-toolkit"], env=env, capture_output=True, text=True)
    if not os.path.exists(r.dir + "/state/look/bar.toml"):
        raise SystemExit(f"no look {name}: {p.stdout}{p.stderr}")


def ready(r, names, more="", scoot=True):
    os.makedirs(r.dir + "/bin")
    if scoot:
        open(r.dir + "/bin/scoot", "w").write(f'#!/bin/sh\necho "$@" >> {r.dir}/called\n')
        os.chmod(r.dir + "/bin/scoot", 0o755)
    folder(r, names)
    # Nothing but what this scene put there is found.
    path = ":".join([r.dir + "/bin"] + [p for p in os.environ["PATH"].split(":") if not os.path.exists(p + "/scoot")])
    r.env.update(SCOOT_LOOKS_DIR=r.dir + "/looks", SCOOT_LOOK_STATE=r.dir + "/state", HOME=r.dir, PATH=path)
    r.config(config('["looks"]', more='\n[looks]\non-right-click = "popup"\n' + more))


def seen(r, what, wait=0.3):
    r.step(what, wait)
    try:
        r.write("called: " + open(r.dir + "/called").read())
        os.unlink(r.dir + "/called")
    except FileNotFoundError:
        pass


def looks_few(r):
    """Two looks: by pointer, by keys, by the control socket, and one that is worn."""
    ready(r, ["afterglow", "linen"])
    r.start()
    seen(r, "no look")
    r.click("looks", "right")
    seen(r, "the popup")
    r.key("Down")
    seen(r, "the first")
    r.key("Down")
    seen(r, "the second")
    r.key("Return")
    seen(r, "chosen")
    put_on(r, "linen")
    r.ask("reload", "--look")
    seen(r, "linen is worn", 0.6)
    r.click("looks", "right")
    seen(r, "the popup marks it", 0.5)
    r.row("looks", 0)
    seen(r, "the pointer on the other")
    r.tap()
    seen(r, "clicked")
    r.on("looks")
    seen(r, "the tooltip", 1.2)
    r.away()
    for action in (("apply", 0), ("apply", 1), ("apply", 2), ("apply", -1), ("apply",), ("page", 0), ("page", 1), ("dance",)):
        r.ask("invoke", "looks", *action)
    seen(r, "asked by the socket")


def looks_many(r):
    """More looks than a page has room for, and names of all kinds."""
    ready(r, [f"look-{i:02}" for i in range(31)] + ["a" * 60, "Größe", "日本", "two words"], "icon = '★'\n")
    put_on(r, "look-20")
    r.start()
    seen(r, "one of many")
    r.click("looks", "right")
    seen(r, "the page it opens at")
    for i in range(5):
        r.key("Up", "Return")
        seen(r, f"the last row, {i + 1}")
    for i in range(3):
        r.key("Down", "Return")
        seen(r, f"the first row, {i + 1}")
    r.key("Escape")
    r.away()
    seen(r, "closed")
    r.ask("invoke", "looks", "page", 2)
    r.ask("invoke", "looks", "popup")
    seen(r, "opened at a page", 0.5)
    r.ask("invoke", "looks", "apply", 9)
    seen(r, "the tenth of it")
    r.ask("invoke", "looks", "page", 99)
    seen(r, "a page that is not there")


def looks_odd(r):
    """Looks come and go while the popup is open; no program to apply one; no looks."""
    ready(r, ["afterglow", "linen"], scoot=False)
    r.start()
    r.click("looks", "right")
    seen(r, "open")
    r.key("Down", "Return")
    seen(r, "nothing to start")
    r.click("looks", "right")
    folder(r, ["other", "linen", "more"])
    r.key("Down", "Return")
    seen(r, "others are there now")
    r.key("Escape")
    r.away()
    r.click("looks", "right")
    seen(r, "opened again")
    r.key("Escape")
    r.away()
    folder(r, [])
    open(r.dir + "/looks/file", "w").close()
    os.makedirs(r.dir + "/looks/empty")
    r.click("looks", "right")
    seen(r, "no looks at all")


LOOKS_SCENES = dict(looks_few=looks_few, looks_many=looks_many, looks_odd=looks_odd)
