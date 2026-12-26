"""The network popup on the made-up WiFi of air.py: see wifi.sh."""
import os, subprocess, sys, time
from popup_scenes import config

HERE = os.path.dirname(os.path.abspath(__file__))
AIR = ["sudo", "-n", "env", "PATH=" + os.environ["PATH"], sys.executable, HERE + "/air.py"]


def air(*a):
    subprocess.run(AIR + list(a), check=True)


def pick(r, i, wait):
    """Opens the list, clicks row `i` and lets the connect command come to its end."""
    r.click("network")
    time.sleep(0.4)
    r.row("network", i)
    r.tap()
    r.away()
    time.sleep(wait)


def wifi(r):
    air("fresh")
    join = ", ".join(f'"{a}"' for a in AIR + ["join"])
    r.config(config('["network"]', "tooltip-delay = 100", f'[network]\non-click = "popup"\nconnect-command = [{join}]\n'))
    r.start(1)
    r.step("not connected")
    r.click("network")
    r.step("the networks in the air")
    r.row("network", 1)
    r.step("the pointer on the second")
    r.key("Down")
    r.step("a key: the next")
    r.key("Escape")
    r.away()
    r.step("closed")
    pick(r, 1, 3)
    r.step("the open one joined")
    r.on("network")
    r.step("its tooltip", 0.5)
    air("scan")
    r.click("network")
    r.step("the list, with the one that is ours")
    r.key("Escape")
    r.away()
    air("password", "wrong")
    pick(r, 0, 9)
    r.step("the secured one, by a wrong password")
    air("password", "right")
    air("scan")
    pick(r, 0, 4)
    r.step("and by the right one")
    air("scan")
    r.click("network")
    r.step("the list again")
    r.row("network", 2)
    r.step("the pointer on the third")
    air("gone")
    r.step("which falls silent while its row is lit", 1)
    r.tap()
    r.step("clicked all the same", 1)
    r.key("Escape")
    r.away()
    r.click("network")
    r.step("opened anew", 0.5)
    r.key("Escape")
    r.away()
    r.ask("invoke", "network", "connect", "7")
    r.ask("invoke", "network", "connect", "-1")
    air("leave")
    r.step("left", 1)
    r.click("network")
    r.step("and the list then")
