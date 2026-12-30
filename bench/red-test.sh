#!/usr/bin/env bash
# red-test.sh [--list] [--quick] [--good] [--all] [NAME...]: whether the scripts here can end badly. Each that
# gives a verdict is run as red.txt says: with the good programs, which it must be content with; with
# one that starts, answers and does nothing (stand-in.py); with those on both sides; and with none at
# all. The last three must end with something else than 0 and say why. A script that is content with
# one of them would be content with any bug.
#   --list      only looks that every script is in red.txt and every line there has its script
#   --quick     leaves out the good programs. A script can then end badly for want of something else
#   --good      only the good programs, JOBS (3) scripts beside each other: whether Blood does as Rust
#               does wherever a script looks. wanted.txt has what differs on purpose. One that is not
#               content is run once more at the end, alone, and that is said: a busy machine is no fault
#   --all       also those that need more than programs (root, a card, nix), as red.txt says
# PROGRAMS: the folder of the good programs of Blood (good-programs.sh). RUST: those they are held
# against (rust-now.sh), which may be the same but for --good. OUT: a folder to work in. TURN: a command that waits for a place on a busy machine.
# TREE: the Rust sources (`rust-now.sh $RUST sources` puts them where they are looked for). LIMIT: seconds for one
# (180). SAID: a folder to keep what each said.
set -u; cd "$(dirname "$0")" || exit 2; HERE=$PWD
list= quick= rare= good= only=(); for a in "$@"; do case $a in --list) list=1 ;; --quick) quick=1 ;; --good) good=1 ;; --all) rare=1 ;; *) only+=("$a") ;; esac; done
bad=0
# A name that nothing answers to would leave out what was meant, and nobody would know.
for a in ${only[@]+"${only[@]}"}; do
  kind=$(sed -nE 's/^(verdict|needs) ([^ :]+).*/\1 \2/p' red.txt | awk -v a="$a" '$2 == a && kind != "verdict" { kind = $1 } END { print kind }')
  case $kind in verdict) ;; needs) [ -n "$rare" ] || { echo "$a needs more than programs: say --all"; bad=1; } ;; *) echo "red.txt has no verdict of $a"; bad=1 ;; esac
