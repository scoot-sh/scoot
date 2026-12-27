# Copies and drags between X and Wayland programs, the lock, a window's own
# frame and the server's end, for xwayland-compare.sh; what came of each is in
# OUT/a.events. TOOLS as in xwayland-scenes.sh, and TOOLS-gtk with a python
# that has GTK 3 and TOOLS-gtk.env that says where its libraries are.
PATH=$TOOLS-python/bin:$TOOLS-xclip/bin:$TOOLS-wlclip/bin:$PATH
here=$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)
note() { echo "$*" >> "$out/a.events"; }
step() { shot "$1"; note "== $1"; }
sum() { printf '%s ' "$1"; timeout 8 "${@:2}" 2>&1 | head -c 20000000 | md5sum | cut -c1-12; }
client() { mkfifo "$XDG_RUNTIME_DIR/$1"; python3 "$here/xwayland-client.py" "$out/$1.log" < "$XDG_RUNTIME_DIR/$1" 2> "$out/$1.err" & mine+=($!); eval "exec {fd}> \"$XDG_RUNTIME_DIR/$1\""; eval "$1=$fd"; for _ in $(seq 100); do grep -q ready "$out/$1.log" 2> /dev/null && break; sleep .05; done; }
tell() { local fd=${!1}; shift; echo "$*" >&"$fd"; }
client x
tell x open one class=one,One color=0x4080c0; step 01-one
# From X. The programs that own a selection stay behind, and end with us.
xcopy() { xclip "$@" > /dev/null 2>&1; sleep .3; }
printf 'from X' | xcopy -selection clipboard; note "$(sum clip wl-paste -n)"; note "$(timeout 5 wl-paste -l | sort | tr '\n' ' ')"
printf 'picked in X' | xcopy -selection primary; note "$(sum primary wl-paste -n -p)"
head -c 3000000 < <(yes 'a long line of X') | xcopy -selection clipboard; note "$(sum large-from-x wl-paste -n)"
printf 'png' | xcopy -selection clipboard -t image/png; note "$(sum image wl-paste -n -t image/png)"; note "$(timeout 5 wl-paste -l | tr '\n' ' ')"
# To X.
printf 'from Wayland' | wl-copy; sleep .3; note "$(sum to-x xclip -o -selection clipboard)"; note "$(timeout 5 xclip -o -selection clipboard -t TARGETS | sort | tr '\n' ' ')"
printf 'picked in Wayland' | wl-copy -p; sleep .3; note "$(sum primary-to-x xclip -o -selection primary)"
head -c 3000000 < <(yes 'a long line of Wayland') | wl-copy; sleep .3; note "$(sum large-to-x xclip -o -selection clipboard)"
printf '' | wl-copy; sleep .3; note "$(sum empty-to-x xclip -o -selection clipboard)"
wl-copy --clear; sleep .3; note "$(sum cleared xclip -o -selection clipboard)"
step 02-copies
# With a Wayland window in focus X programs neither get nor set it.
foot -a way -T way sh -c 'exec cat' > /dev/null 2>&1 & mine+=($!); foot=$!; sleep .4
printf 'secret' | wl-copy; sleep .3; note "$(sum unfocused-read xclip -o -selection clipboard)"
printf 'forced' | xcopy -selection clipboard; note "$(sum unfocused-write wl-paste -n)"
step 03-unfocused
kill $foot; sleep .3
# Drags, from the left half of a window to the right half of another.
. "$TOOLS-gtk.env"
gtk() { GDK_BACKEND=$1 "$TOOLS-gtk/bin/python3" "$here/xwayland-gtk.py" "$2" "$3" "$out/drags" ${4:-} 2> "$out/$2.err" & mine+=($!); gtks+=($!); for _ in $(seq 100); do grep -q "$2 ready" "$out/drags" 2> /dev/null && break; sleep .05; done; sleep .3; }
drag() { say pointer move $1 $2; say pointer button left press; for i in 1 2 3 4 5 6 7 8; do say pointer move $(($1 + ($3 - $1) * i / 8)) $(($2 + ($4 - $2) * i / 8)); sleep .06; done; sleep .3; say pointer button left release; sleep .5; } > /dev/null
tell x destroy one; sleep .2
gtks=()
gtk x11 xa 'dragged in X'; gtk wayland wb 'dragged in Wayland'; step 04-two
drag 150 400 1100 400; note "$(cat "$out/drags"; : > "$out/drags")"; step 05-x-to-wayland
drag 800 400 450 400; note "$(cat "$out/drags"; : > "$out/drags")"; step 06-wayland-to-x
drag 150 400 450 400; note "$(cat "$out/drags"; : > "$out/drags")"; step 07-x-to-itself
drag 150 400 150 5; note "$(cat "$out/drags"; : > "$out/drags")"; step 08-x-to-nowhere
drag 800 400 800 5; note "$(cat "$out/drags"; : > "$out/drags")"; step 09-wayland-to-nowhere
for p in "${gtks[@]}"; do kill $p; done; sleep .3; gtks=()
gtk x11 xc 'moved in X' move; gtk x11 xd 'in another X program'; step 10-two-x
drag 150 400 1100 400; note "$(cat "$out/drags"; : > "$out/drags")"; step 11-x-to-x
for p in "${gtks[@]}"; do kill $p; done; sleep .3
# A window that draws its own frame moves and sizes itself.
tell x open box class=box,Box type=dialog size=400x300 color=0x40c080; step 12-box
say pointer move 600 400; say pointer button left press; sleep .1; tell x haul box 8 1; sleep .1; say pointer move 700 450; say pointer button left release; step 13-moved
say pointer move 700 450; say pointer button left press; sleep .1; tell x haul box 4 1; sleep .1; say pointer move 760 500; say pointer button left release; step 14-sized
tell x haul box 8 1; sleep .1; say pointer move 300 300; step 15-no-press
