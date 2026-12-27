# The client that scoot is on macOS, in Blood, held against the one in Rust: the same
# words, exit codes and bytes sent, for thousands of command lines and for a compositor
# that is stuck or gone (blood/bench/ctl). A `checks` entry of aarch64-darwin, where no CI
# job runs: `nix build .#checks.aarch64-darwin.scoot-client` on a Mac.
{
  runCommandCC,
  perl,
  python3,
  rust,
  blood,
}:

runCommandCC "scoot-client-check"
  {
    nativeBuildInputs = [
      perl
      python3
    ];
  }
  ''
    rust=${rust}/bin/scoot blood=${blood}/bin/scoot
    # What each says of what only Linux has, of itself and of a word it does not know.
    n=0
    while read -r words; do
      for p in rust blood; do
        code=0
        # shellcheck disable=SC2086 # Words.
        env -i HOME=$TMPDIR ${"$"}{!p} $words >$p.out 2>&1 </dev/null || code=$?
        echo "= $code" >>$p.out
      done
      echo "scoot $words: $(head -c 100 blood.out | head -1), $(tail -1 blood.out)"
      cmp rust.out blood.out
      n=$((n + 1))
    done <<'END'
    --version
    --help
    help config
    msg help --json
    look --help
    --headless
    --headless -- foot
    --nested
    --tty
    --headless --no-such-flag
    record
    record --output HEADLESS-1
    record --no-such-flag
    record --help
    --print-default-config
    --print-default-config --write
    --print-default-config --no-such-flag
    no-such-command
    msg version
    look list
    look current
    END
    [ $n -gt 20 ]
    # Nothing but what every macOS has.
    needs=$(otool -L "$blood" | sed 1d)
    echo "$needs"
    [ "$(echo "$needs" | grep -vc '/usr/lib/libSystem\.B\.dylib')" = 0 ] || { echo "it needs more than that"; exit 1; }
    # Nor larger than Rust's.
    [ $(wc -c <$blood) -le $(wc -c <$rust) ] || { echo "it is larger: $(wc -c <$blood) bytes and not $(wc -c <$rust)"; exit 1; }
    cp -r ${../blood/bench} bench
    perl bench/ctl/cli.pl --seed 1 --count 1000 "$rust" "$blood"
    python3 bench/ctl/stuck.py "$rust" "$blood"
    touch $out
  ''
