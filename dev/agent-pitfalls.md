# Known pitfalls (hit in this repo; every implementer and reviewer checks these first)
1. Events discarded next to a reply: any "pump until reply X" loop must park every other event (calls, signals), never drop them.
2. Defaults that must follow an option: when a toggle chooses a value (e.g. the launcher daemon), every consumer's default follows it, NixOS menu defaults included.
3. Capabilities off in production but on in tests: a struct's `Default` vs the production constructor (pidfds). Test the production path.
4. Unix socket paths <= 107 bytes under CI's TMPDIR; use short scratch prefixes, and build a harness's socket paths with `scoot_rt::test_support::socket_path`, which fails at once past the limit.
5. Waits must fail fast on a dead child and name the daemon state in the failure message.
6. Idle wakeups: measure live (`voluntary_ctxt_switches` over 60 s) for anything with timers or sockets.
7. A red CI is a bug until `gh run view --log-failed` proves otherwise; never rerun-and-hope.
8. As root, permission bits don't bind: a permission-based test must probe that premise and skip, as `config::tests::an_unwritable_parent_is_a_loud_refusal` does.
9. cargo-mutants with `CARGO_TARGET_DIR` exported and `--jobs` above 1: its parallel copies share that one target dir and run each other's binaries, which reports false "missed" mutants. Unset it for cargo-mutants (`env -u CARGO_TARGET_DIR cargo mutants ...`).
Reviewers: start the CI watch the moment the PR head is known and review while CI runs; do not wait for green before reading the diff.
