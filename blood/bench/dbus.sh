#!/usr/bin/env bash
# Compares the Blood D-Bus package with the Rust crate, on a private bus.
# usage: dbus.sh BLOOD_PROBE RUST_PROBE CORPUS_DIR [ITEMS] [ROUNDS]
set -euo pipefail
blood=$(realpath "$1") rust=$(realpath "$2") seeds=$(realpath "$3") items=${4:-200000} rounds=${5:-20000}
dir=$(mktemp -d /tmp/blood-dbus-XXXXXX)
# Only what this script started and is still running.
end() { for p in $(jobs -rp); do kill "$p" 2>/dev/null || true; done; rm -rf "$dir"; }
trap end EXIT
cd "$dir"

same() { if cmp -s "$2" "$3"; then echo "same: $1 ($(wc -c <"$2") bytes)"; else echo "DIFFERENT: $1"; diff "$2" "$3" | head -6 | cut -c1-600 || true; fi; }

"$blood" frames >f.blood; "$rust" frames >f.rust
same "messages written" f.blood f.rust

"$rust" corpus "$seeds" "$items" corpus
"$blood" judge corpus >j.blood; "$rust" judge corpus >j.rust
same "what $items items read as" j.blood j.rust
echo "differing items: $(diff j.blood j.rust | grep -c '^<' || true)"
echo "blood reads them: $(QUIET=1 "$blood" judge corpus)"
echo "rust reads them:  $(QUIET=1 "$rust" judge corpus)"

cat >bus.conf <<END
<busconfig><type>session</type><auth>EXTERNAL</auth><listen>unix:path=$dir/bus</listen>
<policy context="default"><allow send_destination="*" eavesdrop="true"/><allow eavesdrop="true"/><allow own="*"/></policy></busconfig>
END
dbus-daemon --nofork --config-file bus.conf 2>daemon.log &
until [ -S bus ]; do sleep 0.05; done
sleep 0.1

for server in blood rust; do
    name=org.scoot.Probe.$server
    "${!server}" serve bus $name >serve.$server & pid=$!
    until grep -q serving serve.$server; do sleep 0.05; done
    for client in blood rust; do
        rm -f relay
        "$rust" relay relay bus said.$client.$server &
        until [ -S relay ]; do sleep 0.05; done
        "${!client}" talk relay $name 3 >t.$client.$server
        for i in 1 2 3; do echo "$client asks $server: $("${!client}" talk bus $name "$rounds" 2>&1 >/dev/null)"; done
    done
    same "what both clients heard from the $server server" t.blood.$server t.rust.$server
    same "every byte both clients sent, signing in included" said.blood.$server said.rust.$server
    grep -E "VmHWM|RssAnon" /proc/$pid/status | sed "s/^/$server server: /"
    busctl --address="unix:path=$dir/bus" call $name /probe org.scoot.Probe Echo 'sa{sv}ad' -- hi 2 a i -3 b as 2 x y 2 0.5 1.5
    busctl --address="unix:path=$dir/bus" call $name /probe org.scoot.Probe Quit
    wait $pid
done
cat t.blood.blood
cat daemon.log
