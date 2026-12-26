#!/usr/bin/env bash
# How both links fare when a private bus is late, slow to listen, goes away
# and comes back. Only Blood's is judged: Rust gives up on a bus whose socket is there before
# anyone listens, as on any busy machine, and what it said is there to compare. usage: dbus-follow.sh BLOOD_PROBE RUST_PROBE
set -euo pipefail
. "$(dirname "$(realpath "$0")")/../verdict.sh"; there "$1" "$2"; bad=0
blood=$(realpath "$1") rust=$(realpath "$2")
dir=$(mktemp -d /tmp/blood-dbus-XXXXXX)
end() { for p in $(jobs -rp); do kill "$p" 2>/dev/null || true; done; rm -rf "$dir"; }
trap end EXIT
cd "$dir"

bus() { # NAME
    cat >"$1.conf" <<END
<busconfig><type>session</type><auth>EXTERNAL</auth><listen>unix:path=$dir/$1</listen>
<policy context="default"><allow send_destination="*" eavesdrop="true"/><allow eavesdrop="true"/><allow own="*"/></policy></busconfig>
END
    dbus-daemon --nofork --config-file "$1.conf" 2>/dev/null &
    bus=$!
}

bus real

echo "== one call with a deadline"
name="blood-dbus-$$"
sed "s|unix:path=[^<]*|unix:abstract=$name|" real.conf >abstract.conf
dbus-daemon --nofork --config-file abstract.conf 2>/dev/null & hidden=$!
sleep 0.2
"$blood" serve real a.b.C >/dev/null &
sleep 0.2
# once ADDRESS NAME MS WHAT: calls it, and looks for WHAT in the answer.
once() { local said; said=$("$blood" once "$1" "$2" "$3" 2>&1) || true; echo "$said"; [[ $said == $4* ]] || { echo "WRONG: not '$4'"; bad=1; }; }
once "unix:path=$dir/real" a.b.C 1000 answer
once "unix:path=$dir/real" a.b.Nobody 1000 "none: org.freedesktop.DBus.Error.ServiceUnknown"
once "unix:abstract=$name" a.b.Nobody 1000 "none: org.freedesktop.DBus.Error.ServiceUnknown"
once "unix:path=$dir/none" a.b.C 1000 "none: cannot reach the bus"
once "tcp:host=localhost" a.b.C 1000 "none: cannot reach the bus"
once "unix:path=$dir/$(printf 'x%.0s' {1..200})" a.b.C 1000 "none: cannot reach the bus"
kill -STOP $hidden
once "unix:abstract=$name" a.b.C 300 "none: the bus did not answer in time"
kill -CONT $hidden
# followed WAKES WORD...: what it said of the bus, in that order, and that it did not spin.
followed() {
    local most=$1 w; shift; wait $pid || true; tr '\n' ' ' <out; grep wakes err || true; w=$(grep -oE '[0-9]+ wakes' err out -h | head -1)
    [ "$(grep -oE 'absent|made|lost' out | paste -sd' ')" = "$*" ] && [ "${w%% *}" -le "$most" ] || { [ $side = rust ] || { echo "WRONG: not '$*' in $most wakes"; bad=1; }; }
}
for side in blood rust; do
    probe=${!side}
    echo "== $side: the bus starts late, goes away, comes back"
    "$probe" follow "$dir/$side.bus" 4 >out 2>err & pid=$!
    sleep 0.7; bus $side.bus
    sleep 0.7; kill $bus; rm -f $side.bus
    sleep 0.7; bus $side.bus
    followed 30 absent made lost made

    echo "== $side: the socket is there 300 ms before anyone listens"
    "$probe" follow "$dir/$side.late" 4 >out 2>err & pid=$!
    sleep 0.3; "$rust" late $side.late real 300 &
    followed 30 absent made
done
exit $bad
