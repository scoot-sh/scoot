#!/usr/bin/env bash
# real-screen.sh SECONDS NAME [ENV=VAL...]: Blood's scoot on VT 2 for a while. As root, in a unit
# of its own, so that it ends and gives the screen back whatever becomes of who asked.
# Stops only what it started. Never touches another session.
# As: sudo systemd-run --collect -E WHO=NAME -E BIN=FOLDER -E OUT=FOLDER bash real-screen.sh 21 cpu SCOOT_RENDERER=cpu
# SCOOTBIN=FILE as an argument runs another compositor, such as Rust's.
set -u; export PATH=/run/wrappers/bin:/run/current-system/sw/bin
T=$1; NAME=$2; shift 2; U=${WHO:?the user to run as}; P=${BIN:?the folder of Blood programs}; O=${OUT:?a folder for results}/$NAME; rm -rf "$O"; mkdir -p "$O"
D=$(mktemp -d /tmp/blood-vt.XXXX) || exit 1; case "$D" in /tmp/blood-vt.????) ;; *) exit 1;; esac; mkdir -p $D/run $D/cfg/scoot $D/state $D/home; chmod 700 $D/run; printf '[output]\nscale = 1.5\n' > $D/cfg/scoot/config.toml; chown -R $U $D $O
[ ! -e /run/seatd.sock ] || { echo "someone has a seatd: not run" > $O/result; exit 1; }
FROM=$(fgconsole) || exit 1; for c in chvt openvt seatd runuser foot; do command -v $c > /dev/null || { echo "no $c: not run" > $O/result; exit 1; }; done; dmesg | wc -l > $O/dmesg.before
back() { [ -n "${S:-}" ] && kill $S 2>/dev/null; for i in $(seq 40); do [ -n "${S:-}" ] && kill -0 $S 2>/dev/null || break; sleep .1; done; [ -n "${S:-}" ] && kill -0 $S 2>/dev/null && { echo "had to be killed" >> $O/result; kill -9 $S; }
  chvt $FROM; sleep .5; [ -n "${Q:-}" ] && kill $Q 2>/dev/null; sleep .3; rm -f /run/seatd.sock; for x in ${KIDS:-}; do kill $x 2>/dev/null; done; dmesg | tail -n +$(($(cat $O/dmesg.before) + 1)) > $O/dmesg; echo "back on VT $(fgconsole)" >> $O/result; chown -R $U $O; rm -rf $D; }
trap back EXIT
SEATD=$(command -v seatd || ls -d /nix/store/*-seatd-*/bin/seatd | head -1); $SEATD -u $U -g users -l info > $O/seatd.log 2>&1 & Q=$!
for i in $(seq 50); do [ -S /run/seatd.sock ] && break; sleep .1; done
E="HOME=$D/home USER=$U PATH=/run/current-system/sw/bin XDG_RUNTIME_DIR=$D/run XDG_CONFIG_HOME=$D/cfg XDG_STATE_HOME=$D/state XDG_DATA_DIRS=/run/current-system/sw/share SCOOT_SOCKET=$D/run/ipc.sock"
as() { runuser -u $U -- env -i $E "$@"; }
openvt -c 2 -s -f -- runuser -u $U -- env -i $E LIBSEAT_BACKEND=seatd SEATD_SOCK=/run/seatd.sock "$@" sh -c "echo \$\$ > $D/pid; exec \${SCOOTBIN:-$P/scoot} --tty --socket $D/run/ipc.sock > $O/scoot.log 2>&1"
for i in $(seq 80); do [ -S $D/run/ipc.sock ] && break; sleep .1; done; S=$(cat $D/pid); echo "program $(readlink /proc/$S/exe)" > $O/result; echo "pid $S, VT $(fgconsole)" >> $O/result
W=$(ls $D/run | grep -E '^wayland-[0-9]+$' | head -1); [ -n "$W" ] || { echo "no display" >> $O/result; exit 1; }
E="$E WAYLAND_DISPLAY=$W"
as $P/scootbar daemon > $O/bar.log 2>&1 & KIDS="$!"; as foot sh -c 'echo Blood scoot on the real screen; date; exec sleep 100' > /dev/null 2>&1 & KIDS="$KIDS $!"; sleep 1
as foot sh -c 'while :; do date +%N; done' > /dev/null 2>&1 & KIDS="$KIDS $!"; sleep 2
as $P/scoot msg outputs > $O/outputs.json 2>&1; as $P/scoot msg screenshot --out $O/1.png > /dev/null 2>&1
a=$(awk '{print $14+$15}' /proc/$S/stat); sleep $((T / 3)); b=$(awk '{print $14+$15}' /proc/$S/stat); echo "gpu memory and cpu: $(grep -E "^Rss|^Pss:|^Private_Dirty" /proc/$S/smaps_rollup | tr -s " \n" " ")" >> $O/result; echo "scrolling text: cpu $((b - a)) ticks in $((T / 3)) s" >> $O/result
cat /sys/kernel/debug/dri/2/state > $O/drm-state 2>&1; as $P/scootlaunch > $O/launch.log 2>&1 & KIDS="$KIDS $!"; sleep 1; as $P/scoot msg type fi > /dev/null; sleep 1; as $P/scoot msg screenshot --out $O/2.png > /dev/null 2>&1; as $P/scoot msg key Escape > /dev/null
for i in 1 2 3 4 5 6; do as $P/scoot msg action focus-column left > /dev/null; sleep .3; as $P/scoot msg action focus-column right > /dev/null; sleep .3; done
sleep $((T / 3)); kill -0 $S 2>/dev/null && echo "alive at the end, $(awk '/^Pss:/{print $2}' /proc/$S/smaps_rollup) kB" >> $O/result || echo "DIED" >> $O/result