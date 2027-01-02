#!/usr/bin/env bash
# notify.sh RUST BLOOD [DIR]: the same calls and commands to both notification
# daemons, and to the Rust one twice as a control: what they answer, signal,
# print, run, and tell the bar and the compositor. A private bus, private
# directories, stand-ins for the bar and scoot; nothing of the session is used.
set -u
. "$(dirname "$(realpath "$0")")/../verdict.sh"; there "$1" "$2"
here=$(dirname "$(realpath "$0")"); RUST=$(realpath "$1"); BLOOD=$(realpath "$2"); OUT=${3:-$(mktemp -d /tmp/blood-notify-XXXXXX)}; mkdir -p "$OUT"; rm -rf "${OUT:?}"/*
N=org.freedesktop.Notifications
kids=(); end() { for p in "${kids[@]}"; do kill "$p" 2>/dev/null; done; }; trap end EXIT
one() { # NAME PROGRAM SCENE
  local T=$OUT/$1-$3 B=$2 scene=$3; kids=()
  local dir; dir=$(mktemp -d /tmp/blood-notify-run-XXXXXX)
  export XDG_RUNTIME_DIR=$dir/run XDG_CONFIG_HOME=$dir/cfg XDG_STATE_HOME=$dir/state HOME=$dir WAYLAND_DISPLAY=nowhere SCOOT_SOCKET=$dir/run/scoot.sock TZ=UTC RAN=$T.ran
  mkdir -p "$dir/run" "$dir/cfg/scoot" "$dir/state"; chmod 700 "$dir/run"; : >"$RAN"
  cat >"$dir/bus.conf" <<END
<busconfig><type>session</type><auth>EXTERNAL</auth><listen>unix:path=$dir/bus</listen><limit name="max_message_size">100000000</limit>
<policy context="default"><allow send_destination="*" eavesdrop="true"/><allow eavesdrop="true"/><allow own="*"/></policy></busconfig>
END
  dbus-daemon --nofork --config-file "$dir/bus.conf" 2>/dev/null & kids+=($!)
  until [ -S "$dir/bus" ]; do sleep .02; done; sleep .05
  export DBUS_SESSION_BUS_ADDRESS=unix:path=$dir/bus
  bar() { perl "$here/notify-peer.pl" "$XDG_RUNTIME_DIR/scootbar-nowhere.sock" "$T.bar" "$1" & barpid=$!; kids+=($!); soon test -S "$XDG_RUNTIME_DIR/scootbar-nowhere.sock"; }
  perl "$here/notify-peer.pl" "$SCOOT_SOCKET" "$T.scoot" scoot & kids+=($!)
  daemon() { "$B" daemon "$@" >"$T.out" 2>>"$T.log" & dpid=$!; kids+=($dpid); for _ in $(seq 100); do [ -S "$XDG_RUNTIME_DIR/scootnotify-nowhere.sock" ] && "$B" msg version >/dev/null 2>&1 && return; sleep .02; done; echo "BAD: $B never opened its socket" >&2; exit 1; }
  busctl --address="$DBUS_SESSION_BUS_ADDRESS" monitor --json=short >"$T.wire" 2>/dev/null & kids+=($!)
  sleep .3
  say() { echo "\$ $*" >>"$T.said"; "$@" >>"$T.said" 2>&1; echo "= $?" >>"$T.said"; }
  msg() { say "$B" msg "$@"; }
  bus() { say busctl --address="$DBUS_SESSION_BUS_ADDRESS" --timeout=5 call $N /org/freedesktop/Notifications "$@"; }
  # APP REPLACES ICON SUMMARY BODY ACTIONS HINTS EXPIRE, the last three as busctl takes them.
  tell() { local a=$1 r=$2 i=$3 s=$4 b=$5 act=$6 h=$7 e=$8; bus $N Notify 'susssasa{sv}i' -- "$a" "$r" "$i" "$s" "$b" $act $h "$e"; }
  "scene_$scene"
  sleep .3; end; wait 2>/dev/null
  # Times of day, and this run's own paths and program, are not part of it.
  sed -i -E "s#$dir#DIR#g; s#$B#scootnotify#g; s/[0-9]{13}/TIME/g; s/pid [0-9]+/pid N/g" "$T".{said,log,bar,scoot,ran,events} 2>/dev/null
  # Whether a program sees its bus end before it is ended itself is chance.
  sed -i -E '/the bus went away/d' "$T".log 2>/dev/null
  jq -c 'select(.interface!="org.freedesktop.DBus" and .type!="method_call" and .sender!="org.freedesktop.DBus" and .member!="Disconnected")|[.type,.path,.interface,.member,.error_name,.payload]' "$T.wire" 2>/dev/null | sed "s#$dir#DIR#g" >"$T.bus"; rm -f "$T.wire"
  rm -rf "$dir"
}
look() { msg list; msg list --json; msg history; msg history --json; }
scene_calls() {
  bar full; daemon
  bus $N GetCapabilities; bus $N GetServerInformation; bus $N Dance; bus $N GetCapabilities s x; bus $N Notify s x; bus $N CloseNotification u 9; bus org.freedesktop.DBus.Peer Ping; bus org.freedesktop.DBus.Peer GetMachineId; bus org.freedesktop.DBus.Introspectable Introspect; bus org.example.Other Ping; bus org.freedesktop.DBus.Peer Other
  say busctl --address="$DBUS_SESSION_BUS_ADDRESS" call $N / $N GetCapabilities
  tell org.example.Mail 0 mail-unread "One <b>&amp;" 'a <b>bold</b> <i>it</i> &lt;x&gt; <a href="http://x">link</a> & more<br/>end' '4 default Open del Delete' '3 urgency y 1 category s email.arrived desktop-entry s org.example.Mail' 0
  tell chat 0 /tmp/x.png "Two" $'line\nline\ttab\x01' 0 '2 urgency y 2 image-path s /a/b.png' -1
  tell other 0 "" "" "" '3 a A b' '3 urgency s high transient b true value i 300' 5000
  tell low 0 "" "low" "" 0 '1 urgency y 0' -1
  look
  tell org.example.Mail 1 "" "One again" "new" '2 x X' 0 0
  tell stranger 1 "" "not mine" "" 0 0 0
  tell nobody 77 "" "no such" "" 0 0 0
  look
  for n in 1 2 3 4 5 6 7 8 9 10 11 12; do tell flood 0 "" "f$n" "" 0 0 0; done
  look
  bus $N CloseNotification u 1; bus $N CloseNotification u 1; bus $N CloseNotification u 0; look
  tell pix 0 "" "image" "" 0 '1 image-data (iiibiiay) 1 1 4 true 8 4 4 1 2 3 4' 0
  tell pix 0 "" "image" "" 0 '1 image-data (iiibiiay) 9 1 4 true 8 4 4 1 2 3 4' 0
  tell pix 0 "" "image" "" 0 '1 image-data (iiibiiay) 2 1 6 false 8 3 6 1 2 3 4 5 6' 0
  msg list --json; msg version
}
scene_user() {
  bar full; daemon
  "$B" msg subscribe >"$T.events" 2>&1 & kids+=($!); sleep .2
  tell org.example.Mail 0 "" "mail" "b" '4 default Open del Delete' '1 desktop-entry s org.example.Mail' 0
  tell chat 0 "" "chat" "b" '2 default Open' '1 resident b true' 0
  tell none 0 "" "plain" "b" 0 0 0
  msg invoke 1 del; msg invoke 1; msg invoke 2; msg invoke 2 nope; msg invoke 3; msg go; msg go 2; msg go 99; msg go 0; look
  msg dismiss 99; msg dismiss 2; tell a 0 "" "x" "" 0 0 0; tell b 0 "" "y" "" 0 0 0; msg dismiss --all; msg dismiss --all; look
  msg restore; msg restore 1; msg restore 99; look
  msg clear 2; msg clear 2; msg clear --app a; msg clear --app a; look; msg clear --all; msg restore; look
  msg dnd; msg dnd on; tell held 0 "" "h1" "" '2 k Kay' 0 1000; tell held 0 "" "h2" "" 0 '1 urgency y 2' 1000; tell low 0 "" "h3" "" 0 '1 urgency y 0' 0; tell brief 0 "" "h4" "" 0 '1 transient b true' 0; look
  msg invoke --entry 1 k; for k in 5 6 7 8 9 10; do msg invoke --entry $k k; done; msg history; msg restore 6; look; msg dnd toggle; msg dnd status; look
  tell held 0 "" "again" "" 0 0 0; msg dismiss --all
  msg center; msg center open --json; msg stack; msg reload; msg reload --look; msg subscribe news; msg list
}
scene_time() {
  printf 'timeout_normal_ms = 400\ntimeout_low_ms = 200\nhistory_max = 4\nmax_live = 3\n' >"$XDG_CONFIG_HOME/scoot/notify.toml"
  bar full; daemon
  "$B" msg subscribe close notify >"$T.events" 2>&1 & kids+=($!); sleep .2
  tell a 0 "" "short" "" 0 0 150; tell b 0 "" "usual" "" 0 0 -1; tell c 0 "" "low" "" 0 '1 urgency y 0' -1; msg list; sleep .8; look
  for n in 1 2 3 4 5; do tell "app$n" 0 "" "n$n" "" 0 0 0; done; look
  tell u 0 "" "u" "" 0 '1 urgency y 2' 0; tell v 0 "" "v" "" 0 '1 urgency y 2' 0; tell w 0 "" "w" "" 0 '1 urgency y 2' 0; tell z 0 "" "z" "" 0 '1 urgency y 2' 0; look
  tell r 0 "" "r" "" 0 0 800; sleep .4; id=$("$B" msg list --json | jq '.notifications[-1].id'); tell r "$id" "" "r2" "" 0 0 800; sleep .6; msg list; sleep .6; msg list
}
scene_rules() {
  cat >"$XDG_CONFIG_HOME/scoot/notify.toml" <<'END'
output = "DP-1"
dnd_from = "00:00"
dnd_to = "23:59"
bar_icon_unread = "bell"
bar_icon_dnd = "bell-off"
[[rule]]
app_name = "ring"
exec = ["sh", "-c", 'echo "$SCOOTNOTIFY_ID|$SCOOTNOTIFY_APP|$SCOOTNOTIFY_SUMMARY|$SCOOTNOTIFY_BODY|$SCOOTNOTIFY_URGENCY|$SCOOTNOTIFY_CATEGORY|$SCOOTNOTIFY_DESKTOP_ENTRY" >> "$RAN"']
END
  bar bare; daemon; msg dnd
  tell ring 0 "" "sum <b>" "bo<b>d</b>y" 0 '2 category s cat desktop-entry s ent' 0; tell quiet 0 "" "q" "" 0 0 0; sleep .3; look
  msg dnd off; tell ring 0 "" "two" "" 0 0 0; sleep .3; look
  printf 'history_max = "x"\n' >"$XDG_CONFIG_HOME/scoot/notify.toml"; msg reload; msg dnd; msg list
  rm "$XDG_CONFIG_HOME/scoot/notify.toml"; msg reload; msg dnd; msg list --json
}
scene_alone() { # No bar at first, then one, and a second daemon.
  daemon; tell a 0 "" "one" "" 0 0 0; sleep .2; bar full; sleep .3; tell b 0 "" "two" "" 0 0 0; sleep .2
  kill $barpid; sleep .1; tell c 0 "" "three" "" 0 0 0; sleep 1.3; bar full; sleep .4
  "$B" daemon >"$T.second" 2>&1; echo "= $?" >>"$T.second"; sed -i "s#$B#scootnotify#g; s/[a-z-]* (pid [0-9]*)/X (pid N)/; s#/tmp/blood-notify-run-[A-Za-z0-9]*#DIR#g" "$T.second"
  kill $dpid; sleep .2; msg list; daemon; tell d 0 "" "four" "" 0 0 0; msg list
}
# The same random steps for each: SEED picks them.
scene_random() {
  printf 'history_max = 6\nmax_live = 4\n' >"$XDG_CONFIG_HOME/scoot/notify.toml"; daemon; RANDOM=${SEED:-1}
  "$B" msg subscribe >"$T.events" 2>&1 & kids+=($!); sleep .2
  local apps=(mail chat org.example.Mail) bodies=("" "plain" "<b>b" "a &amp; <i>b</i>" "&bad; <u>x</b>") acts=(0 '2 default Open' '4 default D k K') hints=(0 '1 urgency y 0' '1 urgency y 2' '1 transient b true' '1 resident b true' '2 urgency y 2 transient b true' '1 value i 40') i r
  p() { r=$((RANDOM % $1)); }
  for i in $(seq "${STEPS:-160}"); do p 24; case $r in
    [0-7]) p 3; local a=${apps[r]}; p 5; local b=${bodies[r]}; p 3; local c=${acts[r]}; p 7; local h=${hints[r]}; p 3; local o=0; [ $r = 0 ] && { p 25; o=$r; }; tell "$a" $o "" "s$i" "$b" "$c" "$h" 0 ;;
    8|9) p 25; bus $N CloseNotification u $r ;; 10) p 25; msg dismiss $((r+1)) ;; 11) p 25; msg invoke $((r+1)) ;; 12) p 25; msg invoke $((r+1)) k ;;
    13) p 30; msg invoke --entry $((r+1)) ;; 14) msg restore ;; 15) p 30; msg restore $((r+1)) ;; 16) p 30; msg clear $((r+1)) ;; 17) p 3; msg clear --app ${apps[r]} ;;
    18|19) msg dnd toggle ;; 20) msg go ;; 21) p 6; [ $r = 0 ] && msg dismiss --all ;; 22) p 6; [ $r = 0 ] && msg clear --all ;; 23) p 25; msg go $r ;; esac
    [ $((i % 5)) = 0 ] && { msg list --json; msg history --json; }; done
}
# Texts full of markup, whole and broken, and hints of every type.
scene_texts() {
  printf 'history_max = 4\nmax_live = 100\n' >"$XDG_CONFIG_HOME/scoot/notify.toml"; daemon; local i s h
  mapfile -t texts < <(perl -CO -e 'srand($ARGV[0]); my @p=("<b>","</b>","<i>","</i>","<u>","</u>","<a href=\"http://x.y/z\">","</a>","<img src=\"a\" alt=\"pic\"/>","<img alt=q>","<","< b>","<b","</","<br>","<br/>","<B>","</B >","<script>","&amp;","&lt;","&gt;","&quot;","&apos;","&#65;","&#x263a;","&#xD800;","&#0;","&nbsp;","&","&;","&#;","word"," ","  ","\x{e9}","\x{1f600}","\x{200f}","\\","\"","\t"); for (1..$ARGV[1]) { print join("", map { $p[rand @p] } 1..1+rand 14), "\n" }' "${SEED:-1}" "${STEPS:-160}")
  hints=('urgency s 2' 'urgency i 2' 'urgency y 9' 'value y 200' 'value u 70' 'value d 0.5' 'category i 4' 'category s a.b' 'desktop-entry s x' 'image-path s file:///a%20b.png' 'image_path s firefox' 'image-path s relative/x.png' 'transient i 1' 'resident b true' 'x-canonical-private-synchronous s v' 'sound-file s /x' 'suppress-sound b true' 'x u 5' 'z as 2 a b' 'image_data (iiibiiay) 1 1 3 false 8 3 3 1 2 3' 'icon_data (iiibiiay) 1 1 3 false 8 3 3 1 2 3')
  for i in "${!texts[@]}"; do s=${texts[i]}; h=${hints[i % 21]}; tell "$s" 0 "$s" "$s" "$s" "2 $((i%3)) L$i" "1 $h" 0; done; msg list --json; msg dismiss --all; msg history --json
}
# One setting at a time: which values are taken, and which refused.
scene_settings() {
  local c=$XDG_CONFIG_HOME/scoot/notify.toml keys='timeout_low_ms timeout_normal_ms timeout_max_ms max_live rate_per_sec rate_burst history_max dnd_allows_critical dnd_from width_px max_visible margin_px anchor output body_lines time_format border_px radius low_urgency time_style stack pause_when_idle_secs hold_while_fullscreen bar_icon_unread bar_icon_dnd look nonsense center.width_px center.edge center.side center.nope effects.blur effects.opacity effects.shadow card.font_px card.padding_px title.font_px title.weight title.color card.radius title.size rule.app_name rule.category rule.urgency rule.set_urgency rule.timeout_ms rule.hide rule.history rule.output rule.dnd_bypass rule.exec rule.summary_contains rule.desktop_entry rule.nope'
  local values=(0 1 7 40 300 1024 86400001 -1 4294967296 1.5 true false '""' '"x"' '"low"' '"critical"' '"08:30"' '"24:00"' '"top-right"' '"top"' '"12h"' '"DP-1"' '"left"' '"deck"' '"center"' '"absolute"' '"a b"' '[]' '["sh"]' '[1]' '{}' 'x' '"#ff0000"')
  for k in $keys; do for v in "${values[@]}"; do
    case $k in *.*) t=${k%%.*}; [ $t = rule ] && t="[$t]"; printf '[%s]\n%s = %s\n' "$t" "${k#*.}" "$v" ;; *) printf '%s = %s\n' "$k" "$v" ;; esac >"$c"
    "$B" daemon --check >/dev/null 2>&1; echo "$k = $v: $?"; done; done >"$T.taken"
}
scene_refused() {
  printf 'width_px = "wide"\n' >"$XDG_CONFIG_HOME/scoot/notify.toml"; bar full; daemon; msg list; msg list --json; msg list --json | grep -c Check
}
scene_words() {
  local words=("" "--help" "-h" "--version" "-V" "dance" "msg" "msg dance" "daemon --dance" "daemon --config" "daemon --font" "msg list x" "msg history x" "msg dnd x" "msg dnd on off" "msg restore x" "msg restore 0" "msg restore 1 2" "msg clear" "msg clear 0" "msg clear --app" "msg clear --app a b" "msg stack x" "msg go x" "msg go 1 2" "msg go +3" "msg go 4294967296" "msg dismiss" "msg dismiss 0" "msg dismiss 1 --all" "msg dismiss 1 2" "msg invoke" "msg invoke 0" "msg invoke 1 a b" "msg invoke --entry" "msg invoke --entry 0" "msg invoke --entry 1 a b" "msg reload x" "msg subscribe x" "msg wait x" "msg wait --app" "msg wait --timeout" "msg wait --timeout x" "msg wait --timeout 99999999999999999999" "msg wait --timeout 31536001" "msg version x" "msg center x" "msg center open x" "msg center --edge" "msg center --edge left" "msg center --bell" "msg center --bell 5" "msg center --bell 5,4" "msg center --output" "msg list" "msg center" "msg subscribe" "msg wait")
  for w in "${words[@]}"; do say "$B" $w; done
  local c=$XDG_CONFIG_HOME/scoot/notify.toml; say "$B" daemon --check; say "$B" daemon --check --config /nope; say "$B" daemon --check --config /tmp
  : >"$c"; say "$B" daemon --check
  XDG_RUNTIME_DIR= say "$B" msg list; XDG_RUNTIME_DIR=rel say "$B" msg list; WAYLAND_DISPLAY=/a/ say "$B" msg list
  DBUS_SESSION_BUS_ADDRESS=tcp:host=x say "$B" daemon; DBUS_SESSION_BUS_ADDRESS=unix:path=/nope say "$B" daemon
}
scene_wait() {
  daemon; tell a 0 "" "there already" "" 0 0 0
  msg wait --app a; msg wait --summary-contains ready; msg wait --app a --summary-contains no --timeout 1; msg wait --timeout 0 --app q
  "$B" msg wait --app late --timeout 5 >"$T.events" 2>&1 & w=$!; sleep .2; tell late 0 "" "here" "" '2 z Z' 0 0; wait $w; echo "= $?" >>"$T.events"
  "$B" msg subscribe >"$T.sub" 2>&1 & w=$!; sleep .2; kill $dpid; wait $w; echo "= $?" >>"$T.sub"
}
export -f one
scenes=${SCENES:-calls user time rules alone random texts settings refused words wait}
for s in $scenes; do one rust "$RUST" "$s"; one again "$RUST" "$s"; one blood "$BLOOD" "$s"; done
# How often one asks where the bells, screens and windows are, and says that nothing is marked, is
# its own affair: what it tells them counts. That a mark goes again: feed_tests.blood.
sed -i -E '/"type":"(layout|outputs|windows|highlight-window")\}?$|"type":"(layout|outputs|windows)"/d' "$OUT"/*.{bar,scoot}
# The bus tells the messages of one moment in any order.
for f in "$OUT"/*.bus; do sort -o "$f" "$f"; done
# Blood words what is wrong with a file and with a bus in its own way; which it refuses is compared.
CUT='s/^(scootnotify: no compositor) \(.*\)(: headless)$/\1\2/; s/"0\.[0-9]+\.[0-9]+"/VERSION/; s/^scootnotify 0\.[0-9.]+$/scootnotify VERSION/; s/(config refused): .*/\1/; /^(  *\||1 \||; running on built-in|invalid type: |$)/d; s/(using built-in defaults\. )[^,]*(, expected u32)?"/\1"/; s/(cannot reach the session bus: ).*/\1/' \
  DIFF=${LINES_:-14} alike "$OUT" 0