done
[ $bad = 0 ] || exit 2
if [ ${#only[@]} = 0 ] || [ -n "$list" ]; then
  listed=$(sed -nE 's/^(verdict|needs|counts|helps|apart) ([^ :]+).*/\2/p' red.txt | sort -u)
  for f in $(find . card/standin -maxdepth 2 -type f \( -name '*.sh' -o -name '*.py' -o -name '*.pl' -o -path './[a-z]*' ! -name '*.*' ! -path './*/*' \) | sed 's,^\./,,' | sort); do
    grep -qxF -- "$f" <<< "$listed" || { echo "red.txt says nothing of $f: does it give a verdict?"; bad=1; }
  done
  for f in $listed; do [ -e "$f" ] || { echo "red.txt names $f, which is not here"; bad=1; }; done
fi
[ -z "$list" ] || { [ $bad = 1 ] || echo "ok   red.txt knows every script"; exit $bad; }
[ -d "${PROGRAMS:-}" ] || { sed -n '2,/^set/s/^# \{0,1\}//p' "$0" >&2; exit 2; }
# Without it each would end badly, and look right here.
type -P python3 > /dev/null || { echo "no python3 on PATH: nothing was run"; exit 2; }
PROGRAMS=$(realpath "$PROGRAMS"); RUST=$(realpath "${RUST:-$PROGRAMS}"); OUT=${OUT:-$(mktemp -d)}
rm -rf "$OUT"/{well,idle,at}; mkdir -p "$OUT"/{well,idle}; OUT=$(realpath "$OUT")
# What they test may be a tool of this folder, or Blood itself.
for p in "$PROGRAMS"/* "$PWD"/{plants,leaves.py,stopped.py,growth.py,pretended.sh,shipped.py,outside-numbers.py,names.py,speed/github.py} "$PWD"/../src/{link,label}.sh "$(command -v blood)"; do [ ! -e "$p" ] || ln -s "$p" "$OUT/well/"; done
for p in "$OUT/well"/* "$RUST"/*; do p=$(basename "$p"); [ -e "$OUT/idle/$p" ] || install -m 755 stand-in.py "$OUT/idle/$p"; done
# Some start it with no PATH to find Python by.
for p in "$OUT/idle"/*; do [ -L "$p" ] || sed -i "1s,.*,#!$(type -P python3)," "$p"; done
# Those that play beside what is tested: nobody's own build is looked for.
export RUST PROGRAMS OUT HERE HOST=$RUST SCOOT=$RUST/scoot MSG=$RUST/scoot SCOOTBG=$RUST/scootbg BG=$RUST/scootbg BAR=$RUST/scootbar TELL=$PROGRAMS/scootctl; . ./fonts.sh; export FONT JET PANEL_FONT=$FONT LOOKS=${LOOKS:-$HERE/../looks} TREE=${TREE:-$RUST/sources}
PACKAGES=${BLOOD_PKG_CACHE:-${BLOOD_CACHE_DIR:-${XDG_CACHE_HOME:-$HOME/.cache}/blood}/v1/pkgs}
BARE=$(tr : '\n' <<< "$PATH" | while read -r p; do [ -x "$p/blood" ] || printf '%s:' "$p"; done); export BARE=${BARE%:}
ran=0
# one NAME HOW THESE THOSE COMMAND: runs it on these, held against those, and judges.
one() {
  local name=$1 how=$2 code=0 said; local own=$OUT/at/${2// /-}${good:+-$ran}; export IT=$3 OLD=$4 AT=$own/at
  # A file, as what waits for a place may read the $ in its words.
  rm -rf "$own"; mkdir -p "$AT"; printf '%s\n' "$5" > "$own/command"
  # In the foreground: whoever ends this group ends leaves.py too, and with it all the rest.
  # TURN is not for the scripts: this one waited for the place, and some would wait for another.
  # Some build a helper, three at once, and several blood disturb each other in one folder (../docs/TESTS.md).
  ${TURN:-} env -u TURN BLOOD_CACHE_DIR="$own/cache" BLOOD_PKG_CACHE="$PACKAGES" timeout --foreground -k 5 "${LIMIT:-180}" python3 "$HERE/leaves.py" bash "$own/command" > "$own/said" 2>&1 < /dev/null || code=$?
  # What it holds against them, or else its last word.
  said=$(grep -aE 'WRONG|BAD|FAILED|DIFFER|differs|DEAD|GONE|proves nothing|not run' "$own/said" | head -1); [ $code != 0 ] && [ -n "$said" ] || said=$(grep -av '^ *$' "$own/said" | tail -1)
  said=$(tr -d '\0' <<< "$said" | cut -c1-150)
  [ -z "${SAID:-}" ] || { mkdir -p "$SAID"; cp "$own/said" "$SAID/${name//[ \/]/_}-${how// /_}"; }
  [ -z "$good" ] || rm -rf "$own"
  case $how:$code in
    "the good programs:0") echo "ok   $name is content with $how: $said" ;;
    "the good programs:"*) echo "BAD  $name ends with $code for $how: $said"; return 1 ;;
    *:0) echo "BAD  $name is content with $how: $said"; return 1 ;;
    *:124 | *:137 | *:143) echo "BAD  $name never ends with $how: $said"; return 1 ;;
    *) [ -n "$said" ] || { echo "BAD  $name does not say what is wrong with $how"; return 1; }; echo "ok   $name, $how: ends with $code: $said" ;;
  esac
}
while IFS= read -r line; do
  case $line in verdict\ *) ;; needs\ *) [ -n "$rare" ] || continue ;; *) continue ;; esac
  line=${line#* }; name=${line%%:*} command=${line#*: }; script=${name%% *}
  [ ${#only[@]} = 0 ] || [[ " ${only[*]} " == *" $script "* ]] || continue
  ran=$((ran + 1))
  if [ -n "$good" ]; then
    while [ "$(jobs -rp | wc -l)" -ge "${JOBS:-3}" ]; do wait -n || :; done
    names[ran]=$name commands[ran]=$command; one "$name" "the good programs" "$OUT/well" "$RUST" "$command" > "$OUT/end$ran" &
    continue
  fi
  [ -n "$quick" ] || one "$name" "the good programs" "$OUT/well" "$RUST" "$command" || bad=1
  # These wait more than they work, and none looks at the time it takes.
  jobs=()
  bad_end() { one "$name" "$@" "$command" > "$OUT/end${#jobs[@]}" & jobs+=($!); }
  bad_end "one that does nothing" "$OUT/idle" "$RUST"
  # Two that do nothing look alike.
  [[ $command != *OLD* ]] || bad_end "nothing on both sides" "$OUT/idle" "$OUT/idle"
  bad_end "no program" "$OUT/none" "$RUST"
  for i in "${!jobs[@]}"; do wait "${jobs[$i]}" || bad=1; cat "$OUT/end$i"; done
done < red.txt
if [ -n "$good" ]; then
  wait; again=()
  for ((i = 1; i <= ran; i++)); do grep -a '^ok' "$OUT/end$i" || again+=("$i"); done
  for i in "${again[@]}"; do
    if one "${names[i]}" "the good programs" "$OUT/well" "$RUST" "${commands[i]}" > "$OUT/end"; then sed 's/^ok  /ok, the second time:/' "$OUT/end"; else cat "$OUT/end"; bad=1; fi
    sed 's/^/     the first time: /' "$OUT/end$i"
  done
fi
[ $ran -gt 0 ] || { echo "nothing was run"; bad=1; }
echo "$ran scripts, $([ $bad = 0 ] && if [ -n "$good" ]; then echo "all are content, ${#again[@]} of them the second time"; else echo "all can end badly"; fi || echo "BAD")"; exit $bad
