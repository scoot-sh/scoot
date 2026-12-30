#!/usr/bin/env bash
# greet-scenes.sh PROGRAM DIR [SCENE...]: plays each scene with one login screen
# in a headless scoot, with a greetd, a logind and people that are made up, and
# writes what was seen: DIR/SCENE.txt and pictures. greet-parity.sh compares.
set -u
# The machine's own bus is hidden first: no button here can reach it.
[ "$(id -u)" = 0 ] || exec unshare -rm bash "$0" "$@"
[ -e /run/dbus/system_bus_socket ] && mount -t tmpfs none /run/dbus
[ ! -e /run/dbus/system_bus_socket ] || { echo "cannot hide the real bus: not going on" >&2; exit 9; }
cd "$(dirname "$0")"; . ../lock-session.sh; HERE=$PWD
# The helpers, built here when they are missing, one at a time: several of these
# scripts may start at once, and a later build of one store ends the earlier.
helper() { [ -x ../../.blood/$1 ] || (flock 9; [ -x ../../.blood/$1 ] || { (cd ../probes/$1 && blood build --release -o ../../../.blood/$1.$$) > /dev/null && mv ../../.blood/$1.$$ ../../.blood/$1; }) 9> ../../.blood/helpers.lock || { echo "cannot build $1: not going on" >&2; exit 9; }; realpath ../../.blood/$1; }
mkdir -p ../../.blood; PROBE=${PROBE:-$(helper dbus-probe)} && EARS=${EARS:-$(helper a11y-probe)} && [ -x "$PROBE" ] && [ -x "$EARS" ] || { echo "a helper is missing: not going on" >&2; exit 9; }
P=$(realpath $1); D=$2; shift 2; mkdir -p $D; D=$(realpath $D)
snap() { shot $D/$SCENE-$1.png "${@:2}"; }
say() { m type "$1" > /dev/null; }
key() { for k in "$@"; do m key "$k" > /dev/null; done; }

