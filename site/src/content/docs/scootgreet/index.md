---
title: scootgreet
description: "scootgreet, the greeter for greetd: a graphical login screen that needs no GPU, and a headless login for agents and VM tests."
---

scootgreet is a greeter for [greetd](https://git.sr.ht/~kennylevinsen/greetd),
the login manager. It has two ways to log in:

- **[The login screen](./screen.md)** is for people: a username, a password
  and whatever else your machine asks, drawn without a GPU. A text login
  takes over whenever it fails.
- **[`scootgreet login`](./login.md)** is for agents and VM tests that need a
  real login with no screen and no keyboard: it answers every prompt from
  stdin or a file descriptor.

On NixOS, a module runs the login screen: see
[On NixOS](./screen.md#on-nixos). The scoot desktop still uses ReGreet
unless you pick scootgreet; see [its login screen](../desktop/login.md).
Elsewhere, a scootgreet package you build from the recipes in
`packaging/` installs it: see [From a package](./screen.md#from-a-package).

scootgreet has no screen reader support. If you need one at the login
screen, keep ReGreet; see [Which login screen](../desktop/login.md#which-login-screen).

## What `scootgreet login` does

- Talks to greetd over `$GREETD_SOCK`, so it runs as greetd's greeter: set
  it as greetd's `default_session.command`.
- Answers password, OTP and any other prompts with the next line of input,
  in order. Answers are never accepted on the command line.
- Retries after a wrong answer with the next lines of input, waiting
  longer after each refusal, up to three attempts by default.
- Exits 0 once greetd has accepted the session; greetd starts it as soon as
  scootgreet exits.

Setup, flags, exit statuses and fixes are in
[scootgreet login](./login.md).

## Install

On NixOS, the flake's `packages.<system>.scootgreet` is the binary, and
`programs.scootgreet` installs it as greetd's greeter. The deb, rpm and
Arch recipes in `packaging/` (not published repositories) build a
`scootgreet` package with the binary and the scripts greetd runs; it never
edits greetd's config (see [From a package](./screen.md#from-a-package)).
Or build it with
`cargo build --release -p scootgreet`; the binary is
`target/release/scootgreet`.
