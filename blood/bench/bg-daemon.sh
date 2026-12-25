#!/bin/bash
# bg-daemon.sh SCOOT RUST BLOOD STEPS [WIDTH HEIGHT]: has each wallpaper
# program do the same steps on a headless scoot of its own with two outputs,
# and compares every answer, query and screenshot; Rust runs twice, as the
# control. A step is a line of words for scootbg, or:
#   @scale OUTPUT SCALE | @action WORDS.. | @restart [WORDS..] | @sleep SECS | @state | @run COMMAND..
# @state gives the lines by kind, as Rust writes them: Blood keeps the order of the
# wishes, so after a @restart a plain set that came after a workspace's own still
# covers it, which Rust forgets (RUST-BUGS.md, W8): that is no difference to mend.
# KEEP=DIR keeps what was compared there. COPIES=1 compares the files for the
# lock screen and the panels after every step too.
S=$1; RUST=$2; BLOOD=$3; STEPS=$4; W=${5:-640}; H=${6:-360}
export XDG_RUNTIME_DIR=$(mktemp -d /tmp/blood-bg-run.XXXXXX) XDG_CONFIG_HOME=$(mktemp -d /tmp/blood-bg-conf.XXXXXX)
export HOME=$XDG_CONFIG_HOME/home XDG_CACHE_HOME=$XDG_CONFIG_HOME/cache; mkdir -p $HOME $HOME/bin
cp $(dirname $0)/bg-curl $HOME/bin/curl; chmod +x $HOME/bin/curl; export PATH=$HOME/bin:$PATH
# Nothing here may reach the network, so it does not run with the real curl.
env curl --stands-in > /dev/null 2>&1; [ $? = 99 ] || { echo "the stand-in for curl does not run"; exit 1; }
DIR=${KEEP:-$(mktemp -d /tmp/blood-bg-out.XXXXXX)}; mkdir -p $DIR
$S --headless --outputs 2 --width $W --height $H --socket $XDG_RUNTIME_DIR/ipc.sock > $XDG_RUNTIME_DIR/scoot.log 2>&1 & SP=$!
sleep 1.5; export WAYLAND_DISPLAY=$(ls $XDG_RUNTIME_DIR | grep -E '^wayland-[0-9]+$' | head -1) SCOOT_SOCKET=$XDG_RUNTIME_DIR/ipc.sock
SOCK=$XDG_RUNTIME_DIR/scootbg-$WAYLAND_DISPLAY.sock
up() { $P daemon "$@" 2>> $T.log & DP=$!; for _ in $(seq 100); do [ -S $SOCK ] && break; sleep .02; done; }
one() {
  P=$2; T=$DIR/$1; rm -f $T.*; export XDG_STATE_HOME=$XDG_CONFIG_HOME/state-$1; rm -rf $XDG_STATE_HOME $XDG_CACHE_HOME; k=100; export CURL_LOG=$T.curl
  $S msg output-scale 1 1 > /dev/null; $S msg output-scale 2 1 > /dev/null; for o in 1 2; do $S msg action focus-workspace-index 1 --output $o > /dev/null 2>&1; done; sleep .2
  up
  while IFS= read -r line; do
    [ -z "$line" ] && continue; k=$((k+1)); echo "== $k: $line" >> $T.said
    eval "set -- $line"
    case $1 in
      @scale) $S msg output-scale $2 $3 > /dev/null; sleep .3 ;;
      @action) shift; $S msg action "$@" >> $T.said 2>&1; sleep .3 ;;
      @restart) shift; $P kill; wait $DP; echo "ended $?" >> $T.said; up "$@"; sleep .4 ;;
      @sleep) sleep $2 ;;
      @state) sleep .1; for r in "^scootbg-state|^profile|^fingerprint" ^all "^output " ^workspace; do cat $XDG_STATE_HOME/scootbg/* 2>&1 | grep -E "$r" >> $T.said; done; ls -l $XDG_STATE_HOME/scootbg | cut -c1-10 >> $T.said ;;
      @run) shift; "$@" >> $T.said 2>&1 ;;
      *) $P "$@" >> $T.said 2>&1; echo "exit $?" >> $T.said ;;
    esac
    $P query >> $T.said 2>&1
    # What the lock screen and the panels are given, once it is settled.
    [ -n "$COPIES" ] && { sleep .3; ls -l $XDG_RUNTIME_DIR | grep scootbg- | cut -d' ' -f1 >> $T.said; for d in lockscreen backdrop; do echo "$d:" >> $T.said; cat $XDG_RUNTIME_DIR/scootbg-$WAYLAND_DISPLAY.$d/index >> $T.said 2>&1; for f in $XDG_RUNTIME_DIR/scootbg-$WAYLAND_DISPLAY.$d/output-*; do [ -e $f ] || continue; echo "$(stat -c %a $f) $(basename $f) $(case $f in *.png) magick $f -depth 8 -format '%wx%h ' info:; magick $f -depth 8 rgb:- ;; *) cat $f ;; esac | md5sum)" >> $T.said; done; done; }
    for o in 1 2; do $S msg screenshot --no-cursor --output $o --out $T.$k-$o.png > /dev/null 2>> $T.said; done
  done < $STEPS
  $P kill; wait $DP; echo "ended $?" >> $T.said; [ -e $SOCK ] && echo "socket left" >> $T.said; sleep .2
}
one rust $RUST; one again $RUST; one blood $BLOOD
kill $SP; wait $SP 2>/dev/null
cd $DIR
for with in again blood; do
  n=0; bad=0
  for f in rust.*.png; do n=$((n+1)); d=$(magick $f $with.${f#rust.} -metric AE -compare -format '%[distortion]' info: 2>&1); [ "$d" = 0 ] || { bad=$((bad+1)); echo "$with: ${f#rust.}: $d pixels differ, most by $(magick $f $with.${f#rust.} -compose difference -composite -format '%[fx:round(maxima*255)]' info:)"; }; done
  for f in said log; do sed -E 's/"version":"[^"]*"/"version":"V"/' rust.$f > a; sed -E 's/"version":"[^"]*"/"version":"V"/' $with.$f > b; cmp -s a b && echo "$with: $f same ($(wc -l < a) lines)" || { echo "$with: $f differs"; diff a b | cut -c1-${WIDE:-420} | head -${LINES_SHOWN:-30}; }; done
  echo "$with: $n screenshots, $bad differ"
done
rm -rf $XDG_RUNTIME_DIR $XDG_CONFIG_HOME; [ -n "$KEEP" ] || rm -rf $DIR
