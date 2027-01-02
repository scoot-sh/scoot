#!/usr/bin/env bash
# distro-inside.sh KIND: what distro.sh runs in the clean system, as its root.
# /p has the packages, /p/rust/old and /p/rust/new those of Rust, /out takes the pictures.
set -euo pipefail
kind=$1
[ -f /run/.containerenv ] && [ -d /p ] || { echo "only for distro.sh's containers" >&2; exit 2; }
bad=0 ran=0
ok() { ran=$((ran + 1)); }
wrong() { ran=$((ran + 1)); bad=$((bad + 1)); echo "FAILED $*"; }
want() { # NAME COMMAND...: it must succeed
    local name=$1; shift
    if "$@" >/tmp/want 2>&1; then ok; else wrong "$name"; tail -15 /tmp/want | sed 's/^/    /'; fi
}
quiet() { "$@" >/tmp/quiet 2>&1 || { tail -40 /tmp/quiet; echo "FAILED to prepare: $*"; exit 1; }; }
soon() { # SECONDS COMMAND...: until it succeeds
    local end=$((SECONDS + $1)); shift
    until "$@" >/dev/null 2>&1; do [ $SECONDS -lt $end ] || return 1; sleep .2; done
}

names=() docs=/usr/share/doc
rust=(scoot scootbg scootbar scootlaunch scootnotify scoot-globalshortcuts-portal scootgreet)
case $kind in
deb)
    export DEBIAN_FRONTEND=noninteractive
    # Images leave documents out when they install.
    rm -f /etc/dpkg/dpkg.cfg.d/docker /etc/dpkg/dpkg.cfg.d/excludes
    quiet apt-get update
    quiet apt-get install -y --no-install-recommends systemd dbus dbus-user-session procps
    has() { apt-cache show "$1"; }
    add() { apt-get install -y --no-install-recommends "$@"; }
    remove() { apt-get purge -y "$@"; }
    for p in /p/*.deb; do names+=("$(dpkg-deb -f "$p" Package)"); done
    weak() { for p in /p/*.deb; do for field in Recommends Suggests; do dpkg-deb -f "$p" $field; done; done | tr -d ' ' | tr ',' '\n' | sed 's/(.*//'; }
    files() { dpkg -L "$1"; }
    needs() { dpkg-query -W -f '${Depends}' "$1" | tr , '\n' | grep scootbg; }
    installed() { [ "$(dpkg-query -W -f '${Status}' "$1" 2>/dev/null)" = "install ok installed" ]; }
    # Ubuntu's Xwayland also needs libegl1, which it only recommends.
    more="foot xwayland libegl1 fonts-dejavu-core x11-xserver-utils curl"
    greet="--agreety /usr/sbin/agreety --greeter-user _greetd" vt=7 ;;
