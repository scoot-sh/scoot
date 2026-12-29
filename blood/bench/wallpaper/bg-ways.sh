#!/bin/bash
# bg-ways.sh REPO TARGET [N] [SEED]: draws N random transitions, a few frames
# each, with the code of the Rust scootbg in REPO and with the Blood one, and
# compares every frame. REPO is what ../rust-now.sh OUT sources puts there, TARGET a folder for Rust's build.
REPO=$(realpath $1); export CARGO_TARGET_DIR=$2; N=${3:-300}; SEED=${4:-1}; here=$(cd $(dirname $0); pwd)
work=$(mktemp -d /tmp/blood-bg-ways.XXXXXX); trap 'rm -rf "$work"' EXIT; mkdir $work/src
deps="serde = \"1\"\nscoot-rt = { path = \"$REPO/crates/scoot-rt\" }"; grep -q 'scoot_color' $REPO/crates/scootbg/src/color.rs && deps="$deps\nscoot-color = { path = \"$REPO/crates/scoot-color\" }"
sed "s|^# DEPS|$deps|" $here/../probes/ways-rust/Cargo.toml > $work/Cargo.toml; cp -r $here/../probes/ways-rust/main.rs $REPO/crates/scootbg/src/{color.rs,transition.rs,transition} $work/src/; cp $REPO/Cargo.lock $work/
(cd $REPO && nix develop -c cargo build --offline --release --manifest-path $work/Cargo.toml 2>&1 | grep -E '^error|Finished' -A6)
(cd $here/../probes/ways && blood build --release -o $work/ways 2>&1 | grep -v '^ok')
awk -v n=$N -v s=$SEED 'BEGIN{srand(s); split("fade wipe grow bloom curtain dawn dusk",k," ");
  for(i=0;i<n;i++){ line=int(1+rand()*(i%5==0?900:200)) " " int(1+rand()*(i%5==0?600:150)) " " k[1+int(rand()*7)];
    line=line " " (rand()<.3?"-":(rand()<.5?int(rand()*8)*45:rand()*800-400)); line=line " " (rand()<.4?"-":rand() "," rand());
    line=line " " (rand()<.4?"-":(rand()<.3?0:int(rand()*120))); line=line " " (rand()<.5?"-":sprintf("#%06x",int(rand()*16777216))); line=line " " int(rand()*1e9);
    at=0; for(j=0;j<4;j++){ line=line " " at; at+=rand()*.5; if(at>1)at=1 } print line }}' > $work/in
least() { for _ in 1 2 3 4 5 6 7 8 9; do echo "time $k" | $1; done | sort -n | head -1; }
for k in fade wipe bloom curtain dawn; do echo "$k at 1920x1080: Rust $(least $CARGO_TARGET_DIR/release/ways), Blood $(least $work/ways)"; done
time $CARGO_TARGET_DIR/release/ways < $work/in > $work/rust
time $work/ways < $work/in > $work/blood
[ -n "$KEEP" ] && cp $work/in $work/rust $work/blood $KEEP/
[ -s $work/rust ] && [ -s $work/blood ] || { echo 'one of them drew nothing'; exit 1; }
paste -d'|' <(awk '{for(j=0;j<4;j++) print $0 " @" j}' $work/in) $work/rust $work/blood | awk -F'|' '{split($1,w," "); if($2==$3) same[w[3]]++; else { bad[w[3]]++; if(shown++<8) print } } END{for(k in same) print k, same[k] " frames same"; for(k in bad) { print k, bad[k] " frames differ"; some = 1 } exit some}'
