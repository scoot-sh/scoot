#!/usr/bin/env bash
# notify-shows.sh RUST BLOOD DIR [SCALE...]: what each notification daemon shows and says in the
# scenes of notify-look, -center, -hands and -around.sh, Rust's twice, compared.
# WHICH: only some of them, such as "look hands".
R=$(realpath "$1") B=$(realpath "$2") D=$(realpath -m "$3"); shift 3
cd "$(dirname "$(realpath "$0")")" || exit 2; . ../verdict.sh; there "$R" "$B"; bad=0
for which in ${WHICH:-look center hands around}; do for scale in "${@:-1}"; do
  E=$D/$which-$scale W=; rm -rf "$E"; mkdir -p "$E"
  for one in rust:$R again:$R blood:$B; do timeout 150 bash ./notify-$which.sh "$E/${one%%:*}" "${one#*:}" "$scale" > "$E.${one%%:*}" 2>&1 & W="$W $!"; done; wait $W
  echo "== $which at $scale"; alike "$E" "$([ $which = hands ] && echo 1 || echo 5)" '^log$' || { code=$?; tail -n 3 "$E".{rust,blood}; [ $bad = 1 ] || bad=$code; }
done; done
exit $bad