# begin [WIDTH HEIGHT OUTPUTS]: people, sessions, settings and a greetd of its own.
begin() {
  session "${1:-1280}" "${2:-800}" "${3:-1}"
  T=$XDG_RUNTIME_DIR/t; mkdir -p $T/root/etc $T/root/var/lib/scootgreet $T/root/var/lib/AccountsService/icons $T/data/wayland-sessions $T/etc/look
  printf 'root:x:0:0::/root:/bin/sh\nann:x:1000:100:Ann Example,,,:/people/ann:/bin/sh\n' > $T/root/etc/passwd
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
# Why a bus cannot be had, each says in its own words.
words() { sed "s,$XDG_RUNTIME_DIR,RUN,g; s,$XDG_CONFIG_HOME,CFG,g; s/ bus (.*); waiting/ bus (WHY); waiting/" $T/log; [ ! -f $T/asked ] || sed 's/^/greetd: /' $T/asked; sed 's/^/state: /' $T/root/var/lib/scootgreet/state 2> /dev/null; }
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
# The passwords of passwords.txt, each asked for by a greetd that takes no other.
signs() { begin; own_table; pam "secret\tPassword:\t$2\n"; greetd; start; echo "-- $1"; key "${@:3}"; sleep .4; snap $1; key Return; finish; }
dead() { passwords signs; }
lights() { begin; pam "$P1"; greetd; start; key Num_Lock; sleep .4; snap num; key Num_Lock; key Caps_Lock; sleep .4; snap caps; key Caps_Lock; say hush-1; key Return; finish; }

# The people, the sessions and the power row. A click is at window pixels.
click() { m pointer click $1 $2 > /dev/null; }
many() { printf 'root:x:0:0::/root:/bin/sh\nann:x:1000:100:Ann Example,,,:/people/ann:/bin/sh\nbob:x:1001:100::/people/bob:/bin/sh\ncarl:x:1002:100:Carl:/people/carl:/bin/sh\ncarla:x:1003:100:Carl:/people/carla:/bin/sh\ndora:x:1004:100:Dora With A Very Long Name That Has No End At All:/people/dora:/bin/sh\neve:x:1005:100:Eve:/people/eve:/bin/sh\n' > $T/root/etc/passwd; }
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
bus() { rm -f $T/bus; dbus-daemon --config-file=$HERE/../bus.conf --nofork --address=unix:path=$T/bus 2> /dev/null & DP=$!; until [ -S $T/bus ]; do sleep .02; done; $PROBE logind $T/bus $T/logind >> $T/calls & LP=$!; sleep .2; }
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
listens() { export DBUS_SESSION_BUS_ADDRESS=unix:path=$T/ears; dbus-daemon --config-file=$HERE/../bus.conf --nofork --address=$DBUS_SESSION_BUS_ADDRESS 2> /dev/null & EP=$!; until [ -S $T/ears ]; do sleep .02; done; : > $T/heard; $EARS listen >> $T/heard & HP=$!; until grep -qs ready $T/heard; do sleep .02; done; }
# Until nothing was heard for half a second, so that a busy machine tells a step whole.
hush() { local was= now=; for _ in 1 2 3 4 5 6 7 8 9 10; do sleep .5; now=$(wc -c < $T/heard); [ "$now" != "$was" ] || break; was=$now; done; }
mark() { echo "-- $1" >> $T/heard; }
walk() { $EARS walk "$(sed -n "s/^app //p" $T/heard)" 114 | sort -k2,2n -s > $D/$SCENE-$1.walk; }
# A hint that goes and comes back while greetd thinks is heard or not, as fast as the machine
# is: only the last of each step counts. After "end" the login screen itself goes.
steady() { awk 'function flush() { if (hint != "" && hint != told) print hint; if (hint != "") told = hint; hint = "" }
  /^-- end/ { exit } /^-- / { flush(); next } /accessible-description/ { hint = $0; next } { print } END { flush() }' $T/heard; }
# The bus goes last: which half of the link a login screen misses first is a matter of luck.
unlisten() { kill $EP; wait $EP 2> /dev/null; for _ in 1 2 3 4 5 6 7 8 9 10; do kill -0 $HP 2> /dev/null || break; sleep .1; done; kill $HP 2> /dev/null; wait $HP 2> /dev/null; }
heard() { begin 1280 1200; many; entry sway Sway; printf '[power]\nsuspend-command = ["/bin/false"]\nreboot-command = ["/bin/true"]\n' >> $T/etc/greet.toml; listens; pam "$P1"; greetd; start; kill -0 $L 2> /dev/null || { echo "NOTHING RUNS"; finish; unlisten; return; }; walk rest
  for step in shift+Tab Return Down e Escape Tab "say hush" BackSpace Home ctrl+a "say no" Return Caps_Lock Caps_Lock Tab Return Down Return Tab Return Tab "wait" Return shift+Tab Escape Escape "say bob" Return; do mark "$step"; case $step in say*) say "${step#say }";; wait) sleep .5;; *) key $step;; esac; hush; done; walk late; sleep 1.5; say hush-1; hush; mark end; key Return; ended; steady | sed "s/^/heard: /"; finish; unlisten; }
reads() { begin; printf '[screen-reader]\nstart = true\ncommand = ["/bin/sh", "-c", "echo reader is up in $PWD, greetd ${GREETD_SOCK-not told}; exec sleep 60.%s"]\n' $$ >> $T/etc/greet.toml; pam "$P1"; greetd; start; chord() { m key super+alt+s > /dev/null; sleep .4; }; chord; chord; say s; pgrep -c -f "^sleep 60.$$"; say -1; key Escape; say ann; key Return; sleep .3; say hush-1; key Return; finish; sleep .2; pgrep -c -f "^sleep 60.$$"; }
noreader() { begin; printf '[screen-reader]\nstart = true\ncommand = ["/no/such/reader"]\n' >> $T/etc/greet.toml; pam "$P1"; greetd; start; m key super+alt+s > /dev/null; sleep .3; say hush-1; key Return; finish; }

# Under the supervisor, with a cage that is none: it becomes the login screen.
caged() { printf '#!/bin/sh\nwhile [ "$1" != -- ]; do shift; done; shift; exec "$@"\n' > $T/cage; chmod +x $T/cage; mine || exit 9
  $P session --cage $T/cage --greeter $P --config $T/etc/greet.toml --log $T/diary --journal $T/none 2> $T/log & L=$!; sleep 1.4; }
