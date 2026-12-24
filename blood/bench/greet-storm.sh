#!/usr/bin/env bash
# greet-storm.sh PROGRAM FIRST LAST: the scene `storm` of greet-scenes.sh once for
# each seed, six at a time. Says how each ended; none may crash or fall silent.
P=$(realpath $1); D=${OUT:-/tmp/blood-greetui-storm}; rm -rf $D; mkdir -p $D; export P D HERE=$(cd "$(dirname "$0")" && pwd)
seq $2 $3 | xargs -P ${AT_ONCE:-6} -I{} bash -c 'SEED={} timeout 60 bash $HERE/greet-scenes.sh $P $D/{} storm > /dev/null 2>&1 || echo "seed {}: script $?"'
cd $D; grep -h "^up to\|^left\|^ended" */storm.txt | sort | uniq -c
echo "windows: $(grep -h ^windows */storm.txt | sort | uniq -c | tr '\n' ' ')"
echo "secrets in logs: $(grep -h '^secrets' */storm.txt | grep -vc ' 0$')"; echo "crashes: $(grep -l CRASHED */storm.txt | tr '\n' ' ')"
