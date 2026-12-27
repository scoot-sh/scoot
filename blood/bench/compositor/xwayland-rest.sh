# Who gets the focus, looks, the bar, the scale "light" and the lock, for
# xwayland-compare.sh, with CONFIG=xwayland-look.toml. TOOLS as in
# xwayland-scenes.sh, and TOOLS-swaylock. BAR names a scootbar.
PATH=$TOOLS-python/bin:$TOOLS-xterm/bin:$TOOLS-swaylock/bin:$PATH
here=$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)
note() { echo "$*" >> "$out/a.events"; }
step() { shot "$1"; note "== $1"; }
client() { mkfifo "$XDG_RUNTIME_DIR/$1"; python3 "$here/xwayland-client.py" "$out/$1.log" < "$XDG_RUNTIME_DIR/$1" 2> "$out/$1.err" & mine+=($!); eval "exec {fd}> \"$XDG_RUNTIME_DIR/$1\""; eval "$1=$fd"; for _ in $(seq 100); do grep -q ready "$out/$1.log" 2> /dev/null && break; sleep .05; done; }
tell() { local fd=${!1}; shift; echo "$*" >&"$fd"; }
focused() { say windows | jq -r '.windows[] | select(.focused) | .title'; }
# The compositor starts it with what it was started with itself, not with ours.
cat > "$XDG_RUNTIME_DIR/app" << END
#!/bin/sh
echo "open w class=\$1,\$1 title=\$1 startup=\$DESKTOP_STARTUP_ID" > "$XDG_RUNTIME_DIR/\$1.in"
exec $(command -v python3) "$here/xwayland-client.py" "$out/\$1.log" < "$XDG_RUNTIME_DIR/\$1.keep" > /dev/null 2>&1
END
chmod +x "$XDG_RUNTIME_DIR/app"
# An app started by any means: its one window is opened at once.
prepare() { mkfifo "$XDG_RUNTIME_DIR/$1.keep"; ( exec 3<> "$XDG_RUNTIME_DIR/$1.keep"; for _ in $(seq 200); do [ -s "$XDG_RUNTIME_DIR/$1.in" ] && break; sleep .02; done; cat "$XDG_RUNTIME_DIR/$1.in" >&3; exec sleep 100 ) & mine+=($!); }
client a
tell a open one class=one,One title=one color=0x4080c0; step 01-look
tell a open two class=two,Two title=two color=0xc08040; tell a sync; sleep .3; note "same program: $(focused)"; step 02-look
tell a open ruled class=ruled,ruled title=ruled color=0x40c080; step 03-rule
prepare other; "$XDG_RUNTIME_DIR/app" other & mine+=($!); sleep .8; note "another program: $(focused)"; step 04-other
say action focus-window-id 1; prepare spawned; say action spawn "$XDG_RUNTIME_DIR/app" spawned; sleep .8; note "spawned: $(focused)"; step 05-spawned
say action focus-window-id 1; prepare left; say action spawn sh -c "$XDG_RUNTIME_DIR/app left & exit"; sleep .8; note "left behind by what was spawned: $(focused)"; step 06-left
say action focus-window-id 1; prepare fresh; say action spawn sh -c "$XDG_RUNTIME_DIR/app fresh & sleep .7"; sleep 1.6; note "whose parent went after it asked: $(focused)"; step 07-late
foot -a way -T way sh -c 'exec cat' > /dev/null 2>&1 & mine+=($!); foot=$!; sleep .5; note "a Wayland program: $(focused)"
say action focus-window-id 1; sleep .1; say action focus-column right; step 08
for i in 1 2 3 4; do say action focus-column left; done; step 09-scrolled
say action toggle-floating; step 10-float
say output-scale 1 2; sleep .4; step 11-scale
say output-scale 1 1.25; sleep .4; step 12-scale
sed -i 's/"light"/"sharp"/' "$XDG_CONFIG_HOME/scoot/config.toml"; note "$(say reload | tr -d ' \n')"; sleep .5; step 13-sharp
sed -i 's/"sharp"/"dull"/' "$XDG_CONFIG_HOME/scoot/config.toml"; note "$(say reload | tr -d ' \n')"; step 14-dull
sed -i 's/"dull"/"light"/; s/enabled = true/enabled = false/' "$XDG_CONFIG_HOME/scoot/config.toml"; note "$(say reload | tr -d ' \n')"; sleep .5; step 15-light
printf '[clock]\nformat = "%%Y"\n' > "$XDG_CONFIG_HOME/scoot/bar.toml"
"$BAR" daemon --font "$FONT" > /dev/null 2> "$out/bar.err" & mine+=($!); bar=$!; sleep 1.2; step 16-bar
tell a open three class=three,Three title=three color=0xffffff; step 17-bar
tell a set three title=retitled; step 18-bar
echo "== lock" >> "$out/a.log"
swaylock -c 334455 > /dev/null 2> "$out/lock.err" & lock=$!; mine+=($lock); for _ in $(seq 60); do say locked | grep -q '"locked": true' && break; sleep .05; done
note "$(say locked | tr -d ' \n')"; tell a open behind class=behind,Behind title=behind color=0xff0000; tell a open menu loose=1 at=100,100 size=300x300 color=0xffff00; sleep .3
tell a activate one; say type secret; say pointer click 200 200; step 19-locked
tell a sync; sleep .1; note "under the lock: $(sed -n '/== lock/,$p' "$out/a.log" | grep -cE 'KeyPress|Button')"
kill -USR1 $lock; sleep .5; note "$(say locked | tr -d ' \n')"; step 20-unlocked
note "$(focused)"; kill -0 $bar && note bar lives
