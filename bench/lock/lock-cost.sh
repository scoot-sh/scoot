#!/usr/bin/env bash
# lock-cost.sh PROGRAM [ROUNDS]: what a locked session costs. CPU is the
# kernel's own count in nanoseconds; memory is by kind, since the kernel lets
# no one read the PSS of a process that hides its memory. The checker's process
# is counted with the locker's.
cd "$(dirname "$0")"; . ../lock-session.sh
P=$1; pretended "$P"
all() { echo $L $(ps -o pid= --ppid $L); }
cpu() { local t=0 n; for p in $(all); do for f in /proc/$p/task/*/schedstat; do read -r n _ < $f; t=$((t + n)); done; done; echo $t; }
mem() { local t=0; for p in $(all); do t=$((t + $(awk -v k=$1: '$1 == k { print $2 }' /proc/$p/status))); done; echo $t; }
for ((r = 0; r < ${2:-5}; r++)); do
  session ${SCREEN_SIZE:-1920 1080} 1; lock $P; until_locked; sleep 1.5; a=$(cpu)
  for x in a b c d e f g h i j k l m n o p q r s t; do m key $x > /dev/null; sleep .02; done; sleep .6; b=$(cpu)
  anon=$(mem RssAnon) file=$(mem RssFile) shm=$(mem RssShmem)
  sleep 5; c=$(cpu)
  m key Escape > /dev/null; sleep .4; m type no > /dev/null; m key Return > /dev/null; sleep 1.2; d=$(cpu)
  echo "start_ms $((a / 100000))e-1 key_us $(((b - a) / 20000)) idle_us_per_s $(((c - b) / 5000)) wrong_ms $(((d - c) / 100000))e-1 anon_kb $anon file_kb $file shmem_kb $shm"
  close
done | sort