diary() { sed 's/^20[0-9T:-]*Z/diary: DATE/' $T/diary 2> /dev/null; }
whole() { begin; many; pam "$P1"; greetd; caged; snap rest; say no; key Return; sleep 1.5; snap wrong; say hush-1; key Return; ended; diary; words; L=; close; kill $G; }
hung() { begin; set_ 'startup-timeout = 2'; pam "$P1"; greetd; export SCOOTGREET_TEST_HANG=1; caged; unset SCOOTGREET_TEST_HANG; ended; diary; words; L=; close; kill $G; }
struck() { begin; pam "$P1"; greetd; caged; kill -KILL $(ps -o pid= --ppid $L); ended; diary; words; L=; close; kill $G; }
# greetd goes, says nonsense or falls silent at each step of the talk.
step() { begin; pam "$1"; greetd; start; snap $2-first; say hush-1; key Return; sleep .6; snap $2-then; [ -z "${3:-}" ] || { kill $G; wait $G 2> /dev/null; rm -f $GREETD_SOCK; sleep .4; snap $2-dead; pam "$P1"; greetd; sleep 2.4; snap $2-back; say hush-1; key Return; }; finish; }
hangups() { step 'hang\n' create; step "${P1}hang\n" answer; step "${P1}deny\non\tcancel\thang\n" refused; step 'raw\tlong\n' long; step 'raw\tnot json\n' odd; step 'raw\t{"type":"auth_message","auth_message_type":"dance","auth_message":"?"}\n' dance; step 'break\tno way\n' broken; step "${P1}on\tstart\t{\"type\":\"error\",\"error_type\":\"error\",\"description\":\"no\"}\n" unstarted; step "${P1}hold\n" silent dead; }
# At rest it sleeps, whatever is open, and a greetd that talks nonsense leaves no file behind.
# The fewest within a second: each try has one open for a moment.
files() { for _ in 1 2 3 4 5 6 7 8 9 10; do ls /proc/$L/fd | wc -l; sleep .1; done | sort -n | head -1; }
spent() { awk '{ print $14 + $15 }' /proc/$L/stat; }
turns() { awk '/ctxt/ { n += $2 } END { print n }' /proc/$L/status; }
still() { sleep .6; local c=$(spent) n=$(turns); sleep 1; c=$(($(spent) - c)); n=$(($(turns) - n)); [ $c -lt 5 ] && [ $n -lt 30 ] && echo "$1: sleeps" || echo "$1: BUSY"; }
quiet() { begin; many; entry sway Sway; pam 'raw\tnot json\n'; greetd; start; local had=$(files) now= left="FILES LEFT"
  # A leak grows all the time; what a slow start opens late does not.
  for _ in 1 2 3; do sleep 2; now=$(files); [ $now -gt $had ] || left="no file left"; had=$now; done; echo "$left"
  kill $G; wait $G 2> /dev/null; rm -f $GREETD_SOCK; pam "$P1"; greetd; sleep 2.4; still shut; key Tab Return; still sessions; key Escape; key shift+Tab Return; still people; key Return; sleep .4; say hush-1; key Return; finish; }
# It leaves then, and what it says of that is what counts.
starts() { begin; pam "${P1}on\tstart\thang\n"; greetd; start; snap started; say hush-1; key Return; finish; }
thinks() { step "${P1}pause\t1200\n" thinks; }
# Fonts only fontconfig knows of, and none at all: the screen comes up without text.
fontless() { grep -v font-file $T/etc/greet.toml > $T/x; mv $T/x $T/etc/greet.toml; export FONTCONFIG_FILE=$T/fonts.conf XDG_DATA_HOME=$T/none; printf '<fontconfig><dir>%s</dir></fontconfig>\n' "$1" > $T/fonts.conf; pam "$P1"; greetd; start; snap $2; say hush-1; key Return; finish; unset FONTCONFIG_FILE XDG_DATA_HOME; }
fonts() { begin; fontless "$(dirname $FONT)" found; begin; fontless $T/none missing; }
# The look's own font and the clock's: folders with files of their own names.
lettered() { local name=$1; shift; begin ${SCREEN_SIZE:-1280 800}; [ -z "${SCALE:-}" ] || m output-scale 1 $SCALE > /dev/null; local F=$T/data/fonts; mkdir -p $F/a $F/b
  cp $FONT $F/a/Words.ttf; cp $JET/JetBrainsMono-Regular.ttf $F/b/Big-Regular.ttf; cp $JET/JetBrainsMono-Light.ttf $F/b/Big-Light.ttf; cp "$JET/JetBrainsMono[wght].ttf" "$F/b/Vary[wght].ttf"; cp $JET/JetBrainsMono-Regular.ttf $F/a/Part-Regular.ttf; cp $JET/JetBrainsMono-Bold.ttf $F/b/Part-Bold.ttf; echo no > $F/a/Broken.ttf
  sed -i "s,^font-file.*,," $T/etc/greet.toml; for l in "$@"; do printf '%s\n' "${l//@/$F}" >> $T/etc/greet.toml; done
  export FONTCONFIG_FILE=$T/none XDG_DATA_HOME=$T/none; pam "$P1"; greetd; start; snap $name; say hush-1; key Return; finish; unset FONTCONFIG_FILE XDG_DATA_HOME; }
