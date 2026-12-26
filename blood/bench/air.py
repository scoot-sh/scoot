"""air.py WHAT: made-up WiFi in network namespaces of its own, for the bar's network
popup. Run by wifi.sh, and by the scenes, as root. The radios are the kernel's own
stand-ins (mac80211_hwsim), made inside the namespace: the machine's never sees one.
All names and passwords here are made up.

up      three access points in one namespace, a station in the other
fresh   as it was after up: all on the air, not connected, seen in one order
scan    the station looks again; forgets what is gone
gone    the third access point falls silent
join X  what a user's connect command does: joins X, with the password last chosen
password right|wrong   what join will use
leave   the station disconnects
down    ends all of it"""
import os, signal, socket, struct, subprocess, sys, time

AIR = "/tmp/blood-air"
HERE, THERE = "blood-air-bar", "blood-air-points"
NETS = [("Afterglow Home", 1, "made-up-secret"), ("Linen Cafe", 6, None), ("Passing By", 11, None)]


def run(*a, check=True):
    p = subprocess.run(a, capture_output=True, text=True)
    if check and p.returncode:
        sys.exit(f"air: {' '.join(a)}: {(p.stdout + p.stderr).strip()}")
    return p.stdout


def here(*a, **k):
    return run("ip", "netns", "exec", HERE, *a, **k)


def attr(kind, data):
    return struct.pack("<HH", 4 + len(data), kind) + data + b"\0" * (-len(data) % 4)


def ask(s, family, command, attrs=b"", version=1):
    """One generic netlink request; its answer's attributes."""
    body = struct.pack("<BBH", command, version, 0) + attrs
    s.send(struct.pack("<IHHII", 16 + len(body), family, 1 | 4, 1, 0) + body)
    found = {}
    while True:
        data = s.recv(65536)
        while data:
            size, kind = struct.unpack_from("<IH", data)
            if kind == 2:
                code = -struct.unpack_from("<i", data, 16)[0]
                if code > 0:
                    sys.exit(f"air: netlink: {os.strerror(code)}")
                return found
            at = 20
            while at + 4 <= size:
                n, what = struct.unpack_from("<HH", data, at)
                found[what & 0x3FFF] = data[at + 4 : at + n]
                at += (n + 3) & ~3
            data = data[(size + 3) & ~3 :]


def radio(command, name):
    """Makes (4) or removes (5) the radio called `name`, in this namespace."""
    s = socket.socket(socket.AF_NETLINK, socket.SOCK_RAW, 16)
    s.bind((0, 0))
    family = struct.unpack("<H", ask(s, 16, 3, attr(2, b"MAC80211_HWSIM\0"))[1])[0]
    ask(s, family, command, attr(17, name.encode() + b"\0"))


def pid_of(name):
    try:
        return int(open(f"{AIR}/{name}.pid").read())
    except (OSError, ValueError):
        return 0


def end(name):
    pid = pid_of(name)
    if not pid:
        return
    try:
        # Only what was started from here: its command line names this folder.
        if AIR.encode() in open(f"/proc/{pid}/cmdline", "rb").read():
            os.kill(pid, signal.SIGTERM)
            while os.path.exists(f"/proc/{pid}"):
                time.sleep(0.02)
    except (OSError, ProcessLookupError):
        pass
    if os.path.exists(f"{AIR}/{name}.pid"):
        os.remove(f"{AIR}/{name}.pid")


def point(i):
    if not pid_of(f"point{i}"):
        run("ip", "netns", "exec", THERE, "hostapd", "-B", "-P", f"{AIR}/point{i}.pid", f"{AIR}/point{i}.conf")


def wpa(*a):
    return here("wpa_cli", "-s", AIR, "-p", AIR + "/ctl", "-i", "wlan0", *a)


def until(what, seconds):
    end = time.time() + seconds
    while time.time() < end:
        if what():
            return True
        time.sleep(0.1)
    return False


def state():
    return dict(l.split("=", 1) for l in wpa("status").splitlines() if "=" in l).get("wpa_state")


