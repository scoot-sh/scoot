# scootnotify in Blood

`blood/scootnotify` is the notification daemon and its command line, without
anything on screen yet. The Rust one stays until the cards and the center are
here too.

## What is there

| Files | What they do |
|---|---|
| `arrival`, `note`, `picture`, `markup` | a Notify call read within limits: hints, inline images, markup |
| `desk`, `ids`, `rules` | what is on screen and in the history, and every rule about it |
| `quiet`, `hours`, `config` | do-not-disturb, quiet hours, `notify.toml` |
| `service`, `introspect`, `origin` | the bus side: calls, answers, signals, which window sent it |
| `request`, `say`, `words`, `client` | the control socket's lines and `scootnotify msg` |
| `feed` | the count for the bar's bell |
| `daemon`, `main`, `refused` | the only files that do I/O of their own |
| `rows`, `stack`, `tether`, `ages`, `letters` | where everything in the popup stack is; no surface, no pixels |

The history is in memory, as in Rust. Only the file that sets ids aside is on disk.

## Proven

- **Every order.** `order_tests` walks notify, replace, close, expire, action,
  do-not-disturb and a sender that dies, in every order of five steps: nothing
  is lost, closed twice or closed for the wrong reason. `service_tests` holds
  1,500 random conversations of 50 steps as the bus sees them. `feed_tests`
  walks what a bar can do in six steps.
- **Same as Rust from outside.** `bench/notify.sh RUST BLOOD` runs eleven scenes
  (calls, rules, times, random calls, broken markup, 1749 single settings, the
  command line) on a private bus with a stand-in for bar and compositor. Rust
  against itself: 71 of 74 files the same, the rest is timing. Blood against
  Rust: 65 of 74. The nine are listed below.
- **Same places as Rust.** `bench/notify-shapes.sh` lays out random stacks with
  both, down to each row of text: 26,000 of 26,000 the same, in one font.
- **Damage.** Requests and Notify bodies, 20,000 spoiled ones each; any markup
  and any config bytes.
- **Planted bugs.** `bench/notify-bugs.pl` plants 37. The tests caught 27 of the
  first 30; with tests added for the other three, all 37 are caught.
- A turn with nothing new, a list and a history take no memory
  (`@budget(max_heap_allocs: 0)`). A new notification does.

How Blood differs from Rust in those nine files:

1. When a new card pushes out an old one, the answer comes before the old one's
   NotificationClosed; in Rust after it (3 files, same messages).
2. Config errors are one line that names the key, not a TOML excerpt (3 files).
3. "no one listens there" for a missing session bus (1 file).
4. When the bar was first reached: timing, Rust against itself differs too (2 files).

The script leaves out what a daemon without cards does not say: scoot's
`outputs` queries, layout answers and notes about the look.

## Measured

VM with 6 cores, shared and busy (load in brackets). Two runs each for the first
half (`bench/notify-cost.sh`), one session for the second (`bench/notify-build.sh`).

| | Rust | Blood |
|---|---|---|
| memory at rest (PSS) | 2.0 MB | 1.1 MB |
| after 400 notifications | 2.5 MB | 1.4 MB |
| CPU for one notification | 368, 407 us | 299, 312 us |
| CPU for `msg list` in the daemon | 271, 252 us | 242, 241 us |
| CPU to start | 4.3, 2.0 ms | 3.5, 1.6 ms |
| wakeups at rest | 0 | 0 |
| binary | 2.36 MB | 1.18 MB |
| clean release build | 107 s, 192 s CPU (8) | 73 s, 62 s CPU (27) |
| release build after an edit | 133 to 148 s, 98 to 103 s CPU (31) | 10 to 14 s, 7 s CPU (27) |
| tests, first run | not measured | 44 s, 29 s CPU |
| tests after an edit | not measured | 15 to 16 s, 10 s CPU |

The Rust daemon ran without a compositor, so it drew nothing either. But its
binary and its builds hold the cards and the center, which Blood does not have:
the build and size rows will move. The Rust tests were not built: the VM's disk
was nearly full.

## What Blood made better

- The desk is one value: events in, decisions out, so every order can be walked.
- The feed's model found a real one of mine: a bar lost between two answers was
  never told the count again.
- A sender whose process is not known yet holds up only itself. Rust stops the
  whole daemon for up to 100 ms.
- A card's parts are placed from its own corner, so moving it is one assignment.
- A row says which bytes it shows; no text is copied to break it.
- Do-not-disturb that is on at the start is told to the bar.

## Missing

- **All drawing**, motion, the pointer, and the **center**, its layout included.
  Cards are kept, told and listed, never seen; the daemon says so at start.
- `msg stack` and `msg center` have no places to tell.
- The look layer (`look/notify.toml`) is not read, so `--check` and `reload` say
  nothing about it. Its keys in `notify.toml` are checked.
- One font: bold and italic letters are measured as plain ones.
- Pausing while the user is away: the desk can, nothing tells it yet.
- A subscriber that reads too slowly is dropped without the `dropped` line; 12
  control connections at once, not 16.

## Found in the Rust daemon

Reproduced with the Rust layout (3 seen in the comparison):

1. Four wide buttons on a card without any text run under its close button.
2. A word that just fits goes to the next row if a space follows it.
3. A tab in a button's label is left out when measured but not when cut.

1 and 2 are the same in Blood, to keep the pixels; 3 is not. Read in the code, not reproduced:

4. Do-not-disturb on at start, by the hours, is not told to the bar.
5. Restoring an open entry makes room before it takes the entry out, so a live id
   can be told closed with reason 4.
6. Notifications held by do-not-disturb are never limited in rate.
7. Another program that gives the same app name can replace or close a card.
8. An open entry replaced by one that is hidden or not kept goes without a
   NotificationClosed.
9. Cards that expire at once close in the arbitrary order of a hash map.
10. The idle pause does not cover cards that first show while idle.
11. A restored body that was already plain is read as markup again.
12. The help says `msg subscribe` prints the `subscribed` reply; it does not.
