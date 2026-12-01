---
title: "`scootgreet`: the login greeter (epic)"
status: "open"
area: "scootbar"
priority: "low"
blocked: "greet-headless-login, greet-greetd-client, greet-ui, greet-users-sessions, greet-power, greet-nixos, greet-packaging-iso, greet-default-flip"
milestone: "M7"
---

# `scootgreet`: the login greeter

Filed 2026-10-12 at the user's request ("And scootgreeter or scootgreet"). Serves
**daily-drive** and **computer use**. The login screen would draw the session's look without
ReGreet's stack. That saves 11.3 MiB over the installed desktop profile (30.6 MiB net for the
whole system; [greet-baseline](resolved/greet-baseline-done.md#results-2026-12-01)), well under the gate's
300 MiB, so on its written criteria [greet-prototype](resolved/greet-prototype-done.md) is a no. The
maintainer directed on 2026-12-01 that the epic be built through `greet-default-flip`, so the
gate resolves as go on RSS, the look, localization and headless login. A VM test or agent could also
drive the login with one command, and that part does not need the screen
([greet-headless-login](greet-headless-login.md)).

The design is [dev/design/scootgreet.md](../../../dev/design/scootgreet.md), and the parts it shares with the
other shell apps are in [shell-apps.md](../../../dev/design/shell-apps.md). The name is a recommendation
(Decisions needed 2).

## Children, in order

1. [greet-baseline](resolved/greet-baseline-done.md): measure ReGreet and cage. This can start now.
2. [greet-prototype](resolved/greet-prototype-done.md): the go/no-go gate against a real greetd, out of the
   workspace.
3. [greet-greetd-client](greet-greetd-client.md): the cancel discipline, the supervisor and the
   agreety fallback, the locked secret path, and `scootgreet login`.
4. [greet-ui](greet-ui.md), then [greet-users-sessions](greet-users-sessions.md) and
   [greet-power](greet-power.md).
5. [greet-nixos](greet-nixos.md), [greet-packaging-iso](greet-packaging-iso.md),
   [greet-default-flip](greet-default-flip.md).

Only if cage fails the GPU-free check: [greet-scoot-kiosk-spike](greet-scoot-kiosk-spike.md),
then [scoot-greeter-mode](../../backlog/core/scoot-greeter-mode.md).

## Theming

Theming is static, through the live-looks contract (PR #578 §6.4): the greeter's look is set by
the system build, never by a user's swap.

## Done when

The children are resolved, or `greet-prototype` says no and ReGreet stays, recorded here.
