#!/usr/bin/env bash
# run.sh SPIKE [ROUNDS]: the Blood server and the Rust scoot --headless, turn about, with one foot at 1600x1000.
# Lines: metric server values. CPU is the server's own, from schedstat, in microseconds per commit of foot's.
set -u
SPIKE=$1 ROUNDS=${2:-5} RUST=~/bar-rust-target/release/scoot
export XDG_RUNTIME_DIR=$(mktemp -d /tmp/blood-compositor-bench.XXXX); R=$XDG_RUNTIME_DIR
export XDG_CONFIG_HOME=$R/cfg XDG_STATE_HOME=$R/state XDG_DATA_HOME=$R/data; mkdir -p $XDG_CONFIG_HOME/scoot $R/state $R/data
# Nothing around the window, so both draw the same picture.
printf '[layout]\ngap = 0\ncolumn_widths = [1.0]\ndefault_column_width = 0\n[appearance]\nfocus_ring_width = 0\n' > $R/plain.toml
cat > $R/start.pl <<'E'
# Time from exec until the socket takes a connection.
use Socket; use Time::HiRes qw(time sleep); my $sock = shift; my $t = time;
my $p = fork; if (!$p) { open STDIN, "<", $ENV{IN} if $ENV{IN}; open STDOUT, ">", "/dev/null"; open STDERR, ">", "/dev/null"; exec @ARGV }
while (1) { socket(my $s, AF_UNIX, SOCK_STREAM, 0); last if connect($s, sockaddr_un($sock)); die "never" if time - $t > 10; sleep 0.0002 }
printf "%.1f\n", (time - $t) * 1000; kill 'KILL', $p; waitpid $p, 0;
E
cat > $R/draw.pl <<'E'
# small: one character moves. full: every row is new. 50 times a second.
use Time::HiRes qw(time sleep); $| = 1; my ($how, $n) = @ARGV; my $t = time; print "\e[2J\e[?25l";
for my $i (1 .. $n) {
  if ($how eq "small") { printf "\e[10;%dH%s", 10 + $i % 40, chr(65 + $i % 26) }
  else { print "\e[H", join("\r\n", map { my $r = $_; join "", map { chr(33 + ($i * 7 + $r * 13 + $_ * 5) % 90) } 1 .. 170 } 1 .. 48) }
  my $d = $t + $i * 0.02 - time; sleep $d if $d > 0;
}
E
cpu() { cat /proc/$S/task/*/schedstat | awk '{s+=$1} END {print int(s/1000)}'; }
mem() { awk '/^(Rss|Pss|Pss_Anon|Private_Dirty):/{print $2}' /proc/$S/smaps_rollup | tr '\n' ' '; }
start() {
  rm -f $R/in $R/*.sock $R/wl* $R/wayland-*; mkfifo $R/in
  if [ $1 != rust ]; then [ $1 = pread ] && export SPIKE_PREAD=1 || unset SPIKE_PREAD; $SPIKE --socket wayland-1 < $R/in > $R/log 2>&1 & S=$!; else $RUST --headless --private-look --config $R/plain.toml --socket $R/ipc.sock < $R/in > $R/log 2>&1 & S=$!; fi
  exec 7> $R/in; sleep 1
}
stop() { kill $S; wait $S 2>/dev/null; exec 7>&-; }
echo "load $(cut -c1-20 /proc/loadavg)"
for r in $(seq 10); do
  rm -f $R/wayland-* $R/ipc.sock; echo "start_ms blood $(IN=$R/hold perl $R/start.pl $R/wayland-1 $SPIKE --socket wayland-1)"
  rm -f $R/wayland-* $R/ipc.sock; echo "start_ms rust $(perl $R/start.pl $R/wayland-1 $RUST --headless --private-look --config $R/plain.toml --socket $R/ipc.sock)"
done
for r in $(seq $ROUNDS); do for s in rust blood pread; do
  start $s; echo "empty_kb $s $(mem)"
  for how in small full; do
    WAYLAND_DISPLAY=wayland-1 WAYLAND_DEBUG=1 foot -o main.font=monospace:size=8 sh -c "sleep .7; perl $R/draw.pl $how 300; sleep 3" > /dev/null 2> $R/foot.log & F=$!
    sleep .6; a=$(cpu); n=$(grep -c 'commit()' $R/foot.log); sleep 6.6; b=$(cpu); m=$(grep -c 'commit()' $R/foot.log)
    echo "$how $s us_per_commit $(( (b-a)/(m-n) )) commits $((m-n))"
    [ $how = full ] && { echo "foot_kb $s $(mem)"; c=$(cpu); sleep 1.5; echo "idle_us $s $(( $(cpu)-c ))"
      [ $r = 1 ] && { [ $s != rust ] && { echo "shot /tmp/blood-compositor-$s.png" >&7; echo stats >&7; } || SCOOT_SOCKET=$R/ipc.sock $RUST msg screenshot --no-cursor --out /tmp/blood-compositor-rust.png; sleep .4; tail -2 $R/log; }; }
    kill $F 2>/dev/null; wait $F 2>/dev/null; sleep .3
  done; stop
done; done
echo "load $(cat /proc/loadavg)"; rm -rf $R
