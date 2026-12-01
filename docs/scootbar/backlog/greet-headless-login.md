---
title: "A headless greetd login for agents and VM tests (`scootgreet login`), no UI"
status: "open"
area: "scootbar"
priority: "low"
blocked: null
milestone: "M7"
---

# A headless greetd login (`scootgreet login`)

Filed 2026-10-12 from the #579 re-review. Serves **computer use**. It is a candidate early
ticket: anything running as the greeter user with `GREETD_SOCK` can drive greetd, so an agent
or VM test logging in does not need the graphical greeter. Today this is done with an ad-hoc
script.

## What to do

Create `crates/scootgreet`, with its CI classify output and job and a CLAUDE.md scope entry.
For now it holds only:

- **the frame codec**: a native-endian u32 plus JSON, capped at 64 KiB;
- **the pure conversation state machine** with the
  [cancel discipline](../../../dev/design/scootgreet.md#the-greetd-client): `cancel_session` before every
  `create_session`, after every error, and on reconnect, because greetd 0.10.3 keeps a failed
  or abandoned session;
- **`scootgreet login --user U [--session NAME]`**, which answers every prompt from stdin or
  `--answers-fd`, never from argv;
- **a fake greetd that models greetd's retained session state**, checked against the real one.

There is no Wayland, no drawing and no keyboard. `greet-greetd-client` adds the supervisor and
the screen on top of this crate.

## Acceptance

On a real greetd 0.10.3 on the dev VM:

- a login into a scoot session;
- a wrong answer and then the right one in the same run;
- an OTP second prompt.

Also: a fuzz target on frames, and a test that no answer appears in `/proc/PID/cmdline`.

The dev-VM half moved to [`greet-nixos`](greet-nixos.md)'s acceptance: no VM was reachable when
this ticket was implemented (PR #1043), which verified on a real greetd 0.10.3 in a container instead.

## Evidence the review needs

- The standard set re-run by the reviewer: `cargo nextest run -p scootgreet`, clippy, fmt and
  the fuzz target.
- The real-greetd transcripts (journal lines, no secrets), with the SHA.

## Not in this ticket

The graphical greeter, the supervisor, the locked page.

## Status (2026-12-01, end of session)

**Done, waiting only on CI:** [PR #1043](https://github.com/scoot-sh/scoot/pull/1043), branch
`claude/scootgreet-login-greeter-5ba977-login`, head `3c78e62c`. It creates `crates/scootgreet`:
the frame codec, the conversation with the cancel discipline and a uniform backoff,
`scootgreet login`, a fake greetd, fuzz targets, the CI job and the site docs. Three rounds of
`scoot-reviewer` and three security passes ended clean, with live runs on a real greetd 0.10.3
and pam_faillock. Both verdicts are posted on the PR. CI was still running at the deadline (24 green, 3 running, none failed at 05:34 UTC).

**Next:** when CI on `3c78e62c` is green, check that it still merges cleanly into main, merge
it, and resolve this entry. If CI fails, fix the failure and re-run the review gate on the
change. Still unverified: the tty seat on the NixOS dev VM (moved into `greet-nixos`).
Follow-up: [greet-unsafe-gate-compiler](greet-unsafe-gate-compiler.md).
