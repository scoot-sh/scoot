# Bar design generator: evidence

The raw runs behind the PR that adds the lab's bar-design spec, generator
and agent tools (`lab/src/bar/`). Cloud container, 4 CPUs, no dev VM: the
change is TypeScript in the lab only, no compositor or scootbar code.

## The goldens against the real binary (`check.log`)

`scootbar` built from this branch's Rust (unchanged from #1039's head
`277aa97`) into a warm target dir, then `daemon --check` on each golden
bar.toml, plus a bad file to show the check refuses:

```sh
CARGO_TARGET_DIR=/tmp/wt-bar-shape-target devenv shell -- cargo build -p scootbar
for f in lab/tests/fixtures/bar-generator/*.toml /tmp/bad.toml; do
  /tmp/wt-bar-shape-target/debug/scootbar daemon --check --config $f; echo "exit=$?"
done
```

Every golden prints `ok`, exit 0; `bad.toml` (`shape = "round"`) exits 1.
The module notes in the log (no bus, no battery) are the container's, not
the file's. The same check runs in `lab/tests/bar-generator.test.ts` when
`SCOOTBAR` names the binary.

## Screenshots (`screenshots/`)

Headless Chromium on the lab (`npx vite --port 5287`), native fidelity,
each look applied fresh, then `lab.generateBar({ seed, mood, look })` with
the golden's look judging the chips (so both looks show the same design):

```sh
cd lab && npx vite --port 5287 --strictPort &
NODE_PATH=/opt/node-tools/node_modules node ../dev/benches/scootbar/bar-generator/shots.cjs http://localhost:5287/ ../dev/benches/scootbar/bar-generator/screenshots
python3 ../dev/benches/scootbar/bar-generator/sheet.py ../dev/benches/scootbar/bar-generator/screenshots
```

`shots.log` has each shot's shape, chrome, margin, radius, pill and score.
The shots are 1940x1090, about 1% over the 1920x1080 output (the scale
correction in `shots.cjs` did not remove it; not chased).
`bars-contact-sheet.png` is the top 62 rows of all ten shots (seeds 1-5,
afterglow and linen); the full desktops of seeds 2 and 4 were dropped to
keep the directory small (rerun the script for them).
