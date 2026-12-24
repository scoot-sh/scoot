#!/usr/bin/env bash
# foot.sh SPIKE OUT.png: foot in the Blood server, a command typed into it, a picture taken.
set -u
export XDG_RUNTIME_DIR=$(mktemp -d /tmp/blood-compositor-run.XXXX)
mkfifo $XDG_RUNTIME_DIR/in; $1 --socket wl < $XDG_RUNTIME_DIR/in > $XDG_RUNTIME_DIR/log 2>&1 & S=$!
exec 7> $XDG_RUNTIME_DIR/in; sleep .3
WAYLAND_DISPLAY=wl foot -o main.workers=0 sh > $XDG_RUNTIME_DIR/foot.log 2>&1 & F=$!
sleep 1
printf 'stats\ntype echo "Hello from Blood: {ABC} ~$((6*7))" > /tmp/x-$$; cat /tmp/x-$$; rm /tmp/x-$$\\n\n' >&7
sleep .5; printf 'shot %s\nstats\n' "$2" >&7; sleep .5
echo quit >&7; sleep .2; kill $F $S 2>/dev/null; wait 2>/dev/null
cat $XDG_RUNTIME_DIR/log $XDG_RUNTIME_DIR/foot.log; rm -rf $XDG_RUNTIME_DIR
