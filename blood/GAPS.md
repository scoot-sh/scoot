# What the Rust scoot does and Blood's does not

Read on 2026-12-24 in the code, not in the other files here. Nothing was built or run.

**How it was checked.** Config keys and command lines were taken from `site/config-keys/`
and `site/cli-help/`, which Rust tests hold to the programs. Each name was then looked for in
Blood's source, tests left out, here and in the five worktrees beside this one. So a row says
that the code is not there. That a thing is *not* listed says only that its name was found, not
that it behaves the same. Rows marked **(from notes)** rest on a worktree's own notes.

**Where** says who has it: everything the worktrees had is merged, so **nobody**.
**Size**: S is under a day of an agent's hours, M a few days, L more.
Rust places are under `crates/`, Blood's under `blood/`.

## In short

| | In worktrees | Nobody has it |
|---|---|---|
| Compositor | 0 | 5 |
| Bar | 0 | 2 |
| Launcher, notifications, lock, login, `scoot look` | 0 | 0 |
| Packaging and checks | 0 | 2 |
| **Together (9 rows)** | **0** | **9** |

Nothing is missing by name in: IPC requests, events and actions (all are there), the default key
bindings (the same list), `scoot msg`, `scootbg`'s commands, `scoot-look`, the portal,
the config keys of the launcher, notifications, lock and looks, and the D-Bus names used.

## The compositor (`scoot`)

| # | What is missing | Rust | Blood place | Where | Size | What waits for it |
|---|---|---|---|---|---|---|
| C10 | With two outputs and `--renderer gpu` the CPU draws (from notes) | `scoot/src/compositor/render.rs` | `scoot/glass.blood` | nobody | M | C6 |
| C12 | **`scoot record`** | `scoot/src/cli.rs:863`, `scoot/src/record.rs` | `scoot/main.blood:32` | nobody | M | promo clips, agents |
| C16 | Night light and mode setting by atomic commits, which Apple's display driver needs | `scoot/src/compositor/tty/ctm.rs:59` | `scoot/drm.blood` | nobody | M | after C3, needs hardware |
| C17 | `--nested`: touchpad gestures from the host | `scoot/src/compositor/nested.rs:577` | `scoot/nested.blood` | nobody | S | after C3 |
| C18 | `--nested`: GPU frames handed to the host as dma-bufs | `scoot/src/compositor/nested.rs:713` | `scoot/nested.blood` | nobody | M | after C4 |

Remote control (C7) is done: `VINPUT.md`.

Not gaps, though older notes say so: moving windows by their own frame (`scoot/window.blood:201`),
`--private-look`, 64 control connections and lines of 1 MiB (`scoot/desk.blood:36`). Neither
version has touch, plans from `wlr-output-management`, or captures of one window.

## The bar (`scootbar`)

| # | What is missing | Rust | Blood place | Where | Size | What waits for it |
|---|---|---|---|---|---|---|
| B9 | **Settings on the command line**: 15 flags of `daemon` (`--left`, `--center`, `--right`, `--outputs`, `--layer`, `--edge`, `--exclusive`, `--height`, `--margin`, colors, `--font-size`, `--padding`, `--spacing`, `--clock-format`) | `scootbar/src/cli.rs:977` | `scootbar/main.blood:66` | nobody | S | shape 4 |
| B10 | `help daemon`, `help msg`, `--help --json` | `scootbar/src/help.rs:19` | `scootbar/main.blood:40` | nobody | S | with B9 |

## The other programs

Nothing is missing by name: looks, the gallery and the last `scoot look` commands are in `WEAR.md`.

Done since, in `APPS2.md`: A5 to A9 and shapes 5, 9 and 13 (but for `scootctl`). A9 was wrong: `scootbg` did
end cleanly on all three; what it did wrong was to end on one it was started to ignore.

Tried with the real PAM, greetd, logind and systemd in one test machine (`PACKAGE.md`). Never tried
with the real thing (from notes): Orca, xdg-desktop-portal, any real GPU driver. Rust's debugging variables (`SCOOTBG_DEBUG_*` and the like) are left out on purpose.

## Packaging and checks

Nix packages, the switch in the modules, the version and the CI job are there: `PACKAGE.md`.
Rust itself has no shell completions and no man pages.

| # | What is missing | Rust | Blood place | Size | What waits for it |
|---|---|---|---|---|---|
| P5 | Debian, Fedora and Arch packages. A build must happen on the oldest system it is for: Nix's asks for glibc 2.38 | `packaging/deb/build-deb.sh`, `packaging/rpm/scoot.spec`, `packaging/arch/` | same | M | everyone without Nix |
| P7 | x86-64 was evaluated, never built or run, and the login test (`nix/blood-vm-test.nix`) runs by hand, in no CI job | `.github/workflows/ci.yml` (`greeter_vm`) | same | S | a machine with KVM |

