---
title: Generated CLI pages
description: "The help contract every binary meets, and where the generated pages will live."
url: /reference/cli/
sidebar_label: "Generated CLI pages"
order: 10
---

Every binary's `--help` is complete on its own, and `--help --json`
carries the same content for scripts and agents.

## The contract

- **Complete from the binary:** `X --help` and `X help [TOPIC]`
  (`X SUBCOMMAND --help` where a subcommand has its own flags). Topics
  cover the commands, the action grammar, config keys, environment
  variables and exit codes.
- **Example-led:** each command shows one or two real invocations with
  the output shape.
- **Stable and plain:** to stdout, exit 0, no color and no pager,
  wrapped under 100 columns, the same section order in every binary.
- **Machine-readable:** `--help --json` (or `help --json`) emits the
  same content as JSON, versioned with `schema_version` (currently
  `1`; a script should refuse a version it does not know).
- **Errors that teach:** a usage error names what was wrong, the
  nearest valid choice ("did you mean"), and the help topic to read,
  on stderr with exit code `2`.

For one client verb, use `scoot msg help <verb>`, not `scoot msg
<verb> --help`: after a verb, `--help` is an argument (`scoot msg type
--help` types the text `--help`).

## Topics and JSON per binary

| Binary | `help` topics | JSON carries |
|---|---|---|
| `scoot msg` | `requests`, `actions`, `exit-codes`, `environment`; `help <verb>` prints one verb's row | requests (syntax, description, example, reply shape), actions (name, args, description), exit codes, environment |
| `scoot` | `config` plus the client's topics via `scoot msg help ...` | backends (flags with what each takes and its default), `record` (its usage and flag), the client document embedded, config sections |
| `scootbar` | `daemon`, `msg` | commands, daemon flags (types and defaults), msg commands, the modules in this build with their actions, exit codes, environment |
| `scootbg` | one per command (`daemon`, `set`, `clear`, `query`, `version`, `kill`, `apply-config`) | commands, `set`'s modes and filters, exit codes, environment |

## Exit codes and environment

`0` for success (help and `--version` count, even into a closed pipe),
`1` when the request ran and failed (no daemon, a refused request, the
compositor going away), `2` for a usage error.

| Binary | Reads |
|---|---|
| `scoot`, `scoot msg` | `SCOOT_SOCKET` (else `$XDG_RUNTIME_DIR/scoot.sock`); `XDG_RUNTIME_DIR` must exist |
| `scoot` | also `XDG_CONFIG_HOME`, the caller's `WAYLAND_DISPLAY` for `--nested` and `scoot record`, and `SCOOT_RENDERER` (`cpu`, `gpu` or `auto`: used when `--renderer` is absent, over the config file's `[renderer] backend`) |
| `scootbar` | `WAYLAND_DISPLAY`, `XDG_RUNTIME_DIR`, `XDG_CONFIG_HOME` (for `bar.toml`) |
| `scootbg` | `WAYLAND_DISPLAY`, `XDG_RUNTIME_DIR`, `XDG_STATE_HOME` (for its profiles) |

## Generated pages

Per-binary pages generated from `--help --json` are not published yet.
Until then, use the hand-written references in the [hub](./index.md)
and `--help` on any binary, which needs no display.
