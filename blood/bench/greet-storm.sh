#!/usr/bin/env bash
# greet-storm.sh PROGRAM FIRST LAST: the scene `storm` of greet-scenes.sh once for
# each seed, six at a time. Says how each ended; ends with 1 if one crashed, fell silent
# or wrote a secret into a log.
P=$(realpath $1); D=${OUT:-/tmp/blood-greetui-storm}; rm -rf $D; mkdir -p $D; export P D HERE=$(cd "$(dirname "$0")" && pwd)
seq $2 $3 | xargs -P ${AT_ONCE:-6} -I{} bash -c 'SEED={} timeout 60 bash $HERE/greet-scenes.sh $P $D/{} storm > /dev/null 2>&1 || echo "seed {}: script $?"'
cd $D; grep -h "^up to\|^left\|^ended" */storm.txt | sort | uniq -c
echo "windows: $(grep -h ^windows */storm.txt | sort | uniq -c | tr '\n' ' ')"
secrets=$(grep -h '^secrets' */storm.txt | grep -vc ' 0$'); echo "secrets in logs: $secrets"; crashes=$(grep -l CRASHED */storm.txt | tr '\n' ' '); echo "crashes: $crashes"
# Each that came to its end says so in one of two ways.
ends=$(cat */storm.txt | grep -c "^up to\|^left"); [ "$ends" = $(($3 - $2 + 1)) ] || echo "only $ends of $(($3 - $2 + 1)) came to an end"
[ "$secrets" = 0 ] && [ -z "$crashes" ] && [ "$ends" = $(($3 - $2 + 1)) ]
