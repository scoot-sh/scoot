---
title: scootgreet login
description: "Log a user in through greetd with no screen: scootgreet login --user, --session and --answers-fd, answers on stdin, the retry delay, exit statuses and fixes."
---

`scootgreet login` logs one user in through greetd and starts their
session, answering every PAM prompt from input instead of a keyboard. Use
it to bring up a VM or a test machine to a logged-in desktop from a script.

## Set it up

greetd runs its greeter as the `greeter` user with `GREETD_SOCK` set, and
only that process can drive a login. So `scootgreet login` goes in greetd's
config as the greeter command, with the answers in a file only the greeter
user can read:

```sh
printf '%s\n' 'the-password' | sudo install -m 600 -o greeter -g greeter /dev/stdin /etc/greetd/answers
```

```toml title="/etc/greetd/config.toml"
[terminal]
vt = 1

[default_session]
command = "scootgreet login --user alice < /etc/greetd/answers"
user = "greeter"
```

greetd runs the command with `/bin/sh -c "exec <command>"`, so `<` and
`3<` redirections work. Restart greetd to apply it. Delete the answers file
once the machine is up: anyone who can read it can log in as that user.

When greetd starts, scootgreet logs `alice` in and exits, and greetd starts
the session. When the session ends, greetd starts its greeter again, which
logs in again. To log in only once, use a wrapper script that runs
`scootgreet login` the first time and greetd's own `agreety` after that.

## Flags

```sh
scootgreet login --user USER [--session NAME] [--answers-fd N]
scootgreet --help
scootgreet --version
```

| Flag | Type | Default | Meaning |
|---|---|---|---|
| `--user USER` | string | required | The account to log in. |
| `--session NAME` | desktop-file id | `scoot` | The session to start: `wayland-sessions/NAME.desktop`, below. |
| `--answers-fd N` | file descriptor | stdin | Read answers from descriptor N instead of stdin, e.g. `--answers-fd 3 3< answers`. |

A value can be attached (`--user=alice`) or follow the flag. Anything else
is a usage error, exit 2.

## Answers

- One answer per line, in the order PAM asks. A password-then-OTP login
  needs two lines.
- `visible` and `secret` prompts both take the next line. `info` and
  `error` messages take none; scootgreet prints them and goes on.
- A line ends at a newline; one `\r` before it is dropped too. The last
  line needs no newline. Spaces are kept.
- An answer is at most 1024 bytes of UTF-8.
- Answers come from a pipe or a file. A terminal is refused, because
  nothing would hide a password as it is typed: log in by hand with
  `agreety` instead.
- Answers are never taken on the command line, which every local user can
  read in `/proc/PID/cmdline`. A flag like `--password` is refused, and a
  stray word after the flags is refused without being echoed.

## After a wrong answer

When greetd refuses a login, scootgreet prints
`login incorrect; next attempt in N s`, waits, and starts again with the
next lines of input. The wait is 1 s after the first refusal, then 2, 4, 8
and 16 s, and stays at 16 s. It resets only after a successful login.

The message and the wait are the same for every refusal: a wrong password,
an unknown user, or a locked account. scootgreet does not print greetd's
reason or PAM's lockout messages, since they can show whether an account
exists. PAM's own limits (`pam_faillock`) still apply on top.

When the input runs out at a prompt, scootgreet cancels the login and exits
1.

## Sessions

`--session NAME` starts the session described by
`wayland-sessions/NAME.desktop`, in the first directory of
`$XDG_DATA_DIRS` that has one (default `/usr/local/share:/usr/share`). The
default, `scoot`, is the entry scoot's packages install. To use another
directory, set the variable in the command:

```toml
[default_session]
command = "env XDG_DATA_DIRS=/opt/sessions scootgreet login --user alice --session test < /etc/greetd/answers"
user = "greeter"
```

scootgreet reads the entry's `Exec`, `DesktopNames` and `Hidden` keys. The
session starts with `XDG_SESSION_TYPE=wayland`,
`XDG_SESSION_DESKTOP` (the first of `DesktopNames`, else NAME) and
`XDG_CURRENT_DESKTOP` (`DesktopNames` joined with `:`, else NAME). An
entry whose `Exec` uses field codes such as `%f` is refused.

## Exit status and output

| Status | Meaning |
|---|---|
| 0 | greetd accepted the session; it starts when scootgreet exits. |
| 1 | The login failed: refused with no answers left, greetd reported an error, or the connection broke. Nothing was started. |
| 2 | A usage or setup error, before anything was sent to greetd. |

Everything goes to stderr, one line each, prefixed `scootgreet:`: each
prompt's text (never the answer), PAM's `info` and `error` messages, each
refusal, and the reason for a failure. Control characters in PAM's text
are dropped and long messages cut at 512 bytes.

## What it guarantees

- **No session without a full login.** scootgreet asks greetd to start the
  session only after the last prompt is answered correctly. If scootgreet is
  killed at any point before that, no session starts.
- **No stale login left behind.** scootgreet cancels before every new
  attempt and after every error, and reconnects to cancel if the connection
  breaks mid-login. greetd 0.10.3 keeps an abandoned login until something
  cancels it, which would otherwise block the next one.
- **Answers stay out of reach.** Answers live in buffers that are zeroed
  after each use. The process is non-dumpable, so it leaves no core file and
  other processes of the same user cannot read its memory.

## Troubleshooting

> **Symptom:** `GREETD_SOCK is not set; run this as greetd's greeter`, exit 2.

greetd sets `GREETD_SOCK` only for its own greeter. Run `scootgreet login`
as greetd's `default_session.command`, not from a shell.

> **Symptom:** `no such session; looked for …`, exit 2.

No `wayland-sessions/scoot.desktop` in the directories listed. Install
scoot's package, which ships that entry, or point `XDG_DATA_DIRS` and
`--session` at the entry you want.

> **Symptom:** `answers come from a pipe or a file, never a terminal`, exit 2.

stdin is a terminal. Redirect the answers from a file, or log in by hand
with `agreety`.

> **Symptom:** `no answer left for the prompt`, exit 1.

There were fewer lines than prompts. Count every prompt PAM asks, OTP
included; the prompt lines in the output show which one had no answer.

> **Symptom:** `login incorrect` repeats until the input runs out.

The answers are wrong, the user does not exist, or the account is locked.
scootgreet prints the same line for all three on purpose. Check the account
with `sudo faillock --user alice` and the answers file's line order.
