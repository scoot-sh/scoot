"""What happens on the buses while a bar watches: see bus-modules.py."""
import json, os, struct, time, zlib
import os, sys; sys.path.insert(0, os.path.dirname(os.path.dirname(os.path.realpath(__file__))))
from fakebus import BUS, PROPS, V

PLAYER, ROOT = "org.mpris.MediaPlayer2.Player", "org.mpris.MediaPlayer2"
MP = "/org/mpris/MediaPlayer2"
ADAPTER, DEVICE, BATTERY = "org.bluez.Adapter1", "org.bluez.Device1", "org.bluez.Battery1"
MANAGER = "org.freedesktop.DBus.ObjectManager"
ITEM, WATCHER = "org.kde.StatusNotifierItem", "org.kde.StatusNotifierWatcher"
HERE = "/StatusNotifierItem"
KEEPER = "/StatusNotifierWatcher"
HCI = "/org/bluez/hci0"


def track(title=None, *artists):
    d = {}
    if title is not None:
        d["xesam:title"] = V("s", title)
    if artists:
        d["xesam:artist"] = V("as", list(artists))
    return V("a{sv}", d)


def player(r, label, name=None, status="Playing", meta=None, **more):
    props = dict(PlaybackStatus=V("s", status), Metadata=meta or track("Title " + label, "Artist"), CanGoNext=V("b", True), CanGoPrevious=V("b", True), CanControl=V("b", True), **more)
    p = r.fake(label, objects={MP: {PLAYER: props}})
    p.own("org.mpris.MediaPlayer2." + (name or label))
    return p


def media(r):
    old = player(r, "early", status="Paused")
    r.start()
    r.step("a paused player that was there first")
    vlc = player(r, "vlc")
    r.step("one that plays appears")
    for what, meta in [
        ("another song", track("Søng ♪ 東京", "Ada", "Bo")),
        ("without an artist", track("No artist")),
        ("without a title", track(None, "Only artist")),
        ("without either", track()),
        ("far too long", track("W" * 400, "Long")),
        ("a bit too long", track("a title that just does not fit in there")),
        ("control characters", track("tab\there\nand \x1b[31mthere" + chr(133), "\x01")),
        ("many artists", track("Fine", "A", *["B" * 50] * 9)),
    ]:
        vlc.set(MP, PLAYER, Metadata=meta)
        r.step(what)
    vlc.set(MP, PLAYER, Metadata=track("Fine", "A"), PlaybackStatus=V("s", "Paused"))
    r.step("paused: the one that played last stays")
    for a in ("play-pause", "next", "next", "previous", "stop"):
        r.act("media", a)
    r.act("media", "next", "3")
    time.sleep(0.3)
    r.act("media", "previous")
    r.step("actions")
    old.set(MP, PLAYER, PlaybackStatus=V("s", "Playing"), CanGoNext=V("b", False), CanGoPrevious=V("b", False))
    r.step("the other plays")
    r.act("media", "next")
    r.act("media", "previous")
    old.set(MP, PLAYER, CanControl=V("b", False))
    time.sleep(0.1)
    r.act("media", "play-pause")
    r.step("it cannot skip, and takes no commands")
    old.close()
    r.step("it crashes")
    vlc.set(MP, PLAYER, PlaybackStatus=V("s", "Playing"))
    time.sleep(0.2)
    for b in ("left", "right", "middle"):
        r.click("media", b)
        time.sleep(0.3)
    r.scroll("media", 15)
    time.sleep(0.3)
    r.scroll("media", -15)
    r.step("the pointer on it")
    r.away()
    vlc.objects[MP][PLAYER].update(Metadata=track("Asked for"))
    vlc.changed(MP, PLAYER, {}, ["Metadata"])
    r.step("only told that it changed")
    vlc.changed(MP, PLAYER, dict(PlaybackStatus=V("i", 3), Metadata=V("s", "no"), CanGoNext=V("s", "yes")))
    r.step("wrong types")
    vlc.changed(MP, PLAYER, dict(Metadata=V("a{sv}", {"xesam:title": V("i", 1), "xesam:artist": V("s", "one")})))
    r.step("wrong types within")
    vlc.changed(MP, PLAYER, dict(PlaybackStatus=V("s", "Dancing")))
    r.step("an unknown status")
    vlc.set(MP, PLAYER, PlaybackStatus=V("s", "Playing"), Metadata=track("Back", "A"))
    liar = r.fake("liar")
    liar.changed(MP, PLAYER, dict(Metadata=track("Lies")))
    liar.signal("/org/freedesktop/DBus", BUS, "NameOwnerChanged", "sss", ("org.mpris.MediaPlayer2.vlc", vlc.name, ""))
    r.step("lies from another connection")
    vlc.changed(MP, PLAYER, dict(Metadata=track("x" * 1_000_000)))
    r.step("a title of a megabyte")
    vlc.changed(MP, PLAYER, dict(Metadata=V("a{sv}", {"mpris:art": V("ay", b"x" * 6_000_000), "xesam:title": V("s", "Heavy")})))
    r.step("a message of six megabytes")
    vlc.set(MP, PLAYER, Metadata=track("Light", "A"))
    r.step("and it goes on")
    heir = r.fake("heir", objects={MP: {PLAYER: dict(PlaybackStatus=V("s", "Paused"), Metadata=track("Heir"))}})
    vlc.own("org.mpris.MediaPlayer2.vlc", 1)
    heir.own("org.mpris.MediaPlayer2.vlc", 2)
    r.step("its name taken over by another")
    vlc.changed(MP, PLAYER, dict(Metadata=track("Not any more")))
    r.step("which the old one cannot undo")
    heir.broken = True
    heir.changed(MP, PLAYER, {}, ["Metadata"])
    r.step("it fails to answer")
    heir.broken = False
    heir.set(MP, PLAYER, PlaybackStatus=V("s", "Playing"))
    r.step("and does again")
    vlc.close()
    heir.close()
    r.step("all gone")
    many = [player(r, f"p{i}", f"p{i}.instance{i}", "Stopped") for i in range(12)]
    r.step("twelve that are stopped")
    many[11].set(MP, PLAYER, PlaybackStatus=V("s", "Playing"))
    r.step("the twelfth plays")
    many[3].set(MP, PLAYER, PlaybackStatus=V("s", "Playing"))
    r.step("and the fourth")
    many[3].close()
    r.step("which goes")
    for f in many:
        f.close()
    r.step("all go")


