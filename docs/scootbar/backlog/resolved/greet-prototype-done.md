---
title: "scootgreet go/no-go prototype, out of the workspace: real greetd, the cancel discipline, typing"
status: "resolved"
area: "resolved"
priority: null
blocked: null
milestone: "M7"
resolved: "2026-12-01"
---

# scootgreet prototype: the go/no-go gate

Filed 2026-10-12 in the #579 fix round. The gate moved out of `greet-ui` to run before any
extraction, and it tests what can actually fail. Serves **daily-drive**.

## What to do

A throwaway binary **outside the workspace**, `#[path]`-including scootbar's drawing and text
sources and the keyboard spike's pick. It runs a full-screen password prompt under cage and
the [greetd client](../../../dev/design/scootgreet.md#the-greetd-client) with the cancel discipline:

- `cancel_session` before every `create_session`;
- `cancel_session` after every error;
- `cancel_session` on reconnect.

Plus the supervisor's fallback to agreety.

## Acceptance

Against a **real greetd 0.10.3** on the dev VM:

- a wrong password, then the right one, in the same greeter, logs in (greetd keeps a failed
  session until cancelled: `server.rs:73`, `session/interface.rs:159-165`, `context.rs:185-186`);
- the prototype SIGKILLed with a secret prompt pending lands on a working agreety login;
- the PAM matrix: password, expired-password change, an OTP second prompt, info-only;
- every layout the keyboard spike passes, typed into the password field, Compose included;
- RSS and first frame against `greet-baseline`'s ReGreet numbers;
- **a weight case that is still real**: `greet-baseline`'s marginal closure over the installed
  desktop profile is at least about 300 MiB, or the scoot-iso image is still over its size cap
  with ReGreet on it. Otherwise this is a no, whatever the other rows say.

A "do not build" criterion from the design ends the epic.

## Verdict (2026-12-01): no on the written criteria, go by maintainer direction

Recorded for review; not yet resolved. The verdict has two parts:

- **(a) On the written criteria, no.** The weight case fails: 11.3 MiB marginal over the
  installed profile, 30.6 MiB net for the whole system. The ticket makes that a no whatever the
  other rows say, and the design's third "do not build" criterion holds too. The evidence is
  below, unchanged.
- **(b) Go, by maintainer direction.** On 2026-12-01 the maintainer directed that the scootgreet
  epic be built through `greet-default-flip`. The gate resolves as go on that direction, not on
  weight. The case now rests on:
  - **RSS.** ReGreet uses 488–537 MiB on a GPU-less NixOS box with Mesa installed (164–178 MiB
    with `GDK_DISABLE=gl,vulkan`; [greet-baseline](greet-baseline.md#results-2026-12-01)).
    `greet-ui` measures scootgreet's RSS and first frame and records them against those rows.
  - **The look.** "The default is the product": the login screen drawn in the session's look.
  - **Localization.** ReGreet's labels are hard-coded English, so a message catalog in
    scootgreet is a gain, not parity.
  - **Headless login** for computer use (`greet-headless-login`).

Part (a) in detail:

- **Marginal closure:** 11.3 MiB over the installed desktop profile (the `regreet` package
  alone), and 37.6 MiB gross (30.6 MiB net) for the whole system
  ([greet-baseline](greet-baseline.md#results-2026-12-01)). The bar is about 300 MiB. GTK4,
  GStreamer, librsvg and the rest of ReGreet's stack are already in the profile.
- **scoot-iso:** the online ISO is over GitHub's 2 GiB cap (2,729,345,024 bytes x86_64), but
  its CI asserts that the installed target's closure, which is where ReGreet is, is not on it
  ([online-iso-default](../../backlog/resolved/online-iso-default-done.md)). The offline ISO
  carries it and has no cap, since it is built locally. Even if ReGreet were on the online ISO,
  at most 38 MiB against 582 MB over would not bring it under. scoot-iso is a private repository
  that this run could not read, so this rests on the in-repo record.

On its own, part (a) would make it scootlock first, or neither, by the rule in
[shell-apps.md Decisions needed 9](../../../dev/design/shell-apps.md#decisions-needed). That is
part (a)'s result only: the maintainer's direction in part (b) overrides it, and both proceed. `greet-headless-login` does not depend on this verdict.

### Rows, against a real greetd 0.10.3

Run in an x86_64 container (no KVM, no GPU), not the dev VM. greetd ran as root with
`[terminal] vt = "none"`, so the greeter shared a pty that a script drove. PAM was the store's
linux-pam 1.7.2 with a scratch `/etc/pam.d/greetd`, and a scratch PAM module supplied the OTP,
info and error messages. The prototype was a Rust binary outside the workspace: the greetd
client with the cancel discipline, answering prompts from stdin. It ran behind a copy of the
design's `scootgreet-greeter` and `scootgreet-fallback` scripts. Transcripts are in the PR.

| Row | Result |
|---|---|
| Wrong password, then the right one, same greeter | **Pass.** The failed session is cleared by `cancel_session`, and the second `create_session` logs in |
| Error left uncancelled, connection dropped, reconnect | **Pass** with the cancel on reconnect. Without any cancel, the next `create_session` gets "a session is already being configured" and the login is stranded until the fallback runs |
| Prototype SIGKILLed with a secret prompt pending | **Pass.** The wrapper logs exit 137 and runs agreety. agreety's first run meets the stale session, cancels it and exits 1. The fallback runs it again, and that run logs in |
| PAM: password | Pass |
| PAM: OTP second prompt (`visible`) | Pass, including a wrong code followed by a retry |
| PAM: info and error messages, then a password | Pass. Both are answered with no response |
| PAM: info only, no prompt | Pass |
| PAM: expired-password change | **Not possible through greetd 0.10.3.** It calls `pam_acct_mgmt` (`session/worker.rs:132`) and never `pam_chauthtok`, so an expired password ends in the PAM error message and `auth_error` "pam_acct_mgmt: NEW_AUTHTOK_REQD". agreety fails the same way, and so would ReGreet. The user has to change the password from a getty |
| Typing every keyboard-spike layout, Compose included | **Not run.** cage 0.3.1 has `zwp_virtual_keyboard_v1` and screencopy (`cage.c:486,531`), so injecting keys and taking screenshots would work headless in this container. But that needs the full-screen UI prototype, which was not built because the weight row had already decided the verdict. Carried into [greet-ui](greet-ui.md)'s acceptance |
| RSS and first frame against ReGreet | **Not run**, for the same reason. ReGreet's numbers are in greet-baseline. Carried into [greet-ui](greet-ui.md)'s acceptance |

**`cancel_session` answers `error` after a failed attempt, but still clears the session.**
`Context::cancel` takes the `configuring` session first and then tells its worker to stop
(`context.rs:224-230`). After a failure the worker has already exited, so the reply is `error`
("unable to send message: Connection refused"). The next `cancel_session` or `create_session`
works. Answering a `cancel_session` error with another cancel is redundant: the session is
already cleared, so the second cancel finds nothing configuring and returns `Ok`
(`context.rs:226`).

## Resolving this gate

The tickets it guards name it in prose ("GO verdict recorded in greet-prototype"), which `scripts/backlog resolve` does not strip ([why](../../../dev/design/shell-apps.md#how-the-gates-stay-closed)). Record the verdict here, then resolve. On **go**, a human deletes that clause from the guarded tickets. On **no**, a human resolves the epic and the guarded tickets as won't-do, citing this evidence.

## Evidence the review needs

The greetd and agreety journal for each case (no secrets), the rows with the SHA, and the
prototype's source (deleted after).
