---
name: find-blood-skill
description: Start here for any Blood (.blood) work in scoot. Finds the Blood toolchain and the guide that matches it, and gives scoot's own rules. Use when a task touches src/ or bench/, a .blood file, package.blood or workspace.blood, or asks to port a scoot app to Blood.
---

# Blood in scoot

Blood is newer than what you know of it. Do not write it from memory: read the
guide of the installed version first.

## 1. Find it

Run this from anywhere in the repository:

    sh "$(git rev-parse --show-toplevel)/.claude/skills/find-blood-skill/find-skill"

[`find-skill`](find-skill) prints the version and the folder of its skill. If it finds no toolchain, it
says how to get one. Never copy the skill into the repository.

## 2. Read, in this order

1. `SKILL.md` in that folder. No folder, only the command: `blood guide`, then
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