def device(name, connected=True, battery=None, **more):
    d = {DEVICE: dict(Name=V("s", name), Alias=V("s", name), Connected=V("b", connected), Paired=V("b", True), **more)}
    if battery is not None:
        d[BATTERY] = dict(Percentage=V("y", battery))
    return d


def bluez(r, objects, label="bluez"):
    b = r.fake(label, "system", objects)
    b.own("org.bluez")
    return b


def bluetooth(r):
    r.start()
    r.step("no BlueZ")
    for a in ("toggle", "menu"):
        r.act("bluetooth", a)
    b = bluez(r, {"/org/bluez": {"org.bluez.AgentManager1": {}}, HCI: {ADAPTER: dict(Powered=V("b", False), Address=V("s", "00:11"))}})
    r.step("an adapter that is off")
    r.act("bluetooth", "menu")
    r.act("bluetooth", "toggle")
    r.act("bluetooth", "toggle", "1")
    r.act("bluetooth", "dance")
    r.click("bluetooth")
    r.click("bluetooth", "right")
    r.scroll("bluetooth", 15)
    r.step("told to turn on: it says itself what comes of it")
    r.away()
    b.set(HCI, ADAPTER, Powered=V("b", True))
    r.step("it is on")
    head, mouse = HCI + "/dev_AA", HCI + "/dev_00"
    b.objects[head] = device("Head phones", battery=80)
    b.objects[mouse] = device("Møuse", False)
    b.changed(mouse, DEVICE, dict(Connected=V("b", False)))
    r.step("devices it learns of by a change of an unknown one")
    r.act("bluetooth", "menu")
    r.act("bluetooth", "menu")
    time.sleep(0.5)
    r.write("the menu read: " + (open(r.dir + "/menu").read() if os.path.exists(r.dir + "/menu") else "nothing"))
    b.set(head, BATTERY, Percentage=V("y", 79))
    r.step("a battery's level")
    b.set(mouse, DEVICE, Connected=V("b", True))
    r.step("two devices")
    b.set(head, DEVICE, Connected=V("b", False))
    r.step("one of them")
    b.set(mouse, DEVICE, Name=V("s", "n" * 300))
    r.step("a long name")
    b.set(mouse, DEVICE, Name=V("s", "a\nb\x07c"))
    r.step("control characters")
    b.changed(mouse, DEVICE, dict(Connected=V("s", "yes"), Name=V("u", 7)))
    r.step("wrong types")
    b.objects[mouse][DEVICE]["Name"] = V("s", "Asked for")
    b.changed(mouse, DEVICE, {}, ["Name"])
    r.step("only told that it changed")
    del b.objects[mouse][DEVICE]["Name"]
    b.objects[mouse][DEVICE]["Alias"] = V("s", "Alias")
    b.changed(mouse, DEVICE, {}, ["Name"])
    r.step("an alias only")
    b.signal("/org/bluez", MANAGER, "InterfacesAdded", "oa{sa{sv}}", (HCI + "/dev_BB", device("Added", battery=5)))
    r.step("one added, told from /org/bluez")
    b.signal("/org/bluez", MANAGER, "InterfacesRemoved", "oas", (HCI + "/dev_BB", [DEVICE, BATTERY]))
    r.step("and removed")
    liar = r.fake("liar", "system")
    liar.changed(mouse, DEVICE, dict(Connected=V("b", False)))
    liar.signal("/org/freedesktop/DBus", BUS, "NameOwnerChanged", "sss", ("org.bluez", b.name, liar.name))
    r.step("lies from another connection")
    b.set(HCI, ADAPTER, Powered=V("b", False))
    r.step("off")
    b.set(HCI, ADAPTER, Powered=V("b", True))
    time.sleep(0.2)
    b.close()
    r.step("BlueZ crashes")
    b = bluez(r, {HCI: {ADAPTER: dict(Powered=V("b", True))}, mouse: device("Again", battery=1)}, "bluez2")
    r.step("and is back")
    r.stop_bus("system")
    r.step("the bus goes")
    r.act("bluetooth", "toggle")
    r.start_bus("system")
    b = bluez(r, {HCI: {ADAPTER: dict(Powered=V("b", True))}, mouse: device("Once more", battery=100)}, "bluez3")
    r.until("bluetooth")
    r.step("and is back, with BlueZ")