## Crates

| Crate | In Blood |
|---|---|
| `scoot` | partly: the C rows |
| `scoot-core` | ported (`scoot-core`) |
| `scoot-ipc` | ported (`scoot-ipc`) |
| `scootctl` | ported (`scootctl`) |
| `scoot-look` | ported (`scoot-look`) |
| `scoot-dbus` | ported (`scoot-dbus`) |
| `scoot-globalshortcuts-portal` | ported (`scoot-portal`) |
| `scoot-rt` | ported as far as used: `scootkit.ease`, `scoot-zone` |
| `scoot-xdg` | ported (`scootkit.entry`) |
| `scootbar` | partly: the B rows |
| `scootbg` | ported |
| `scootbg-mem` | not needed as a package |
| `scootlaunch` | ported |
| `scootlock` | ported |
| `scootnotify` | ported |
| `scootgreet` | ported |
| `scootui` | ported |
| `scoot-version` | ported (`label.sh`, `scootkit/version.blood`) |

## Still shaped like Rust

Against the guide of Blood 0.0.22. By what it would save, most first. 5, 6, 9 and 13 are done; of 13 the
16 files of `scootctl` are left, where 50 of 229 `needs` name the whole `Host`.

| # | Place | What | Better |
|---|---|---|---|
| 2 | `scoot-ipc/request_json.blood:47`, `scoot-ipc/request_json.blood:128`, `scoot-ipc/response_json.blood:49`, `scoot-ipc/event_json.blood:5`, `scoot-ipc/action_json.blood:58` | Every message is written by hand twice, out and in: 1,581 lines, one reader of 216. Which fields must be there is a string of marks (`"!!~"`) beside the names | One table of fields for each message that both ways walk. Try `@derive(std.Json)` on the plain records first; whether it can give Rust's tags and refusals was not tried |
| 3 | `scoot/request.blood:25` | One function of 352 lines sends every request on, and 318 places in 43 files take the whole `World` to change | A function for each protocol, and parts that own their state, as `guard` and `motion` do. Then a model needs only its part |
| 4 | `scoot/args.blood:26`, `scootbar/main.blood:52`, `scootlock/cli.blood:55`, `scootnotify/words.blood:22`, `scoot-greet/cli.blood:109`, `scootbg/cli.blood:39` | Each program reads its flags by hand and holds its help as text beside that. `cli.Command` is used nowhere | `@derive(cli.Command)` where wording is free, else one shared table like `scootlaunch/args.blood:36`. Gives B9 and B10. `scoot` has such a table (`scoot/help.blood`) |
| 7 | `scootctl/look.blood:11`, `scootctl/looks/ask.blood:16` | `scoot look`'s words are checked in one place and read again in another, with a second list of flags that take a value | Reading returns an enum with what each command needs, as `scootctl/request.blood` does |
| 8 | `scootctl/request_docs.blood:6`, `scootctl/action_docs.blood:6`, `scootctl/grammar_text.blood:1` | The 25 requests and 37 actions are listed again for help, and a third time as grammar; tests hold them together | Let the table of 2 carry the help line and the example |
| 11 | `scootbar/pulse.blood:43` | `want_level`, `send_level`, `level_of` and the same three for mute: wishes that contradict each other can be written down. The Rust bar has a known bug at this very place | `enum Wish { None, Waiting { device, value }, Sent { device, value } }`, one for each |
| 12 | `scoot/window.blood:4` | `mode` is 0, 1 or 2 by a comment; `fullscreen`, `maximized` and `floating` stand side by side with `visible`, `decided` and `owed` | An enum for who draws the frame; ask the layout for the rest, which has it |
| 14 | `bench/compositor-plant.sh` and the lists beside it | Planted bugs are patches in text files, 1,366 lines of them in six, tried by hand with a rebuild each. `verify.breaks` is used nowhere | For the cores with a model, mutants inside the tests, with `assert_caught()`. Keep patches for the rest |
| 15 | `scootbar/module.blood:27`, `scootbar/module.blood:89` | A new module is named in five lists here, and the number 45 is written out six times | One `const` table of name, actions and row, and `COUNT` from it |

`fixed_gamma` (`scoot/state.blood:266`), a flag from the rim to the core, is gone in `seat`
already, and there is one reader of looks.