rpm)
    sed -i '/tsflags=nodocs/d' /etc/dnf/dnf.conf
    echo install_weak_deps=False >>/etc/dnf/dnf.conf
    quiet dnf -y install systemd dbus dbus-daemon dbus-tools util-linux procps-ng findutils diffutils shadow-utils
    has() { [ -n "$(dnf -q repoquery "$1" 2>/dev/null)" ]; }
    add() { dnf -y install --no-gpgchecks "$@"; }
    remove() { dnf -y remove "$@"; }
    for p in /p/*.rpm; do names+=("$(rpm -qp --qf '%{NAME}' "$p" 2>/dev/null)"); done
    weak() { rpm -qp --recommends --suggests /p/*.rpm 2>/dev/null; }
    files() { rpm -ql "$1"; }
    needs() { rpm -qR "$1" | grep scootbg; }
    installed() { rpm -q "$1"; }
    more="foot xorg-x11-server-Xwayland dejavu-sans-fonts xset curl"
    greet="--agreety /usr/bin/agreety --greeter-user greetd" vt=1 ;;
suse)
    # The image leaves documents out when it installs; the last such file counts.
    mkdir -p /etc/zypp/zypp.conf.d
    printf '[main]\nrpm.install.excludedocs = no\n' >/etc/zypp/zypp.conf.d/zz-docs.conf
    zypper() { command zypper --non-interactive --no-gpg-checks "$@"; }
    quiet zypper refresh
    quiet zypper install --no-recommends systemd dbus-1 dbus-1-daemon dbus-1-tools util-linux procps findutils diffutils shadow gawk
    has() { [ -n "$(zypper search --match-exact "$1" 2>/dev/null | grep -F "$1")" ] || [ -n "$(zypper search --provides --match-exact "$1" 2>/dev/null | grep '|')" ]; }
    # systemd's trigger makes what is in tmpfiles.d, but only on a system that has started.
    folders() { [ ! -f /usr/lib/tmpfiles.d/scootgreet.conf ] || systemd-tmpfiles --create scootgreet.conf; }
    add() { zypper install --no-recommends --allow-unsigned-rpm "$@" && folders; }
    remove() { zypper remove "$@"; }
    for p in /p/*.rpm; do names+=("$(rpm -qp --qf '%{NAME}' "$p" 2>/dev/null)"); done
    weak() { rpm -qp --recommends --suggests /p/*.rpm 2>/dev/null; }
    files() { rpm -ql "$1"; }
    needs() { rpm -qR "$1" | grep scootbg; }
    installed() { rpm -q "$1"; }
    docs=/usr/share/doc/packages
    more="foot xwayland dejavu-fonts xset curl"
    greet="--agreety /usr/bin/agreety --greeter-user greeter" vt=next ;;
archlinux)
    # Under qemu the kernel's fences for the downloader do not work.
    sed -i '/^DisableSandbox/d; s/^\[options\]/[options]\nDisableSandbox/' /etc/pacman.conf
    sed -i '/^NoExtract/d' /etc/pacman.conf
    quiet pacman -Syu --noconfirm --needed dbus procps-ng diffutils
    has() { pacman -Si "$1"; }
    add() { local local=() other=(); for x in "$@"; do case $x in /*) local+=("$x") ;; *) other+=("$x") ;; esac; done
        [ ${#other[@]} = 0 ] || pacman -S --noconfirm --needed "${other[@]}" || return 1
        [ ${#local[@]} = 0 ] || pacman -U --noconfirm "${local[@]}"; }
    remove() { pacman -Rns --noconfirm "$@"; }
    for p in /p/*.pkg.tar.zst; do names+=("$(pacman -Qpq "$p")"); done
    weak() { pacman -Qip /p/*.pkg.tar.zst | sed -n '/^Optional Deps/,/^[A-Z][a-z]* .*:/p' | sed 's/^Optional Deps *: //; /^[A-Z][A-Za-z ]* *:/d; s/^ *//; s/ .*//' | grep -v '^None$'; }
    files() { pacman -Qlq "$1"; }
    needs() { LC_ALL=C pacman -Qi "$1" | grep '^Depends On' | grep -o 'scootbg[^ ]*'; }
    # -Q also finds whoever provides the name.
    installed() { [ "$(pacman -Qq "$1")" = "$1" ]; }
    more="foot xorg-xwayland ttf-dejavu xorg-xset curl"
    greet="--agreety /usr/bin/agreety --greeter-user greeter" vt=1 ;;
esac
echo "$(. /etc/os-release; echo "$PRETTY_NAME"), $(uname -m), $(ldd --version 2>&1 | head -1)"
[ ${#names[@]} = 9 ] || wrong "${#names[@]} packages, not 9"

# Every name that is only recommended or suggested is one the system knows.
weak | grep . | sort -u >/tmp/weak
[ "$(wc -l </tmp/weak)" -ge 10 ] || wrong "only $(wc -l </tmp/weak) recommendations"
while read -r name; do case $name in scoot*) case " ${names[*]} " in *" $name "*) ok ;; *) wrong "nobody has $name" ;; esac ;; *) want "$name is unknown here" has "$name" ;; esac; done </tmp/weak

