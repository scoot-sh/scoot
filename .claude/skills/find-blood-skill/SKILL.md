---
name: find-blood-skill
description: Start here for any Blood (.blood) work in scoot. Says where the flake's Blood and its matching guide are, and gives scoot's own rules. Use when a task touches src/ or bench/, a .blood file, package.blood or workspace.blood, or asks to port a scoot app to Blood.
---

# Blood in scoot

Blood is newer than what you know of it. Do not write it from memory: read the
guide of the installed version first.

## 1. Enter the flake's shell

`nix develop` has the Blood that scoot is built with, on Linux and macOS;
`nix develop .#blood-ci` is a smaller one for Linux. Where no shell stays open
between commands, run each as `nix develop .#blood-ci -c bash -c 'COMMAND'`.

Entering either links Blood's own skill, of that very version, as `blood` beside this
one, and in `.agents/skills` too. Git ignores both links: never commit them.

## 2. Read, in this order

1. Blood's own skill. Your list of skills may not have it until the next session: then
   open its `SKILL.md`, in the folder `blood` beside this one. Without it, as in CI:
   `blood guide`, then `blood guide language`, `ownership`, `effects` and `traps`,
   which are shorter.
2. `docs/README.md`: what the guide leaves out, found the hard way here.
3. `docs/PORT.md`: the state, what "done" means, and how code here is designed.

## 3. Look things up instead of guessing

- A function: `blood show NAME --sig`, or grep `std.sig` and `pkg.sig` in the
  skill's folder.
- A topic: `blood guide list`.
- An error code: `references/errors.md` in the skill's folder.

Before you finish: `blood test .` in each package you changed, then `blood check`
and `blood lint`.
