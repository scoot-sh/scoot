# Known pitfalls (hit in this repo; every implementer and reviewer checks these first)
1. Events discarded next to a reply: any "pump until reply X" loop must park every other event (calls, signals), never drop them.
2. Defaults that must follow an option: when a toggle chooses a value (e.g. the launcher daemon), every consumer's default follows it, NixOS menu defaults included.
3. Capabilities off in production but on in tests: what a test sets by hand vs what `main` sets (pidfds). Test the production path.
4. Unix socket paths <= 107 bytes under CI's TMPDIR; use short scratch prefixes; the dev shells set `TMPDIR=/tmp`.
5. Waits must fail fast on a dead child and name the daemon state in the failure message.
6. Idle wakeups: measure live (`voluntary_ctxt_switches` over 60 s) for anything with timers or sockets.
7. A red CI is a bug until `gh run view --log-failed` proves otherwise; never rerun-and-hope.
8. As root, permission bits don't bind: a permission-based test must probe that premise and skip.
9. Two checkouts or programs built in one store drive each other out, and a build from an old store can hold old code: what you report comes from nothing (`scripts/blood-fresh`, `blood/README.md`).
Reviewers: start the CI watch the moment the PR head is known and review while CI runs; do not wait for green before reading the diff.
