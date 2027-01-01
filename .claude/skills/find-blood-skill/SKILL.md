---
name: find-blood-skill
description: Start here for any Blood (.blood) work in scoot. Says where the flake's Blood and its matching guide are, and gives scoot's own rules. Use when a task touches src/ or bench/, a .blood file, package.blood or workspace.blood, or asks to port a scoot app to Blood.
---

# Blood in scoot

Blood is newer than what you know of it. Do not write it from memory: read the
guide of the installed version first.

## 1. Enter the flake's shell

`nix develop` has the Blood that scoot is built with, on Linux and macOS;
`nix develop .#blood-ci` is a smaller one for Linux. Blood's own skill for that
version lies beside it. Its folder, inside the shell:

    realpath "$(dirname "$(command -v blood)")/../share/blood/skill"

Where no shell stays open between commands, run each as
`nix develop .#blood-ci -c bash -c 'COMMAND'`. Never copy the folder into the repository.

## 2. Read, in this order

1. `SKILL.md` in that folder. The command has shorter texts: `blood guide`, then
   `blood guide language`, `ownership`, `effects` and `traps`.
2. `docs/README.md`: what the guide leaves out, found the hard way here.
3. `docs/PORT.md`: the state, what "done" means, and how code here is designed.

## 3. Look things up instead of guessing

- A function: `blood show NAME --sig`, or grep `std.sig` and `pkg.sig` in the
  skill's folder.
- A topic: `blood guide list`.
- An error code: `references/errors.md` in the skill's folder.

Before you finish: `blood test .` in each package you changed, then `blood check`
and `blood lint`.
