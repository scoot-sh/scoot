#!/usr/bin/env bash
# greet-scenes.sh PROGRAM DIR [SCENE...]: plays each scene with one login screen
# in a headless scoot, with a greetd, a logind and people that are made up, and
# writes what was seen: DIR/SCENE.txt and pictures. greet-parity.sh compares.
set -u
# The machine's own bus is hidden first: no button here can reach it.
[ "$(id -u)" = 0 ] || exec unshare -rm bash "$0" "$@"
[ -e /run/dbus/system_bus_socket ] && mount -t tmpfs none /run/dbus
[ ! -e /run/dbus/system_bus_socket ] || { echo "cannot hide the real bus: not going on" >&2; exit 9; }
cd "$(dirname "$0")"; . ./lock-session.sh; HERE=$PWD; PROBE=${PROBE:-/dev/shm/blood-greetui/.blood/dbus-probe}
P=$(realpath $1); D=$2; shift 2; mkdir -p $D; D=$(realpath $D)
snap() { shot $D/$SCENE-$1.png "${@:2}"; }
say() { m type "$1" > /dev/null; }
key() { for k in "$@"; do m key "$k" > /dev/null; done; }

# begin [WIDTH HEIGHT OUTPUTS]: people, sessions, settings and a greetd of its own.
begin() {
  session "${1:-1280}" "${2:-800}" "${3:-1}"
  T=$XDG_RUNTIME_DIR/t; mkdir -p $T/root/etc $T/root/var/lib/scootgreet $T/root/var/lib/AccountsService/icons $T/data/wayland-sessions $T/etc/look
  printf 'root:x:0:0::/root:/bin/sh\nann:x:1000:100:Ann Example,,,:/home/ann:/bin/sh\n' > $T/root/etc/passwd
  entry scoot Scoot; : > $T/etc/greet.toml; [ -z "${LOOK:-}" ] || cp "$LOOK" $T/etc/look/greet.toml
  printf 'font-file = "%s"\n' $FONT > $T/etc/greet.toml
  export SCOOTGREET_TEST_ROOT=$T/root XDG_DATA_DIRS=$T/data GREETD_SOCK=$T/greetd.sock
  # Nothing here may ever reach the machine's own buses.
  export DBUS_SYSTEM_BUS_ADDRESS=unix:path=$T/no-system-bus DBUS_SESSION_BUS_ADDRESS=unix:path=$T/no-session-bus
  : > $T/pam; G=
}
entry() { printf '[Desktop Entry]\nName=%s\nExec=start-%s\nDesktopNames=%s;\n' "$2" "$1" "$2" > $T/data/wayland-sessions/$1.desktop; }
set_() { printf '%s\n' "$1" >> $T/etc/greet.toml; }
greetd() { perl $HERE/greetd.pl $GREETD_SOCK $T/pam $T/asked & G=$!; until [ -S $GREETD_SOCK ]; do sleep .02; done; }
pam() { printf "$1" > $T/pam; }
start() { mine || exit 9; case $DBUS_SYSTEM_BUS_ADDRESS in unix:path=$T/*) ;; *) echo "not a private bus" >&2; exit 9;; esac
  $P greet --config $T/etc/greet.toml 2> $T/log & L=$!; sleep 1.2; }
words() { sed "s,$XDG_RUNTIME_DIR,RUN,g" $T/log; [ ! -f $T/asked ] || sed 's/^/greetd: /' $T/asked; sed 's/^/state: /' $T/root/var/lib/scootgreet/state 2> /dev/null; }
finish() { ended; words; [ ! -f $T/calls ] || sed "s/^/logind: /" $T/calls; [ -z "$G" ] || { kill $G; wait $G 2> /dev/null; }; close; }
P1='secret\tPassword:\thush-1\n'

plain() { begin; pam "$P1"; greetd; start; snap rest; say hush; sleep .4; snap typed; say -1; key Return; finish; }
typed() { begin; printf 'root:x:0:0::/root:/bin/sh\n' > $T/root/etc/passwd; pam "$P1"; greetd; start; snap rest; say "bob"; sleep .4; snap name; key Home; sleep .3; snap home; key ctrl+a; sleep .3; snap all; key End Return; sleep .5; snap asked; say no; key Return; sleep .3; snap wrong; sleep 1.5; snap again; say hush-1; key Return; finish; }
long() { begin; rm $T/root/etc/passwd; pam "$P1"; greetd; start; say "a-name-that-is-longer-than-the-field-can-ever-show-at-once"; sleep .4; snap end; key Home; sleep .3; snap home; key Escape; sleep .3; snap escape; L=; close; kill $G; }
otp() { begin; pam 'info\tThe code is on your phone\nvisible\tOne-time code:\t123456\n'; greetd; start; snap asked; say 12345; sleep .3; snap typed; key Left Left; sleep .3; snap middle; key End; say 6; key Return; finish; }
back() { begin; pam "$P1"; greetd; start; key Escape; sleep .4; snap left; say carl; key Return; sleep .4; snap carl; say hush-1; key Return; finish; }
gone() { begin; start; snap offline; pam "$P1"; greetd; sleep 2.4; snap back; say hush-1; key Return; finish; }
none() { begin; rm $T/data/wayland-sessions/*; pam "$P1"; greetd; start; snap closed; key Escape; finish; }
badset() { begin; set_ 'text-scale = 9'; set_ 'nonsense = 1'; pam "$P1"; greetd; start; snap said; say hush-1; key Return; finish; }
large() { begin; set_ 'text-scale = 1.6'; pam "$P1"; greetd; start; snap rest; say hush-1; key Return; finish; }
contrast() { begin; set_ 'high-contrast = true'; pam "$P1"; greetd; start; snap rest; say hu; sleep .3; snap typed; key ctrl+u; say hush-1; key Return; finish; }
half() { begin 1500 900; m output-scale 1 1.5 > /dev/null; pam "$P1"; greetd; start; snap rest; say hush-1; key Return; finish; }
double() { begin 1600 1000; m output-scale 1 2 > /dev/null; pam "$P1"; greetd; start; snap rest; say hu; sleep .3; snap typed; say sh-1; key Return; finish; }
sizes() { for s in "800 600" "480 360" "1920 1080" "300 900" "200 120"; do begin $s; pam "$P1"; greetd; start; snap "${s/ /x}"; say hush-1; key Return; finish; done; }
wall() { begin 1280 800 2; magick -size 640x400 gradient:'#d08040'-'#203060' PNG24:$T/a.png; printf '[wallpaper]\nimage = "%s"\n' $T/a.png >> $T/etc/greet.toml; pam "$P1"; greetd; start; snap 1 --output 1; snap 2 --output 2; say hush-1; key Return; finish; }
photo() { begin; magick -size 900x300 plasma:'#d08040'-'#203060' -seed 3 -quality 90 $T/a.jpg; printf '[wallpaper]\nimage = "%s"\n' $T/a.jpg >> $T/etc/greet.toml; pam "$P1"; greetd; start; say hush-1; key Return; finish; }
badwall() { begin; echo no > $T/a.png; printf '[wallpaper]\nimage = "%s"\n' $T/a.png >> $T/etc/greet.toml; pam "$P1"; greetd; start; snap said; say hush-1; key Return; finish; }
face() { begin; magick -size 200x120 gradient:'#40d080'-'#602030' PNG24:$T/root/var/lib/AccountsService/icons/ann; pam "$P1"; greetd; start; snap face; say hush-1; key Return; finish; }
layouts() { export XKB_DEFAULT_LAYOUT=us,de XKB_DEFAULT_OPTIONS=grp:win_space_toggle; begin; pam "$P1"; greetd; start; unset XKB_DEFAULT_LAYOUT; snap us; key super+space; sleep .4; snap de; sleep 4; snap later; key super+space; say hush-1; key Return; finish; unset XKB_DEFAULT_OPTIONS; }
lights() { begin; pam "$P1"; greetd; start; key Num_Lock; sleep .4; snap num; key Num_Lock; key Caps_Lock; sleep .4; snap caps; key Caps_Lock; say hush-1; key Return; finish; }

# The people, the sessions and the power row. A click is at window pixels.
click() { m pointer click $1 $2 > /dev/null; }
many() { printf 'root:x:0:0::/root:/bin/sh\nann:x:1000:100:Ann Example,,,:/home/ann:/bin/sh\nbob:x:1001:100::/home/bob:/bin/sh\ncarl:x:1002:100:Carl:/home/carl:/bin/sh\ncarla:x:1003:100:Carl:/home/carla:/bin/sh\ndora:x:1004:100:Dora With A Very Long Name That Has No End At All:/home/dora:/bin/sh\neve:x:1005:100:Eve:/home/eve:/bin/sh\n' > $T/root/etc/passwd; }
people() { begin ${PEOPLE:-1280 1200}; many; magick -size 90x90 gradient:'#40d080'-'#602030' PNG24:$T/root/var/lib/AccountsService/icons/bob; pam "$P1"; greetd; start; snap rest; key shift+Tab; sleep .3; snap ring; key Return; sleep .3; snap open; key Down Down; sleep .3; snap down; key End; sleep .3; snap end; key c; sleep .3; snap letter; key Return; sleep .5; snap carl; key shift+Tab Return End Return; sleep .4; snap other; say dora; key Return; sleep .4; say hush-1; key Return; finish; }
rows() { begin 1280 1000; many; pam "$P1"; greetd; start; click 150 786; sleep .4; snap open; m pointer move 200 900 > /dev/null; sleep .3; snap hover; m pointer scroll 0 40 > /dev/null; sleep .3; snap wheel; click 200 900; sleep .5; snap picked; click 150 786; sleep .3; click 900 200; sleep .3; snap shut; key Escape; say hush-1; key Return; finish; }
sessions() { begin; entry sway Sway; entry long "A Session With Quite A Long Name Indeed"; pam "$P1"; greetd; start; snap rest; key Tab; sleep .3; snap ring; key Return; sleep .3; snap open; key Down; sleep .3; snap down; key Return; sleep .3; snap chosen; say hush-1; key Return; finish; }
crowd() { begin; for i in $(seq 10 45); do entry s$i "Session $i"; done; pam "$P1"; greetd; start; key Tab Return End; sleep .3; snap end; key Home; sleep .3; snap home; key Escape; sleep .3; snap shut; say hush-1; key Return; finish; }
corner() { begin; many; entry sway Sway; printf '[power]\nsuspend-command = ["%s", "-c", "exit 3"]\nreboot-command = ["%s", "%s"]\npoweroff-command = ["/no/such/thing"]\n' $(command -v sh) $(command -v touch) $T/restarted >> $T/etc/greet.toml; pam "$P1"; greetd; start; snap rest; key Tab Tab; sleep .3; snap ring1; key Tab; sleep .3; snap ring2; key Return; sleep .3; snap asks; key Left Return; sleep .3; snap no; key Return Tab; sleep .3; snap sure; sleep .3; key Return; sleep .5; snap done; key Tab Return; sleep .2; key Tab; sleep .5; key Return; sleep .4; snap broken; key shift+Tab shift+Tab Return Tab; sleep .5; key Return; sleep .4; snap failed; ls $T | grep restarted; key Escape; say hush-1; key Return; finish; }
mouse() { begin; entry sway Sway; printf '[power]\nsuspend-command = ["/bin/true"]\nreboot-command = ["/bin/true"]\npoweroff-command = ["/bin/true"]\n' >> $T/etc/greet.toml; pam "$P1"; greetd; start; m pointer move 1132 756 > /dev/null; sleep .4; snap hover; m pointer move 1236 756 > /dev/null; sleep .4; snap other; click 1236 756; sleep .4; snap asks; m pointer move 1200 756 > /dev/null; sleep .4; snap over; click 600 300; sleep .4; snap shut; click 980 756; sleep .4; snap list; say hush-1; key Return; finish; }
bigger() { begin 1920 1800; m output-scale 1 2 > /dev/null; many; entry sway Sway; pam "$P1"; greetd; start; snap rest; key shift+Tab Return; sleep .3; snap open; key Escape Tab Return; sleep .3; snap list; key Escape; say hush-1; key Return; finish; }
middling() { begin 1500 1350; m output-scale 1 1.5 > /dev/null; many; entry sway Sway; pam "$P1"; greetd; start; snap rest; key shift+Tab Return; sleep .3; snap open; key Escape Tab Return; sleep .3; snap list; key Escape; say hush-1; key Return; finish; }

# A bus with a logind of its own, which only writes down what it is asked.
answers() { mkdir -p $T/logind; for m in CanSuspend CanReboot CanPowerOff; do echo "$1" > $T/logind/$m; done; for m in Suspend Reboot PowerOff; do echo "$2" > $T/logind/$m; done; }
answer() { echo "$2" > $T/logind/$1; }
bus() { rm -f $T/bus; dbus-daemon --session --nofork --address=unix:path=$T/bus 2> /dev/null & DP=$!; until [ -S $T/bus ]; do sleep .02; done; $PROBE logind $T/bus $T/logind >> $T/calls & LP=$!; sleep .2; }
unbus() { kill $DP; wait $DP $LP 2> /dev/null; rm -f $T/bus; }
# press BUTTON: 1 suspends, 2 restarts, 3 shuts down; asked and confirmed by key.
press() { key Escape; click $((1080 + 52 * $1)) 745; sleep .2; key Tab; sleep .5; key Return; sleep .3; }
logind() { begin; export DBUS_SYSTEM_BUS_ADDRESS=unix:path=$T/bus; answers yes nothing; answer CanReboot challenge; answer CanPowerOff no; bus; pam "$P1"; greetd; start; snap rest
  press 1; snap slept; press 3; snap no
  answer Suspend "error org.freedesktop.login1.BlockedByInhibitorLock"; press 1; snap blocked
  answer Suspend "error org.freedesktop.DBus.Error.InteractiveAuthorizationRequired"; press 1; snap forbidden
  answer Reboot "error org.freedesktop.DBus.Error.NoReply"; press 2; snap failed; answer Reboot number; press 2; snap senseless
  answer Reboot silence; press 2; snap waits; unbus; sleep .5; snap gone; answers yes nothing; bus; sleep 1.5; snap back; press 3; unbus; key Escape; say hush-1; key Return; finish; }

# A bus with a reader that listens, and prints what it hears.
EARS=${EARS:-/dev/shm/blood-greetui/.blood/a11y-probe}
listens() { export DBUS_SESSION_BUS_ADDRESS=unix:path=$T/ears; dbus-daemon --session --nofork --address=$DBUS_SESSION_BUS_ADDRESS 2> /dev/null & EP=$!; until [ -S $T/ears ]; do sleep .02; done; $EARS listen > $T/heard & HP=$!; until grep -qs ready $T/heard; do sleep .02; done; }
mark() { echo "-- $1" >> $T/heard; }
walk() { $EARS walk "$(sed -n "s/^app //p" $T/heard)" 114 | sort -k2,2n -s > $D/$SCENE-$1.walk; }
unlisten() { sed "s/^/heard: /" $T/heard; kill $EP; wait $EP $HP 2> /dev/null; }
heard() { begin 1280 1200; many; entry sway Sway; printf '[power]\nsuspend-command = ["/bin/false"]\nreboot-command = ["/bin/true"]\n' >> $T/etc/greet.toml; listens; pam "$P1"; greetd; start; walk rest
  for step in shift+Tab Return Down e Escape Tab "say hush" BackSpace Home ctrl+a "say no" Return Caps_Lock Caps_Lock Tab Return Down Return Tab Return Tab "wait" Return shift+Tab Escape Escape "say bob" Return; do mark "$step"; case $step in say*) say "${step#say }";; wait) sleep .5;; *) key $step;; esac; sleep .5; done; walk late; sleep 1.5; say hush-1; key Return; ended; unlisten; finish; }
reads() { begin; printf '[screen-reader]\nstart = true\ncommand = ["/bin/sh", "-c", "echo reader is up in $PWD, greetd ${GREETD_SOCK-not told}; exec sleep 60.%s"]\n' $$ >> $T/etc/greet.toml; pam "$P1"; greetd; start; chord() { m key super+alt+s > /dev/null; sleep .4; }; chord; chord; say s; pgrep -c -f "^sleep 60.$$"; say -1; key Escape; say ann; key Return; sleep .3; say hush-1; key Return; finish; sleep .2; pgrep -c -f "^sleep 60.$$"; }
noreader() { begin; printf '[screen-reader]\nstart = true\ncommand = ["/no/such/reader"]\n' >> $T/etc/greet.toml; pam "$P1"; greetd; start; m key super+alt+s > /dev/null; sleep .3; say hush-1; key Return; finish; }

ALL="plain typed long otp back gone none badset large contrast half double sizes wall photo badwall face layouts lights people rows sessions crowd corner mouse bigger middling logind heard reads noreader"
for SCENE in ${*:-$ALL}; do $SCENE > $D/$SCENE.txt 2> $D/$SCENE.err; done
