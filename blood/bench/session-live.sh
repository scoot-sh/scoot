#!/usr/bin/env bash
# What a session does beside the settings themselves, asked of one compositor
# and printed, so that two can be compared: what its programs are told of the
# desktop, what a change of look says and hands to the program that shows the
# wallpaper, how long a reload waits for it, and what RUST_LOG leaves.
#   session-live.sh SCOOT LOOKS > a; session-live.sh OTHER LOOKS > b; diff a b
# LOOKS is a folder with the looks afterglow and linen.
set -u
scoot=$(command -v "$1") || { echo "no $1" >&2; exit 2; }
export SCOOT_LOOKS_DIR=$2
top=$(mktemp -d /tmp/s2.XXXXXX) pid=
trap '[ -z "$pid" ] || kill -9 $pid 2>/dev/null; rm -rf "$top"' EXIT
mkdir -p "$top"/{run,config/scoot,bin,state}; chmod 700 "$top/run"
export HOME=$top XDG_RUNTIME_DIR=$top/run XDG_CONFIG_HOME=$top/config XDG_STATE_HOME=$top/state PATH=$top/bin:$PATH SCOOT_SOCKET=$top/ipc
unset WAYLAND_DISPLAY SCOOT_LOOK_STATE RUST_LOG
cat > "$top/bin/scootbg" <<END
#!/bin/sh
[ ! -e $top/slow ] || sleep 0.6
echo "\$XDG_CURRENT_DESKTOP \$WAYLAND_DISPLAY \$*" >> $top/handed
[ ! -e $top/fails ]
END
chmod +x "$top/bin/scootbg"
start() { # what it is started with
    "$@" "$scoot" --headless --width 320 --height 200 --socket "$top/ipc" > "$top/log" 2>&1 & pid=$!
    for _ in $(seq 200); do [ -S "$top/ipc" ] && "$scoot" msg version > /dev/null 2>&1 && return; sleep 0.05; done
    echo "it does not start" >&2; cat "$top/log" >&2; exit 2
}
stop() { kill $pid; wait $pid 2>/dev/null; pid=; rm -f "$top/ipc"; }
msg() { "$scoot" msg "$@" 2>&1 | sed "s#$top#TOP#g; s/\"generation\": *[0-9]*/N/"; }
came() { for _ in $(seq 100); do [ -s "$1" ] && break; sleep 0.05; done; sort "$1" 2>/dev/null | sed "s#$top#TOP#g"; }
# Blood has the look's picture checked by the same program, Rust by itself.
handed() { came "$top/handed" | grep -v ' check-image '; rm -f "$top/handed"; }
told() { msg action spawn sh -c "env | grep '^XDG_[CS][UE]' > $top/env.new; mv $top/env.new $top/env" > /dev/null; came "$top/env"; rm -f "$top/env"; }
for given in "XDG_SESSION_TYPE= XDG_SESSION_DESKTOP=" "XDG_SESSION_TYPE=tty XDG_SESSION_DESKTOP=other XDG_CURRENT_DESKTOP=other"; do
    echo "== told, from $given"; start env $given; told; stop
done
echo "== the start"
printf '[wallpaper]\nimage = "a.png"\n' > "$top/config/scoot/config.toml"
start env; handed
echo "== a reload that waits"
touch "$top/slow"; began=$(date +%s%N); msg reload --wait-wallpaper --json; took=$(( ($(date +%s%N) - began) / 1000000 ))
[ $took -ge 600 ] && [ $took -lt 3000 ] && echo waited || echo "took $took ms"
began=$(date +%s%N); msg reload --json; [ $(( ($(date +%s%N) - began) / 1000000 )) -lt 400 ] && echo "did not wait"; sleep 0.8; rm "$top/slow"; handed
echo "== one that fails, and is tried again"
touch "$top/fails"; msg reload --wait-wallpaper --json; rm "$top/fails"; msg reload --wait-wallpaper --json; handed
echo "== a look"
echo > "$top/config/scoot/config.toml"; msg reload --wait-wallpaper --json; handed
for look in afterglow linen; do msg look-apply "$look" --json; handed; done
msg reload --look --json; handed
stop
echo "== how much is said"
printf '[wallpaper]\ncommand = "gone"\n' > "$top/config/scoot/config.toml"
for level in unset "" error off info,x=debug scoot=warn; do
    if [ "$level" = unset ]; then start env; else start env RUST_LOG="$level"; fi
    printf '[layout' > "$top/config/scoot/config.toml"; msg reload > /dev/null; stop
    printf '[wallpaper]\ncommand = "gone"\n' > "$top/config/scoot/config.toml"
    said=
    grep -q wayland-1 "$top/log" && said="info"
    grep -q '\[wallpaper\] section' "$top/log" && said="$said warn"
    grep -q 'could not reload' "$top/log" && said="$said error"
    echo "'$level': ${said:-nothing}"
done