# By itself, before others bring it: without the table of dead keys a password with an accent cannot be typed.
want "the lock by itself" add /p/scootlock[-_]*
want "the lock does not bring the table of dead keys" test -s /usr/share/X11/locale/en_US.UTF-8/Compose
# shellcheck disable=SC2086
quiet add $more

# Somebody has the packages of the programs in Rust, and gets these as an upgrade.
want "the Rust packages" add /p/rust/old/*
for name in "${rust[@]}"; do [[ $("$name") == "$name 0.0.1 in Rust" ]] && ok || wrong "$name is not Rust's at first"; done
for name in "${rust[@]}"; do files "$name"; done | sort -u >/tmp/rust-files
want "the upgrade from Rust" add /p/*.*
for name in "${rust[@]}"; do ! grep -q 'in Rust' "/usr/bin/$name" && ok || wrong "$name is still Rust's"; done
for name in "${names[@]}"; do want "$name is not installed" installed "$name"; done
for name in "${names[@]}"; do files "$name" | grep -E 'NOTICE|THIRD-PARTY' | while read -r f; do [ -s "$f" ] || echo "$f"; done >/tmp/empty; [ ! -s /tmp/empty ] && ok || wrong "$name lacks $(cat /tmp/empty)"; done
for name in "${names[@]}"; do files "$name"; done | sort -u >/tmp/files
grep -c . /tmp/files >/dev/null || wrong "no files"
comm -23 /tmp/rust-files /tmp/files | grep -vx -e /. -e '/var/lib/scootgreet/*' >/tmp/lost || true
[ ! -s /tmp/lost ] && ok || wrong "the Rust packages have what these have not: $(tr '\n' ' ' </tmp/lost)"

for name in "${names[@]}"; do f=$(files "$name" | grep THIRD-PARTY); want "$name lacks a license of what is compiled in" sh -c 'grep -q "UNICODE LICENSE" "$1" && grep -q "^wayland.xml:" "$1" && grep -q "Kristian H" "$1"' x "$f"; done
# Every file of the desktop that the Rust packages bring.
for f in /packaging/deb/*.{service,desktop} /resources/scoot-portals.conf /resources/systemd/user/*; do grep -q "/${f##*/}$" /tmp/files && ok || wrong "nobody brings ${f##*/}"; done
want "scoot's package lets scootbg's have another version" sh -c "case \"$(needs scoot)\" in *'scootbg'*'='*) ;; *) exit 1 ;; esac"

grep '^/usr/bin/.' /tmp/files | while read -r f; do [ -x "$f" ] || echo "$f"; done >/tmp/dull
[ -s /tmp/dull ] && wrong "cannot be started: $(cat /tmp/dull)" || ok

# Programs, and what units and D-Bus files start.
version=$(scoot --version)
for program in scoot scootbar scootbg scootlaunch scootlock scootnotify scootgreet scootsettings scoot-globalshortcuts-portal; do
    want "$program --version" $program --version
    grep -q "^$program ${version#scoot }\|^$program $(cut -d' ' -f2 <<<"$version")" /tmp/want || wrong "$program says $(cat /tmp/want)"
done
grep -E '\.(service|desktop)$' /tmp/files | while read -r f; do [ ! -f "$f" ] || sed -n 's/^Exec\(Start\)\{0,1\}=\([^ ]*\).*/\2/p' "$f"; done | sort -u >/tmp/started
[ "$(wc -l </tmp/started)" -ge 4 ] || wrong "units start only $(cat /tmp/started)"
while read -r p; do [ -x "$(command -v "$p")" ] && ok || wrong "a unit starts $p, which is not there"; done </tmp/started
want "the units are refused" env XDG_RUNTIME_DIR=/tmp systemd-analyze --user verify /usr/lib/systemd/user/scootbar.service /usr/lib/systemd/user/scootnotify.service /usr/lib/systemd/user/scoot.service
want "bar.toml.example is refused" scootbar daemon --check --config $docs/scootbar/bar.toml.example
scoot --print-default-config >/tmp/default.toml
want "the example settings are not scoot's own" cmp /tmp/default.toml $docs/scoot/config.toml.example
# shellcheck disable=SC2086
want "the login screen's files" sh /packaging/scootgreet/check-installed --root / --doc-dir "${docs#/}/scootgreet" $greet --vt $vt
# shellcheck disable=SC2086
want "the login screen does not fit greetd here" sh /packaging/scootgreet/check-system $greet --doc-dir $docs/scootgreet

# A desktop, as a user with a password.
useradd -m user; echo 'user:right-one' | chpasswd
cat >/tmp/desktop.sh <<'E'
set -u
export XDG_RUNTIME_DIR=/tmp/run HOME=/home/user LANG=C.UTF-8
mkdir -p -m 700 $XDG_RUNTIME_DIR $HOME/.config/scoot; cd
printf '[wallpaper]\ncolor = "#335577"\n[xwayland]\nenabled = true\n' >$HOME/.config/scoot/config.toml
export SCOOT_SOCKET=$XDG_RUNTIME_DIR/ipc.sock
soon() { local end=$((SECONDS + $1)); shift; until "$@" >/dev/null 2>&1; do [ $SECONDS -lt $end ] || { echo "not in time: $*"; return 1; }; sleep .2; done; }
says() { grep -q "$1" <<<"$("${@:2}" 2>/dev/null)"; }
fail() { echo "DESKTOP: $*"; bad=1; }
bad=0
scoot --headless --width 1000 --height 640 --socket $SCOOT_SOCKET -- foot >/tmp/scoot.log 2>&1 & scoot=$!
soon 60 scoot msg version || { fail "scoot does not answer"; cat /tmp/scoot.log; exit 1; }
export WAYLAND_DISPLAY=$(ls $XDG_RUNTIME_DIR | grep -E '^wayland-[0-9]+$' | head -1)
scootbar daemon >/tmp/bar.log 2>&1 & bar=$!
soon 60 scootbar msg version || fail "the bar does not answer: $(cat /tmp/bar.log)"
soon 60 says foot scoot msg windows || fail "no terminal: $(cat /tmp/scoot.log)"
soon 60 says '#335577' scootbg query || fail "scoot did not start scootbg"
sleep 3
x11='; xset q >/tmp/x11 2>&1'; [ -z "${NO_X11:-}" ] || x11=
scoot msg type 'echo typed $DISPLAY >/tmp/typed'"$x11" >/dev/null || fail "type"
scoot msg key Return >/dev/null || fail "key"
soon 60 grep -q '^typed :' /tmp/typed || fail "nothing was typed into the terminal, or X11 is off"
[ -z "$x11" ] || soon 60 grep -q 'Keyboard Control' /tmp/x11 || fail "no X11: $(cat /tmp/x11)"
scoot msg wait-idle --quiet-ms 500 --timeout-ms 20000 >/dev/null
for p in "$scoot scoot" "$bar bar"; do kill -0 ${p% *} || fail "${p#* } has ended"; done
pgrep -x foot >/dev/null || fail "foot has ended"
scoot msg screenshot --out /tmp/desktop.png >/dev/null || fail "no picture"
scootlaunch >/tmp/launch.log 2>&1 & launch=$!
sleep 4; kill -0 $launch || fail "the launcher has ended: $(cat /tmp/launch.log)"
scoot msg screenshot --out /tmp/launcher.png >/dev/null
scoot msg key Escape >/dev/null; soon 20 sh -c "! kill -0 $launch"
# The lock asks this system's own PAM, with the file from the package.
scootlock >/tmp/lock.log 2>&1 & lock=$!
soon 60 says true scoot msg locked || fail "not locked: $(cat /tmp/lock.log)"
sleep 2
scoot msg type wrong-one >/dev/null; scoot msg key Return >/dev/null; sleep 6
says true scoot msg locked || fail "a wrong password opened the lock"
scoot msg screenshot --out /tmp/lock.png >/dev/null
scoot msg type right-one >/dev/null; scoot msg key Return >/dev/null
soon 60 says false scoot msg locked || { fail "the right password did not open the lock: $(cat /tmp/lock.log)"; kill $lock; }
wait $lock; [ $? = 0 ] || fail "the lock ended with $?"
# Both answer on the bus when they are first asked, by their D-Bus files.
dbus-run-session -- bash -c '
  grep -q scootnotify <<<"$(dbus-send --session --print-reply --reply-timeout=30000 --dest=org.freedesktop.Notifications /org/freedesktop/Notifications org.freedesktop.Notifications.GetServerInformation)" || echo "DESKTOP: no notifications"
  grep -q uint32 <<<"$(dbus-send --session --print-reply --reply-timeout=30000 --dest=org.freedesktop.impl.portal.desktop.scoot /org/freedesktop/portal/desktop org.freedesktop.DBus.Properties.Get string:org.freedesktop.impl.portal.GlobalShortcuts string:version)" || echo "DESKTOP: no portal"
  pkill -x scootnotify; pkill -f ^/usr/bin/scoot-globalshortcuts-portal' >/tmp/bus 2>&1
grep DESKTOP /tmp/bus && { cat /tmp/bus; bad=1; }
kill $bar; wait $bar
kill $scoot; wait $scoot
# On a console of its own it must get as far as asking for the seat.
timeout 20 scoot --tty >/tmp/tty.log 2>&1; echo "tty ended with $?" >>/tmp/tty.log
grep -qiE 'lib(seat|input|udev)[^ ]*\.so|cannot open shared' /tmp/tty.log && fail "--tty lacks a library: $(cat /tmp/tty.log)"
[ $bad = 0 ]
E
if timeout ${PATIENCE:-900} setpriv --reuid user --regid user --init-groups bash /tmp/desktop.sh >/tmp/desktop.out 2>&1; then ok; else wrong "the desktop"; cat /tmp/desktop.out; fi
cp /tmp/*.png /tmp/*.log /out/ 2>/dev/null || true
pkill -u user || true; sleep 1

# What the packages brought, and anything else by that name, outside of the
# package manager's own books and the user's home.
nothing_left() { # LIST OF FILES
    while read -r f; do [ ! -f "$f" ] && [ ! -L "$f" ] || echo "$f"; done <"$1" >/tmp/left
    find / -xdev \( -path /proc -o -path /sys -o -path /p -o -path /out -o -path /packaging -o -path /resources -o -path /crates -o -path /tmp -o -path /home/user \) -prune -o -iname '*scoot*' -print >>/tmp/left
    if [ -s /tmp/left ]; then wrong "left behind: $(sort -u /tmp/left | tr '\n' ' ')"; else ok; fi
}

# The way back: a later version in Rust takes the place of these.
want "back to Rust" add /p/rust/new/*
for name in "${rust[@]}"; do [[ $("$name") == "$name 99.0.0 in Rust" ]] && ok || wrong "$name is not Rust's again"; done
want "the packages of Rust cannot be removed" remove "${names[@]}"
# Rust's package for Arch has no word for its removal, and leaves the greeter's folder, empty.
[ $kind != archlinux ] || want "the greeter's folder is not empty" rmdir /var/lib/scootgreet
nothing_left /tmp/files

# And without Rust before or after.
want "the packages alone" add /p/*.*
want "scoot is not Blood's" sh -c '! grep -q "in Rust" /usr/bin/scoot && scoot --version'
want "the packages cannot be removed" remove "${names[@]}"
nothing_left /tmp/files
echo "$((ran - bad)) of $ran as wanted"; [ $bad = 0 ]