letters() { lettered plain 'font = "Words"'; lettered static 'font = "Words"' 'display-font = "Big"'; lettered vary 'font = "Words"' 'display-font = "Vary"'; lettered part 'font = "Part"' 'display-font = "Words"'
  lettered nowhere 'font = "Words"' 'display-font = "Nowhere"'; lettered broken 'font = "Words"' 'display-font = "Broken"'; lettered lost 'font = "Lost"' 'display-font = "Big"'
  lettered badfile 'font-file = "@/a/Broken.ttf"' 'font = "Words"' 'display-font = "Big"'; lettered both 'font-file = "@/b/Big-Regular.ttf"' 'font = "Words"' 'display-font = "Vary"'
  SCREEN_SIZE="1500 900" SCALE=1.5 lettered half 'font = "Words"' 'display-font = "Vary"'; SCREEN_SIZE="1600 1000" SCALE=2 lettered double 'font = "Words"' 'display-font = "Big"'; }
outputs() { begin 1000 700 3; pam "$P1"; greetd; start; for i in 1 2 3; do snap rest$i --output $i; done; m output-power 1 off > /dev/null; sleep .6; for i in 2 3; do snap dark$i --output $i; done; say hush; sleep .3; snap typed --output 2; m output-power 1 on > /dev/null; sleep .6; for i in 1 2 3; do snap lit$i --output $i; done
  for i in 1 2 3; do m output-power $i off > /dev/null; done; sleep .4; for i in 3 1 2; do m output-power $i on > /dev/null; done; sleep .6; for i in 1 2 3; do snap again$i --output $i; done; say -1; key Return; finish; }
# What greet.toml may say of who is listed and of which session is started.
unlisted() { begin; many; set_ 'user-list = false'; pam "$P1"; greetd; start; snap rest; say ann; key Return; sleep .4; snap asked; say hush-1; key Return; finish; }
preset() { begin; entry sway Sway; set_ 'session = "sway"'; pam "$P1"; greetd; start; snap rest; say hush-1; key Return; finish; }
bare() { begin; rm $T/data/wayland-sessions/*; set_ 'fallback-session = "scoot-session --plain"'; pam "$P1"; greetd; start; snap rest; say hush-1; key Return; finish; }
named() { begin 1000 700 2; set_ 'output = "headless-2"'; pam "$P1"; greetd; start; for i in 1 2; do snap $i --output $i; done; m output-power 2 off > /dev/null; sleep .6; snap away --output 1; say hush-1; key Return; finish; }

# What it costs, see greet-cost.sh: until its first picture is on the screen (its
# sign of life says when), a key, a wrong password, rest. CPU is the kernel's count.
cpu() { local t=0 n; for f in /proc/$L/task/*/schedstat; do read -r n _ < $f; t=$((t + n)); done; echo $t; }
cost() { begin 1920 1080; many; pam "$P1"; greetd; mkfifo $T/signs
  perl -MTime::HiRes=time -e 'open(my $f, "<", $ARGV[0]); sysread($f, my $x, 1); printf "%.1f\n", 1000 * time' $T/signs > $T/first & local W=$!
  mine || exit 9; local t0=$(perl -MTime::HiRes=time -e 'printf "%.1f", 1000 * time')
  SCOOTGREET_ALIVE_FD=7 $P greet --config $T/etc/greet.toml 7> $T/signs 2> $T/log & L=$!; wait $W; sleep 1.5; local a=$(cpu)
  for x in a b c d e f g h i j k l m n o p q r s t; do m key $x > /dev/null; sleep .02; done; sleep .6; local b=$(cpu)
  local pss=$(awk '/^Pss:/ { p = $2 } /^Private_Dirty:/ { d = $2 } END { print p, d }' /proc/$L/smaps_rollup); [ -z "${PEEK:-}" ] || $PEEK $L; sleep 4; local c=$(cpu); key Return; sleep 1.3; local d=$(cpu)
  awk -v s=$t0 -v e=$(cat $T/first) -v a=$a -v b=$b -v c=$c -v d=$d -v f=$(cut -d')' -f2 /proc/$L/stat | awk '{ print $8 + $10 }') -v p="$pss" -v h=$(awk '/^VmHWM/ { print $2 }' /proc/$L/status) 'BEGIN { split(p, q, " "); printf "first_ms %.1f start_cpu_ms %.1f key_us %d wrong_ms %.1f idle_us_per_s %d pss_kb %d dirty_kb %d peak_kb %d faults %d\n", e - s, a / 1e6, (b - a) / 20000, (d - c) / 1e6, (c - b) / 4e3, q[1], q[2], h, f }'
  close; kill $G; }