def heard():
    return [l.split("SSID: ", 1)[1] for l in here("iw", "dev", "wlan0", "scan", "dump").splitlines() if l.strip().startswith("SSID: ")]


def scan(flush=False):
    # Busy while the supplicant scans by itself.
    if not until(lambda: subprocess.run(["ip", "netns", "exec", HERE, "iw", "dev", "wlan0", "scan"] + ["flush"] * flush, capture_output=True).returncode == 0, 10):
        sys.exit("air: no scan was to be had")


def radio_in(ns, command, i, **k):
    run("ip", "netns", "exec", ns, sys.executable, os.path.abspath(__file__), "radio", str(command), f"air{i}", **k)


def up():
    os.makedirs(AIR)
    for ns in (HERE, THERE):
        run("ip", "netns", "add", ns)
        run("ip", "-n", ns, "link", "set", "lo", "up")
    # All before any is moved, or a name would be given twice.
    for i in range(len(NETS) + 1):
        radio_in(HERE, 4, i)
    for i, (name, channel, secret) in enumerate(NETS):
        card = f"wlan{i + 1}"
        here("iw", "phy", f"air{i + 1}", "set", "netns", "name", THERE)
        lock = f"wpa=2\nwpa_key_mgmt=WPA-PSK\nrsn_pairwise=CCMP\nwpa_passphrase={secret}\n" if secret else ""
        open(f"{AIR}/point{i}.conf", "w").write(f"interface={card}\ndriver=nl80211\nssid={name}\nhw_mode=g\nchannel={channel}\n{lock}")
        point(i)
    open(AIR + "/station.conf", "w").write(f"ctrl_interface={AIR}/ctl\nap_scan=1\n")
    here("wpa_supplicant", "-B", "-P", AIR + "/station.pid", "-D", "nl80211", "-i", "wlan0", "-c", AIR + "/station.conf")
    fresh()


def leave():
    wpa("remove_network", "all")
    wpa("disconnect")
    here("ip", "addr", "flush", "dev", "wlan0")


def fresh():
    leave()
    for i in range(len(NETS)):
        point(i)
    open(AIR + "/password", "w").write(NETS[0][2])

    def all_in_order():
        scan(flush=True)
        return heard() == [n[0] for n in NETS]

    if not until(all_in_order, 20):
        sys.exit(f"air: heard only {heard()}")


def join(name):
    leave()
    n = wpa("add_network").strip()
    wpa("set_network", n, "ssid", name.encode().hex())
    secret = open(AIR + "/password").read()
    if name == NETS[0][0]:
        wpa("set_network", n, "psk", f'"{secret}"')
    else:
        wpa("set_network", n, "key_mgmt", "NONE")
    wpa("select_network", n)
    if not until(lambda: state() == "COMPLETED", 6):
        leave()
        sys.exit(f"air: could not join {name}")
    here("ip", "addr", "add", "10.77.0.2/24", "dev", "wlan0")
    here("ip", "route", "add", "default", "via", "10.77.0.1")


def down():
    for name in ("station", "point0", "point1", "point2"):
        end(name)
    # The radios first and one by one. Left to go with their namespaces while the
    # module goes, too, they leave a folder in /sys that no new radio gets past
    # until the machine starts anew.
    for i in range(len(NETS) + 1):
        for ns in (HERE, THERE):
            radio_in(ns, 5, i, check=False)
    if not until(lambda: not os.path.exists("/sys/devices/virtual/mac80211_hwsim"), 5):
        print("air: radios are left")
    for ns in (HERE, THERE):
        run("ip", "netns", "del", ns, check=False)
    subprocess.run(["rm", "-rf", AIR])


what = sys.argv[1]
if what == "gone":
    end("point2")
    scan(flush=True)
elif what == "password":
    open(AIR + "/password", "w").write(NETS[0][2] if sys.argv[2] == "right" else "not-the-secret")
elif what == "radio":
    radio(int(sys.argv[2]), sys.argv[3])
elif what == "join":
    join(sys.argv[2])
else:
    {"up": up, "fresh": fresh, "scan": scan, "leave": leave, "down": down}[what]()
