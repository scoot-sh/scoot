# Sourced: a headless scoot and a bus of one's own, for either notification
# daemon. Needs lock-session.sh for the scoot.
. "$(dirname "$(realpath "${BASH_SOURCE[0]}")")/../lock-session.sh"
N=org.freedesktop.Notifications
# bus: a private bus; nothing here may reach the session's.
bus() {
  cat > $XDG_RUNTIME_DIR/bus.conf <<END
<busconfig><type>session</type><auth>EXTERNAL</auth><listen>unix:path=$XDG_RUNTIME_DIR/bus</listen><limit name="max_message_size">100000000</limit>
<policy context="default"><allow send_destination="*" eavesdrop="true"/><allow eavesdrop="true"/><allow own="*"/></policy></busconfig>
END
  dbus-daemon --nofork --config-file $XDG_RUNTIME_DIR/bus.conf 2> /dev/null & BP=$!
  until [ -S $XDG_RUNTIME_DIR/bus ]; do sleep .02; done
  export DBUS_SESSION_BUS_ADDRESS=unix:path=$XDG_RUNTIME_DIR/bus
}
# daemon PROGRAM [ARGUMENT...]: started and answering; its pid is in D.
daemon() {
  mine || exit 9
  P=$1; "$@" daemon --font $FONT > $XDG_RUNTIME_DIR/notify.log 2>&1 & D=$!
  for _ in $(seq 200); do "$P" msg version > /dev/null 2>&1 && return; sleep .02; done; echo "it does not answer" >&2; cat $XDG_RUNTIME_DIR/notify.log >&2; return 1
}
# tell APP REPLACES ICON SUMMARY BODY ACTIONS HINTS EXPIRE, the last as busctl takes them.
tell() { local a=$1 r=$2 i=$3 s=$4 b=$5 act=$6 h=$7 e=$8; busctl --address=$DBUS_SESSION_BUS_ADDRESS call $N /org/freedesktop/Notifications $N Notify 'susssasa{sv}i' -- "$a" "$r" "$i" "$s" "$b" $act $h "$e" > /dev/null; }
leave() { kill $D 2> /dev/null; wait $D 2> /dev/null; kill $BP; wait $BP 2> /dev/null; close; }