# Only the first two of these.
start_cost() { begin 1920 1080; many; pam "$P1"; greetd; mkfifo $T/signs
  perl -MTime::HiRes=time -e 'open(my $f, "<", $ARGV[0]); sysread($f, my $x, 1); printf "%.1f\n", 1000 * time' $T/signs > $T/first & local W=$!
  mine || exit 9; local t0=$(perl -MTime::HiRes=time -e 'printf "%.1f", 1000 * time')
  SCOOTGREET_ALIVE_FD=7 $P greet --config $T/etc/greet.toml 7> $T/signs 2> $T/log & L=$!; wait $W; sleep 1; local a=$(cpu)
  awk -v s=$t0 -v e=$(cat $T/first) -v a=$a 'BEGIN { printf "first_ms %.1f start_cpu_ms %.2f\n", e - s, a / 1e6 }'; kill $L; wait $L 2> /dev/null; L=; close; kill $G; }

# What is left of a password in memory: it is typed, greetd has it and thinks, it
# was refused, and one that was typed was given up. "WAYLAND" says that it looks well.
memory() { begin; pam "secret\tPassword:\tmy-hush-4711\nhold\n"; greetd; start; look() { echo "$1: $(perl $HERE/memory-look.pl $L my-hush- hush-47 -4711 WAYLAND_DISPLAY)"; }
  look before; say my-hush-4711; sleep .3; look typed; key Return; sleep .5; look sent; finish
  begin; pam "$P1"; greetd; start; say my-hush-4711; key Return; sleep 1.6; look refused; say my-hush-4711; sleep .2; key Escape; sleep .4; look "given up"; say ann; key Return; sleep .6; say my-hush-4711; sleep .2; key ctrl+u; sleep .3; look erased; finish; grep -c hush $T/log 2> /dev/null; }

# Everything broken at random, not to compare: does it stay up? See greet-storm.sh.
storm() { begin 1280 800 2; perl $HERE/greet-storm.pl $SEED $T; greetd; start
  while read -r deed; do kill -0 $L 2> /dev/null || break; if [ "$deed" = restart ]; then kill $G; wait $G 2> /dev/null; rm -f $GREETD_SOCK; sleep .2; greetd; else m $deed > /dev/null 2>&1; fi; sleep .04; done < $T/deeds
  m output-power all on > /dev/null; sleep .3
  if kill -0 $L 2> /dev/null; then echo "up to the end"; timeout 5 $M msg windows | grep -c '"id"' | sed 's/^/windows /'; kill $L; wait $L 2> /dev/null; echo "ended $?"; else wait $L; s=$?; echo "left $s"; [ $s != 0 ] || grep -q start_session $T/asked || echo "GONE without a session"; fi; grep -i "crash\|backtrace\|panic" $T/log && echo CRASHED; grep -c hush $T/log | sed 's/^/secrets /'; cut -c1-300 $T/log; L=; close; kill $G; }

# Names that FONT has no letters for, with WIDE, a font that has, in a usual folder.
wide() { begin; mkdir -p $T/data/fonts; ln -s $WIDE $T/data/fonts/; printf 'root:x:0:0::/root:/bin/sh\nann:x:1000:100:漢字,,,:/people/ann:/bin/sh\nbob:x:1001:100:かな,,,:/people/bob:/bin/sh\n' > $T/root/etc/passwd
  entry wide 한글; pam "$P1"; greetd; start; snap rest; key shift+Tab Return; sleep .4; snap open; finish; }

ALL="plain typed long otp back gone none badset large contrast half double sizes wall photo badwall face layouts lights people rows sessions crowd corner mouse bigger middling logind heard reads noreader whole hung struck hangups starts quiet thinks fonts letters outputs named"
for SCENE in ${*:-$ALL}; do $SCENE > $D/$SCENE.txt 2> $D/$SCENE.err; done
