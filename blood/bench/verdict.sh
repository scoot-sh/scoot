# shellcheck shell=bash
# verdict.sh, sourced by scripts that hold Blood's programs against Rust's: what they saw becomes
# how they end. 0: the same. 1: Blood's says or shows something else. 75: nothing is proven.
# red-test.sh sees to it that each of them can end badly.

# Descriptors on their way are counted for all of one user's programs together: under the usual limit
# of 1024 a busy neighbor ends a client here ("Too many references: cannot splice").
ulimit -Sn 65536 2> /dev/null || true

# there PROGRAM...: two that cannot start look the same, and prove nothing.
there() { local p; for p in "$@"; do [ -f "$p" ] && [ -x "$p" ] || { echo "no program $p: not run" >&2; exit 9; }; done; }

# hand X Y: the pointer goes there as a hand moves it, in more than one step: a client that is only
# entered lights nothing yet. S: the scoot to tell.
hand() { "$S" msg pointer move $(($1 + 1)) "$2" > /dev/null; "$S" msg pointer move "$1" "$2"; }

# soon COMMAND...: waits until it succeeds, ten seconds at most. For what a program that does nothing
# never does.
soon() { local i; for i in $(seq 200); do "$@" && return; sleep .05; done; echo "never came: $*" >&2; exit 1; }

# gone PID: waits for a program that was told to end, and gives its status. One that does not is
# killed: a script that waits for good says nothing.
gone() {
  local i; for i in $(seq 60); do kill -0 "$1" 2> /dev/null || break; sleep .05; done
  ! kill -9 "$1" 2> /dev/null || echo "it did not end when it was told to"
  wait "$1"
}

# bars: before a long comparison, whether each of RUST and BLOOD puts a bar up at all: one that
# does nothing would take the script's whole time to say so. SP: the scoot to end with it.
bars() {
  local who b p i up
  for who in RUST BLOOD; do
    b=${!who} up=; "$b" daemon --font "$FONT" > /dev/null 2>&1 & p=$!
    for i in $(seq 60); do "$b" msg layout 2> /dev/null | grep -q '"modules"' && { up=1; break; }; sleep .05; done
    kill "$p" 2> /dev/null; gone "$p" 2> /dev/null
    [ -n "$up" ] || { kill "$SP"; [ $who = BLOOD ] && { echo "BAD: Blood's shows no bar"; exit 1; }; echo "Rust's shows no bar: proves nothing"; exit 75; }
  done
}

# same WHAT BLOOD RUST: two files of answers that must be alike; else, or when there is hardly
# anything in them, `bad` is 1. SHOW: how many lines of a difference.
same() {
  if ! cmp -s "$2" "$3"; then bad=1; echo "DIFFERENT: $1, $(diff -a "$2" "$3" | grep -c '^<') lines"; diff -a "$2" "$3" | cut -c1-400 | head -"${SHOW:-8}" || true
  elif [ "$(head -c 200000 "$3" | fold -b -w 16 | LC_ALL=C sort -u | wc -l)" -lt 2 ]; then bad=1; echo "NOTHING SAID: $1"
  else echo "same: $1 ($(wc -l < "$2") lines)"; fi
  return 0
}

# seen PICTURE...: that each was taken and none is like the one before it, for a script that
# shows one program alone.
seen() {
  local p n last= bad=0
  for p in "$@"; do
    n=$(magick "$p" -alpha off rgb:- 2> /dev/null | sha256sum); [ -s "$p" ] || { echo "no picture $p"; bad=1; }
    [ "$n" != "$last" ] || { echo "nothing changed before $p"; bad=1; }; last=$n
  done
  return $bad
}