def manager(r):
    """Where the bars are meant to differ: what BlueZ says from its root."""
    r.start()
    b = bluez(r, {HCI: {ADAPTER: dict(Powered=V("b", True))}})
    r.step("an adapter")
    b.signal("/", MANAGER, "InterfacesAdded", "oa{sa{sv}}", (HCI + "/dev_BB", device("Added", battery=5)))
    r.step("a device added, told from /")
    b.signal("/", MANAGER, "InterfacesRemoved", "oas", (HCI + "/dev_BB", [DEVICE, BATTERY]))
    r.step("and removed")
    b.close()
    objects = {f"/org/bluez/hci{n}": {ADAPTER: dict(Powered=V("b", True))} for n in range(9)}
    objects["/org/bluez/hci9/dev"] = device("Beyond")
    b = bluez(r, objects, "nine")
    r.step("nine adapters and a device")


def pixmap(side, argb=(255, 200, 60, 60), other=(255, 40, 90, 220)):
    """A square with a diagonal of another color."""
    return (side, side, b"".join(bytes(other if abs(x - y) <= side // 6 else argb) for y in range(side) for x in range(side)))


def item(r, label, pixmaps=None, status="Active", title=None, **more):
    props = dict(Id=V("s", label), Title=V("s", title or label), Status=V("s", status))
    if pixmaps is not None:
        props["IconPixmap"] = V("a(iiay)", pixmaps)
    props.update(more)
    return r.fake(label, objects={HERE: {ITEM: props}})


def register(r, f, what=HERE):
    got = f.call(WATCHER, KEEPER, WATCHER, "RegisterStatusNotifierItem", "s", (what,))
    r.write(f"{f.label} registers {what}: {got}")


def news(f, member, **props):
    f.objects[HERE][ITEM].update(props)
    status = member == "NewStatus" and props["Status"].value
    f.signal(HERE, ITEM, member, *(("s", (status,)) if isinstance(status, str) else ()))


def png(path, side, rgba, kind=6):
    os.makedirs(os.path.dirname(path), exist_ok=True)
    n = {6: 4, 2: 3, 0: 1, 4: 2}[kind]
    rows = b"".join(b"\0" + bytes(rgba[:n]) * side for _ in range(side))
    chunk = lambda t, d: struct.pack(">I", len(d)) + t + d + struct.pack(">I", zlib.crc32(t + d))
    open(path, "wb").write(b"\x89PNG\r\n\x1a\n" + chunk(b"IHDR", struct.pack(">IIBBBBB", side, side, 8, kind, 0, 0, 0)) + chunk(b"IDAT", zlib.compress(rows)) + chunk(b"IEND", b""))


def tray(r):
    first = item(r, "first", [pixmap(22)])
    first.own("org.kde.StatusNotifierItem-77-1")
    r.start()
    r.step("an item with a name, there before the bar")
    a = item(r, "a", [pixmap(16), pixmap(32, (255, 30, 180, 90)), pixmap(48)])
    register(r, a)
    r.step("one registers its path, with three sizes")
    b = item(r, "b", [pixmap(24, (128, 255, 255, 255), (0, 255, 0, 0))])
    b.own("org.example.B")
    register(r, b, "org.example.B")
    r.step("one its name, half transparent")
    wide = item(r, "wide", [(40, 10, bytes((255, 250, 220, 20)) * 400)])
    register(r, wide)
    r.step("a wide one")
    news(a, "NewTitle", Title=V("s", "Ä new\ntitle " + "t" * 200))
    r.step("a new title")
    for status in ("Passive", "NeedsAttention", "Active"):
        news(a, "NewStatus", Status=V("s", status))
        r.step(status)
    news(a, "NewIcon", IconPixmap=V("a(iiay)", [pixmap(64, (255, 0, 0, 255))]))
    r.step("a new icon")
    news(b, "NewToolTip", Title=V("s", ""), ToolTip=V("(sa(iiay)ss)", ("", [], "Tip title", "Tip text")))
    r.step("a tooltip instead of a title")
    for act in ("activate", "secondary", "wheel-up", "wheel-down", "menu"):
        for n in ("0", "3", "4", "-1"):
            r.act("tray", act, n)
        r.act("tray", act)
    r.act("tray", "menu-select", "1")
    r.act("tray", "menu-drill", "1")
    r.act("tray", "menu-back")
    r.act("tray", "popup")
    r.step("actions")
    for x in (12, 32, 27, 52):
        for button in ("left", "right", "middle"):
            r.click("tray", button, x)
        r.scroll("tray", -15, x)
        r.scroll("tray", 45, x)
        time.sleep(0.05)
    r.step("the pointer on each, and between")
    r.away()
    b.objects[HERE][ITEM].update(Menu=V("o", "/menu"), ItemIsMenu=V("b", True))
    news(b, "NewStatus", Status=V("s", "Active"))
    time.sleep(0.2)
    for x in (12, 32, 52, 72):
        r.click("tray", "left", x)
    for n in "0123":
        r.act("tray", "menu", n)
    r.step("an item that is a menu")
    r.away()
    for what, sizes in [
        ("no icon any more", []),
        ("too large", [(300, 300, b"\xff" * 360000)]),
        ("larger than are kept, so the smallest", [(128, 128, b"\xff\x20\xa0\xe0" * 16384), (200, 100, b"\xff\xff\x00\x00" * 20000)]),
        ("sizes that lie", [(-4, 16, b""), (16, 16, b"\xff" * 10), (0, 0, b""), (2147483647, 2147483647, b"1234")]),
        ("one lies, one does not", [(16, 16, b"\xff" * 10), pixmap(20)]),
        ("thirty sizes", [pixmap(s) for s in range(10, 40)]),
    ]:
        news(a, "NewIcon", IconPixmap=V("a(iiay)", sizes))
        r.step(what)
    news(a, "NewIcon", IconPixmap=V("s", "no"), Title=V("u", 1), Status=V("i", 1), ItemIsMenu=V("s", "x"))
    r.step("wrong types")
    liar = r.fake("liar")
    liar.signal(HERE, ITEM, "NewIcon")
    liar.signal("/org/freedesktop/DBus", BUS, "NameOwnerChanged", "sss", (a.name, a.name, ""))
    liar.signal(KEEPER, WATCHER, "StatusNotifierItemRegistered", "s", (liar.name,))
    r.step("lies from another connection")
    a.close()
    r.step("it crashes")
    b.release("org.example.B")
    r.step("a name given up")
    ask = r.fake("ask")
    ask.match(f"type='signal',interface='{WATCHER}'")
    for q in (
        (PROPS, "GetAll", "s", (WATCHER,)), (PROPS, "Get", "ss", (WATCHER, "RegisteredStatusNotifierItems")), (PROPS, "Get", "ss", ("org.freedesktop.StatusNotifierWatcher", "ProtocolVersion")),
        (PROPS, "Get", "ss", (WATCHER, "IsStatusNotifierHostRegistered")), (PROPS, "Get", "ss", (WATCHER, "Nope")), (PROPS, "Get", "ss", ("x.y", "ProtocolVersion")), (PROPS, "Get", "s", (WATCHER,)),
        (PROPS, "GetAll", "u", (3,)), (PROPS, "GetAll", "", ()), (PROPS, "Set", "ssv", (WATCHER, "ProtocolVersion", V("i", 3))), ("org.freedesktop.DBus.Introspectable", "Introspect", "", ()),
        ("org.freedesktop.DBus.Peer", "Ping", "", ()), ("org.freedesktop.DBus.Peer", "GetMachineId", "", ()), (WATCHER, "RegisterStatusNotifierItem", "u", (1,)), (WATCHER, "RegisterStatusNotifierItem", "s", ("not a name",)),
        (WATCHER, "RegisterStatusNotifierItem", "s", ("/bad//path",)), (WATCHER, "RegisterStatusNotifierItem", "s", ("",)), (WATCHER, "RegisterStatusNotifierHost", "s", ("me",)), (WATCHER, "Nope", "", ()), ("a.b", "Nope", "", ()),
    ):
        r.write(f"asked {q}: {ask.call(WATCHER, KEEPER, *q)}")
    r.write(f"asked elsewhere: {ask.call(WATCHER, '/x', WATCHER, 'Nope')}")
    r.step("what the watcher answers")
    r.write("heard: " + str(sorted(str((m, args)) for _, _, i, m, args in ask.heard if i == WATCHER)))


def limits(r):
    r.start()
    ear = r.fake("ear")
    r.uneven = True  # Which events fall together is up to the clock.
    ear.match(f"type='signal',interface='{WATCHER}'")
    paths = [f"/i{n}" for n in range(12)]
    crowd = r.fake("crowd", objects={p: {ITEM: dict(Status=V("s", "Active"), IconPixmap=V("a(iiay)", [pixmap(22, (255, 20 * n, 100, 100))]), Title=V("s", p))} for n, p in enumerate(paths)})
    for p in paths:
        register(r, crowd, p)
    r.step("twelve from one program")
    crowd.signal("/i0", ITEM, "NewTitle")
    r.step("the first of them speaks")
    more = [item(r, f"m{n:02}", [pixmap(16, (255, 100, 6 * n, 200))]) for n in range(30)]
    for m in more:
        register(r, m)
        time.sleep(0.02)
    r.step("thirty more")
    for m in more[:10]:
        m.close()
    r.step("ten go")
    register(r, more[29])
    r.step("there is room again")
    dead = item(r, "dead")
    register(r, dead, "org.example.Nobody")
    r.step("a name nobody has")
    dead.broken = True
    register(r, dead, "/other")
    r.step("an object that fails")
    dead.broken = False
    register(r, dead, "/nothing")
    r.step("an object that is not there")
    r.write("told: " + str(sorted(str((m, a)) for _, _, i, m, a in ear.heard if i == WATCHER)))


def together(r):
    """Where the bars are meant to differ: several items of one program."""
    r.start()
    ear = r.fake("ear")
    ear.match(f"type='signal',interface='{WATCHER}'")
    f = r.fake("two", objects={p: {ITEM: dict(Status=V("s", "Active"), IconPixmap=V("a(iiay)", [pixmap(22)]), Title=V("s", "old " + p))} for p in ("/a", "/b")})
    register(r, f, "/a")
    register(r, f, "/b")
    r.step("two items")
    f.objects["/b"][ITEM]["Title"] = V("s", "new")
    f.signal("/b", ITEM, "NewTitle")
    r.step("the second has a new title")
    f.close()
    r.step("both go")
    r.write("told: " + str(sorted(str((m, a)) for _, _, i, m, a in ear.heard if i == WATCHER)))


def themed(r):
    d = r.dir
    png(f"{d}/data/icons/hicolor/24x24/apps/blue.png", 24, (30, 60, 255, 255))
    png(f"{d}/more/icons/hicolor/24x24/apps/blue.png", 24, (255, 0, 0, 255))
    png(f"{d}/more/icons/hicolor/256x256/apps/big.png", 256, (0, 200, 100, 255))
    png(f"{d}/more/icons/hicolor/scalable/apps/scal.png", 48, (200, 0, 200), 2)
    png(f"{d}/more/icons/flat.png", 32, (180, 120), 4)
    png(f"{d}/own/mine.png", 22, (90,), 0)
    png(f"{d}/own/hicolor/22x22/apps/blue.png", 22, (255, 255, 0, 128))
    png(f"{d}/own/huge.png", 513, (90,), 0)
    png(f"{d}/secret/secret.png", 24, (255, 255, 255, 255))
    os.symlink(f"{d}/secret/secret.png", f"{d}/own/link.png")
    os.symlink(f"{d}/secret", f"{d}/own/hicolor/24x24")
    os.makedirs(f"{d}/own/hicolor/48x48/apps/dir.png")
    os.mkfifo(f"{d}/own/fifo.png")
    open(f"{d}/own/bad.png", "wb").write(open(f"{d}/own/mine.png", "rb").read()[:60])
    open(f"{d}/own/empty.png", "wb").write(b"")
    r.start()
    a = item(r, "a", IconName=V("s", "blue"))
    register(r, a)
    r.step("by name: the user's own theme first")
    for name in ("big", "scal", "flat", "flat.png", "flat.PNG", "blue.svg", "nothing", "../data/icons/flat", ".flat", "", "x" * 129, "blue"):
        news(a, "NewIcon", IconName=V("s", name))
        r.step(f"called {name[:30]}")
    a.objects[HERE][ITEM]["IconThemePath"] = V("s", f"{d}/own")
    for name in ("blue", "mine", "huge", "link", "dir", "fifo", "bad", "empty", "big"):
        news(a, "NewIcon", IconName=V("s", name))
        r.step(f"called {name}, with a place of its own")
    for place in (f"{d}/own/../secret", "secret", f"{d}/secret", f"{d}/gone"):
        news(a, "NewIcon", IconName=V("s", "secret"), IconThemePath=V("s", place))
        r.step(f"the place {r.plain(place)}")
    news(a, "NewStatus", Status=V("s", "NeedsAttention"), IconName=V("s", "blue"), AttentionIconName=V("s", "big"))
    r.step("the attention icon")
    news(a, "NewAttentionIcon", AttentionIconName=V("s", ""), OverlayIconName=V("s", "big"))
    r.step("an attention icon called nothing")
    news(a, "NewStatus", Status=V("s", "Active"), IconPixmap=V("a(iiay)", [pixmap(22)]))
    r.step("a pixmap goes before a name")


def host(r):
    """Another program is the watcher."""
    w = r.fake("watcher")
    a = item(r, "a", [pixmap(22)])
    b = item(r, "b", [pixmap(22, (255, 0, 0, 0))])
    listed = [f"{a.name}{HERE}", "nonsense", "/x"]
    serve = lambda path, interface, member, args, sender: ("v", (V("as", listed),)) if member == "Get" else ("", ())
    w.serve = serve
    w.own(WATCHER, 1)
    r.start()
    r.step("what it lists")
    w.signal(KEEPER, WATCHER, "StatusNotifierItemRegistered", "s", (b.name + HERE,))
    r.step("one more")
    w.signal(KEEPER, WATCHER, "StatusNotifierItemUnregistered", "s", (a.name + HERE,))
    r.step("one less")
    news(b, "NewTitle", Title=V("s", "Bee"))
    r.step("a title")
    w.close()
    r.step("the watcher goes: the bar takes over")
    register(r, a)
    r.step("one registers with the bar")
    thief = r.fake("thief")
    listed[:] = [b.name + HERE]
    thief.serve = serve
    r.write(f"thief: {thief.own(WATCHER, 2)}")
    r.step("another takes the name")
    r.stop_bus("session")
    r.step("the bus goes")
    r.act("tray", "activate", "0")
    r.act("media", "next")
    r.start_bus("session")
    first = player(r, "first", status="Paused")
    r.until("media")
    c = item(r, "c", [pixmap(22, (255, 255, 0, 255))])
    while c.call(BUS, "/org/freedesktop/DBus", BUS, "GetNameOwner", "s", (WATCHER,))[0][:1] != ":":
        time.sleep(0.2)  # The tray's own connection may be later.
    register(r, c)
    p = player(r, "vlc")
    r.step("and is back", 1)


def reload(r):
    """The config changes while everything is on show."""
    p = player(r, "vlc")
    player(r, "mpd", status="Paused")
    a = item(r, "a", [pixmap(22)])
    b = bluez(r, {HCI: {ADAPTER: dict(Powered=V("b", True))}, HCI + "/dev_1": device("Dev", battery=50)})
    r.start()
    register(r, a)
    r.step("all on show")
    r.config(more='[media]\nplayer = "mpd"\nmax-width = 60\nicon-playing = "p"\n[bluetooth]\nshow-text = false\nconnected-only = true\nicon-connected = "c"\n[tray]\nscroll-convention = "qt"\n')
    r.step("other settings", 0.8)
    r.scroll("tray", 1)
    r.step("scrolled the other way")
    b.set(HCI + "/dev_1", DEVICE, Connected=V("b", False))
    r.step("nothing connected: hidden")
    r.config(right='["media"]')
    r.step("bluetooth and tray are gone", 0.8)
    p.changed(MP, PLAYER, dict(Metadata=track("Unheard")))
    r.act("bluetooth", "toggle")
    r.config(right='[]')
    r.step("no bus is needed", 0.8)
    r.config()
    r.step("all three again", 1)
    register(r, a)
    r.step("the item registers again")
    r.config(more="[tray]\nnope = 1\n")
    r.step("a file that is refused changes nothing", 0.8)
    r.uneven = True


def settings(r):
    """Which settings each bar takes."""
    r.uneven = True
    r.start()
    long = "p" * 200
    for table, lines in dict(
        media=['player = "vlc"', 'player = ""', 'player = " "', 'player = "a b"', 'player = "org.mpris.MediaPlayer2.vlc"', 'player = "é"', f'player = "{long}"', f'player = "{long}p"', "player = 1", "max-width = 0", "max-width = 1", "max-width = 4096", "max-width = 4097", "max-width = -1", "max-width = 1.5",
               "show-text = 0", 'icon = "xy"', 'icon = ""', 'icon-path = "M0 0H4V4z"', 'icon-path = "nope"', 'icon-playing = "a"\nicon-playing-path = "M0 0H4V4z"', 'icon-paused = "a"\nicon-playing-path = "M0 0H4V4z"', "nope = 1",
               'on-click = "next"', 'on-click = "stop"', 'on-click = "menu"', 'on-scroll-up = "previous"', 'on-click = ["true"]', 'on-click = []', "margin = 3", 'on-click = "next 1"'],
        bluetooth=['menu-command = ["a"]', "menu-command = []", 'menu-command = [""]', 'menu-command = "a"', "menu-command = [1]", "connected-only = true", 'connected-only = "x"', "show-text = false", 'icon-on = "a"', 'icon-off = "a"\nicon-off-path = "M0 0H4V4z"', 'icon-connected-path = "M0 0H4V4z"', 'icon-charging = "a"', 'on-click = "toggle"', 'on-click = "menu"', 'on-click = "connect"', "nope = 1"],
        tray=['scroll-convention = "qt"', 'scroll-convention = "gtk"', 'scroll-convention = "freedesktop"', 'scroll-convention = "kde"', 'scroll-convention = "libappindicator"', 'scroll-convention = "sni"', "scroll-convention = 1", 'on-click = "activate"', 'on-right-click = "menu"', 'on-click = "secondary"', 'on-scroll-up = "wheel-up"', 'on-scroll-down = "wheel-down"', 'on-click = "menu-select"', 'on-click = "menu-drill"', 'on-click = "menu-back"', 'on-click = "nope"', 'icon = "a"', "show-text = true"],
    ).items():
        for line in lines:
            r.config(more=f"[{table}]\n{line}\n", reload=False)
            r.write(f"{table}: {line}: {'refused' if 'scootbar:' in r.msg('reload') else 'taken'}")
    r.config(right='["media", "media"]', reload=False)
    r.write(f"media twice: {'refused' if 'scootbar:' in r.msg('reload') else 'taken'}")
    r.step("the last that was taken")


def idle(r):
    """What it costs to wait, and how many sockets are open."""
    r.uneven = True
    r.config(right="[]", reload=False)
    r.start()
    none = r.sockets()
    r.config()
    time.sleep(1)
    three = r.sockets()
    player(r, "vlc")
    register(r, item(r, "a", [pixmap(22)]))
    bluez(r, {HCI: {ADAPTER: dict(Powered=V("b", True))}, HCI + "/dev_1": device("Dev", battery=50)})
    time.sleep(2)
    before, woken = r.cost(), r.woken()
    time.sleep(20)
    after = r.cost()
    print(f"idle, {r.bar}: {none} sockets without the modules, {three} with; in 20 s {after[0] - before[0]} ms of processor time, woken {r.woken() - woken} times; {after[1]} KB of its own memory", flush=True)


def flood(r):
    p = player(r, "vlc")
    a = item(r, "a", [pixmap(22)])
    b = bluez(r, {HCI: {ADAPTER: dict(Powered=V("b", True))}, HCI + "/dev_1": device("Dev", battery=50)})
    r.start()
    register(r, a)
    time.sleep(0.3)
    before, lines = r.cost(), r.told()
    a.calls = []
    for i in range(3000):
        p.changed(MP, PLAYER, dict(Metadata=track(f"Song {i}")))
        a.signal(HERE, ITEM, "NewIcon")
        b.changed(HCI + "/dev_1", BATTERY, dict(Percentage=V("y", i % 100)))
    p.set(MP, PLAYER, Metadata=track("The last"))
    b.set(HCI + "/dev_1", BATTERY, Percentage=V("y", 42))
    time.sleep(1.5)
    after = r.cost()
    print(f"flood, {r.bar}: 9000 signals took {after[0] - before[0]} ms of processor time, {after[1]} KB of its own memory (before: {before[1]}); {r.told() - lines} events, the item was read {len(a.calls)} times", flush=True)
    a.calls = []
    r.step("after a flood")
    r.uneven = True


SCENES = dict(media=media, bluetooth=bluetooth, tray=tray, limits=limits, themed=themed, host=host, flood=flood, manager=manager, together=together, reload=reload, settings=settings, idle=idle)
