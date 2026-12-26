#!/usr/bin/env bash
# GStreamer's waylandsink, which hands its frames over as dma-bufs, in a
# headless compositor of its own: a hash of what the screen shows, and what was
# said of buffers. The client must be alive when the picture is taken.
#   no-card.sh compositor-video.sh SCOOT [FLAGS...]
# GSTBIN and GSTPLUG say where GStreamer and its plugins are, PIPE another
# pipeline, and SHOT where to leave the picture.
set -u
scoot=$1; shift; bad=0
. "$(dirname "$(realpath "$0")")/../verdict.sh"; there "$scoot" "$GSTBIN/bin/gst-launch-1.0"
export XDG_RUNTIME_DIR=$(mktemp -d /tmp/blood-video-run.XXXX) XDG_CONFIG_HOME=$(mktemp -d /tmp/blood-video-cfg.XXXX)
mkdir -p $XDG_CONFIG_HOME/scoot; printf '[animation]\nenabled = false\n' > $XDG_CONFIG_HOME/scoot/config.toml
"$scoot" --headless --width 1280 --height 800 --socket $XDG_RUNTIME_DIR/s "$@" > $XDG_RUNTIME_DIR/err 2>&1 & s=$!
# However it ends, also when nobody reads what it says any more.
trap 'kill $s ${g:-} 2> /dev/null; wait 2> /dev/null; rm -rf "$XDG_RUNTIME_DIR" "$XDG_CONFIG_HOME"' EXIT
trap 'exit 1' PIPE TERM INT HUP
for i in $(seq 100); do [ -S $XDG_RUNTIME_DIR/wayland-1 ] && break; sleep .05; done
export WAYLAND_DISPLAY=wayland-1 SCOOT_SOCKET=$XDG_RUNTIME_DIR/s
P=/nix/store
export GST_PLUGIN_SYSTEM_PATH_1_0=$GSTPLUG GST_REGISTRY=/tmp/blood-video-gst.reg
gst=$GSTBIN/bin
WAYLAND_DEBUG=1 timeout 20 $gst/gst-launch-1.0 ${PIPE:-videotestsrc num-buffers=1 ! imagefreeze num-buffers=240 ! video/x-raw,format=BGRx,width=640,height=480,framerate=30/1 ! waylandsink} > $XDG_RUNTIME_DIR/out 2>&1 & g=$!
colors() { magick $XDG_RUNTIME_DIR/shot.png -format %k info: 2> /dev/null || echo 0; }
shoot() { python3 -c 'import socket,json,base64,sys
s=socket.socket(socket.AF_UNIX); s.connect(sys.argv[1]); f=s.makefile("rw"); f.write(json.dumps({"type":"screenshot","cursor":False})+"\n"); f.flush(); r=json.loads(f.readline()); open(sys.argv[2],"wb").write(base64.b64decode(r.get("png") or r["data"]))' $SCOOT_SOCKET $XDG_RUNTIME_DIR/shot.png; }
# Its first frame takes a while on a busy machine.
for i in $(seq 6); do sleep 1; shoot || break; [ "$(colors)" -le 8 ] || break; done
kill -0 $g 2>/dev/null && echo "client alive" || { echo "the client is gone"; bad=1; }
magick $XDG_RUNTIME_DIR/shot.png -alpha off -depth 8 rgb:- | sha256sum
grep -aoE "zwp_linux_dmabuf_v1|zwp_linux_buffer_params_v1#[0-9]+\.[a-z_]+\([^)]*|create_buffer\([^)]*|wl_display#1.error.*" $XDG_RUNTIME_DIR/out | sed 's/#[0-9]*//' | sort | uniq -c | sort -rn | head -12
grep -a "ERROR\|WARN" $XDG_RUNTIME_DIR/out | head -5
[ "$(colors)" -gt 8 ] || { echo "the picture shows no video"; bad=1; }
grep -qa "zwp_linux_buffer_params_v1#[0-9]*\.create" $XDG_RUNTIME_DIR/out || { echo "no frame came as a dma-buf"; bad=1; }
[ -z "${SHOT:-}" ] || cp $XDG_RUNTIME_DIR/shot.png "$SHOT"
wait $g; code=$?; echo "client exit $code"; [ $code = 0 ] && [ $bad = 0 ]
