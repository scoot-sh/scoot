#!/usr/bin/env bash
# How both links fare when a private bus is late, slow to listen, goes away
# and comes back. usage: dbus-follow.sh BLOOD_PROBE RUST_PROBE
set -euo pipefail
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
"$blood" once "unix:path=$dir/real" a.b.C 1000
"$blood" once "unix:path=$dir/real" a.b.Nobody 1000
"$blood" once "unix:abstract=$name" a.b.Nobody 1000
"$blood" once "unix:path=$dir/none" a.b.C 1000
"$blood" once "tcp:host=localhost" a.b.C 1000
"$blood" once "unix:path=$dir/$(printf 'x%.0s' {1..200})" a.b.C 1000
kill -STOP $hidden
"$blood" once "unix:abstract=$name" a.b.C 300
kill -CONT $hidden
for side in blood rust; do
    probe=${!side}
    echo "== $side: the bus starts late, goes away, comes back"
    "$probe" follow "$dir/$side.bus" 4 >out 2>err & pid=$!
    sleep 0.7; bus $side.bus
    sleep 0.7; kill $bus; rm -f $side.bus
    sleep 0.7; bus $side.bus
    wait $pid; tr '\n' ' ' <out; grep wakes err

    echo "== $side: the socket is there 300 ms before anyone listens"
    "$probe" follow "$dir/$side.late" 4 >out 2>err & pid=$!
    sleep 0.3; "$rust" late $side.late real 300 &
    wait $pid; tr '\n' ' ' <out; grep wakes err
done