# alike FOLDER PICTURES [BUT]: compares what the three runs left there, as rust-NAME, again-NAME and
# blood-NAME (or rust.NAME), or as NAME in rust/, again/ and blood/. Rust's second run says what a difference is
# worth. PICTURES: how many there are at least, or nothing was seen. BUT: names (a pattern of
# grep -E) that are shown and do not count. DIFF: how many lines of each difference. CUT: what sed
# takes out of texts first, such as numbers of processes. NEAR: by how many levels of 255 a pixel may differ; FEW: how many whole pixels all
# the differences of a picture may come to. Without a second run of Rust none is asked for.
# What wanted.txt lists for this script must differ, and just so.
VERDICT=$(dirname "$(realpath "${BASH_SOURCE[0]}")")
wanted() {
  local line on=
  while IFS= read -r line; do
    case $line in "${0##*/} "*) [[ $1 == ${line#* } ]] && on=1 || on= ;; [\<\>]*) [ -z "$on" ] || printf '%s\n' "$line" ;; *) on= ;; esac
  done < "$VERDICT/wanted.txt"
}
alike() (
  cd "$1" || exit 75
  if [ -d rust ]; then at=/; list() { (cd "$1" 2> /dev/null && find . -type f | sed 's,^\./,,'); }
  else at=-; [ -z "$(compgen -G 'rust.*')" ] || at=.; list() { find . -maxdepth 1 -type f -name "$1$at*" | sed "s,^\./$1$at,,"; }; fi
  [ -n "$(list again)" ] && twice=1 || twice=
  bad=0 torn=0 all=0 pictures=0 same=0 meant=0
  # Says how two files differ, and nothing when they do not.
  apart() {
    [ -e "$1" ] || { echo "only the other has it"; return; }
    [ -e "$2" ] || { echo "it is missing"; return; }
    cmp -s "$1" "$2" && return
    case $1 in
      *.png) local n; n=$(magick compare -metric AE "$1" "$2" null: 2>&1 | sed 's/ .*//'); [ "$n" = 0 ] || few "$n" || near "$1" "$2" || echo "$n pixels differ, $(magick "$1" "$2" -compose difference -composite -alpha off -format 'by up to %[fx:round(255*maxima)] in %@' info: 2>&1 | head -1)" ;;
      *) diff <(sed -E "${CUT:-}" "$1") <(sed -E "${CUT:-}" "$2") | cut -c1-300 | head -"${DIFF:-14}" ;;
    esac
  }
  few() { [ -n "${FEW:-}" ] && awk -v n="$1" -v few="$FEW" 'BEGIN { exit !(n ~ /^[0-9.e+-]+$/ && n + 0 <= few) }'; }
  near() { [ -n "${NEAR:-}" ] && [ "$(magick "$1" "$2" -compose difference -composite -alpha off -format "%[fx:round(255*maxima)<=$NEAR]" info: 2> /dev/null)" = 1 ]; }
  while read -r name; do
    all=$((all + 1)); case $name in *.png) pictures=$((pictures + 1)) ;; esac
    a=$([ -z "$twice" ] || apart "rust$at$name" "again$at$name") b=$(apart "rust$at$name" "blood$at$name")
    [ -z "$a" ] || { torn=$((torn + 1)); echo "again: $name: $a"; }
    want=$(wanted "$name")
    if [ -n "$want" ]; then
      [ "$want" != "$(diff <(sed -E "${CUT:-}" "rust$at$name") <(sed -E "${CUT:-}" "blood$at$name") | grep -a '^[<>]')" ] || { meant=$((meant + 1)); continue; }
      bad=$((bad + 1)); echo "blood: $name: not the difference that wanted.txt lists: ${b:-none}"; continue
    fi
    [ -n "$b" ] || { same=$((same + 1)); continue; }
    echo "blood: $name: $b"
    [ -n "$a" ] || { [ -n "${3:-}" ] && grep -qE -- "$3" <<< "$name"; } || bad=$((bad + 1))
  done < <({ list rust; list blood; } | sort -u)
  echo "$all things compared, $pictures of them pictures: $same the same, $([ $meant = 0 ] || echo "$meant differ as wanted, ")$bad of Blood's differ, in $torn Rust differs from itself"
  # A session that never came up, or keys that nobody got, look the same in all three.
  kinds=$(find . -path "./rust$at*.png" -exec sha256sum {} + | cut -d' ' -f1 | sort -u | wc -l)
  [ "$bad" = 0 ] || exit 1
  [ "$all" -gt 0 ] || { echo "nothing was left to compare: proves nothing"; exit 75; }
  [ -n "$(find . -path "./rust$at*" -type f -size +0 | head -1)" ] || { echo "all that was left is empty: proves nothing"; exit 75; }
  [ "$pictures" -ge "$2" ] || { echo "$pictures pictures, not $2: proves nothing"; exit 75; }
  [ "$pictures" -lt 2 ] || [ "$kinds" -gt 1 ] || { echo "all pictures are one and the same: proves nothing"; exit 75; }
  [ "$torn" -lt "$(((all + 1) / 2))" ] || { echo "Rust differs from itself in $torn of $all: proves nothing"; exit 75; }
)
