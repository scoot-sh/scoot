# What xwayland-compare.sh plays: xwayland-try.sh sources it. TOOLS is a folder
# with python, xterm and xclip as nix build leaves them.
PATH=$TOOLS-python/bin:$TOOLS-xterm/bin:$TOOLS-xclip/bin:$TOOLS-wlclip/bin:$PATH
here=$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)
clients=()
client() { mkfifo "$XDG_RUNTIME_DIR/$1"; python3 "$here/xwayland-client.py" "$out/$1.events" < "$XDG_RUNTIME_DIR/$1" 2> "$out/$1.err" & mine+=($!); eval "exec {fd}> \"$XDG_RUNTIME_DIR/$1\""; eval "$1=$fd"; for _ in $(seq 100); do grep -q ready "$out/$1.events" 2> /dev/null && break; sleep .05; done; }
tell() { local fd=${!1}; shift; echo "$*" >&"$fd"; }
step() { shot "$1"; tell a sync; sleep .05; echo "== $1" >> "$out/a.events"; }
client a
tell a open one class=one,One title=first delete=1 color=0x4080c0; step 01-one
tell a open two class=two,Two title=second color=0xc08040 delete=1 take=1; step 02-two
tell a props one; tell a props two; tell a root; step 03-props
say action focus-column left; step 04-left
say action focus-column right; step 05-right
tell a open box class=box,Box title=dialog type=dialog above=two size=300x200 color=0x40c080; step 06-dialog
tell a props box; tell a place box - - 500 260; step 07-grown
tell a place box 40 50 - -; step 08-not-moved
tell a place one 40 50 400 300; step 09-tiled-stays
tell a state box add fullscreen; step 10-full
tell a props box; tell a state box remove fullscreen; step 11-unfull
tell a state two toggle maximized; step 12-max
tell a state two toggle maximized; step 13-unmax
tell a open menu loose=1 at=200,300 size=150x250 color=0xf0f0a0; step 14-menu
say pointer click 250 350; step 15-menu-click
tell a place menu 400 320 150 100; step 16-menu-moves
tell a destroy menu; step 17-menu-gone
tell a open placed class=p,P type=utility placed=1 at=100,120 size=200x150 color=0xc040c0; step 18-placed
tell a open far class=p,P type=utility placed=1 at=1200,700 size=200x150 color=0xc04040; step 19-placed-out
tell a destroy far; tell a destroy placed; step 20-both-gone
tell a open fixed class=f,F min=240x160 max=240x160 size=240x160 color=0x808080; step 21-fixed
say type 'ab'; step 22-typed
tell a set fixed title=renamed; step 23-renamed
tell a unmap fixed; step 24-unmapped
tell a map fixed; step 25-mapped-again
tell a iconify one; step 26-iconify
tell a activate one; step 27-activate
tell a set two input=0; say action focus-window-id 2; step 28-take-focus-only
tell a open never class=n,N input=0 color=0x202020; step 29-never
say pointer click 640 400; step 30-click
say pointer click 100 400; step 31-click
tell a destroy never; tell a destroy fixed; step 32
tell a open full class=full,Full state=fullscreen color=0xffffff; step 33-born-full
tell a destroy full; step 34
tell a open gtk class=gtk,Gtk extents=10,10,8,12 size=400x300 color=0x00a0a0; step 35-extents
tell a open bad class=bad,Bad extents=60000,60000,0,0; step 36-bad-extents
tell a destroy bad; tell a destroy gtk; step 37
foot -a way -T way sh -c 'echo wayland; exec cat' > /dev/null 2>&1 & mine+=($!); sleep .4; step 38-foot
tell a activate one; step 39-activate-from-foot
say action focus-window-id 1; step 40-to-x
bg xterm -fa 'DejaVu Sans Mono' -fs 11 -T term -e sh -c 'printf "xterm here\n"; exec cat'; sleep .8; step 41-xterm
say type 'Hello, X! 123'; step 42-typed
say output-scale 1 2; sleep .5; step 43-scale
tell a props one; step 44-props
say output-scale 1 1.5; sleep .5; step 45-scale
say output-scale 1 1; sleep .5; step 46-unscaled
say action close-window; step 47-close-xterm
for id in 1 2; do say action focus-window-id $id; say action close-window; done; step 48-asked-to-close
tell a destroy one; step 49
