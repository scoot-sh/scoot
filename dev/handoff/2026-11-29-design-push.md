# scoot handoff: design push (2026-11-29)

Handoff from the session that built the design lab, the new looks and the minimap. Read `CLAUDE.md` first; it is the standing doctrine. This file is a dated snapshot of what was merged and what comes next. Check `git log` and the open PRs for anything newer. The research behind this push is in [`dev/research/design-push-2026-11/`](../research/design-push-2026-11/): Rune/Hokum, Superlogical/Rex, Omarchy, Nuxt UI, Linear and Cursor.

## Merged in this push (main, newest first)

| PR | What |
|---|---|
| #1004 | nixpkgs → nixos-unstable 2026-11-27 (rustc 1.99.1, Mesa 26.3.1, kache 2.3.1, NixOS 27.05-pre for the dev VM); kache `seed_incremental = false` |
| #1003 | `scoot-version` crate (worktree-stable build label) + opt-in kache (`SCOOT_KACHE=1`, `dev/kache.md`) |
| #1002 | scootbar column minimap module; IPC `columns` subscription, **protocol 14**; read-only `World::active_strip` in scoot-core |
| #1001 **(breaking)** | eight new looks in `looks/` (afterglow default, hearth, linen, frostline, graphite, matte-ink, nocturne, sumi); old five retired with name migration (`scoot_look::retired`, Nix, install.sh) |
| #1000 | `scoot look new NAME --from-image PATH [--base LOOK \| --no-base]` (dark images → afterglow, light → linen) |
| #999 | rustix/xattr advisory fix |
| #998 | anti-aliased window corners, `corner_profile = "continuous"` |
| #996 | state alpha ladder, hairlines, lit top edge |
| #995 | tabular digits in the bar |
| #994 | `lab/`: Vue + UI SDK design lab, agent bridge (`window.lab` / WebMCP), procedural wallpapers, Nix look export |

## Release

- release-plz PR **#997 "chore: release v0.8.0"** is open and updates itself as main moves. The user hasn't said when to release; ask, or release once the notification work lands. #1001 is breaking, so 0.8.0 is correct. `install.sh` has `LOOKS_SINCE=0.8.0`, and the Theming page says "0.8": both must match the version actually cut.
- The user granted standing authority to merge reviewed PRs and cut the release. Use the `release` skill: it merges the release PR, watches release.yml, then bumps try-scoot and scoot-iso.
- **Downstream:**
  - scoot-iso pins nixpkgs to 02c087f3 ("same rev as scoot"). Move it to 78cc855f along with its scoot input.
  - scoot-iso's installer page preselects `moonrise`, a retired name. It still works with a warning; switch it to a new look.
  - try-scoot follows nixos-unstable itself.
  - Both gain Inter and JetBrains Mono in their closures.

## Queue (agreed with the user, in order; one PR at a time; implement → scoot-reviewer → fix → merge)

1. **Notification card.** Rune's Linux notifier (Hokum, anomalyco/hokum, MIT) is the reference; make it scoot's own polish, not a copy. The card gets:
   - a header row (icon, app, absolute time);
   - a hairline;
   - quiet buttons;
   - a "N more · Clear all" pill;
   - a per-app OKLCH accent, using the #996 state ladder.

   **Design it in the lab first** (aspirational and native mocks), show the user screenshots, then implement it in scootnotify.
2. **Notification center panel.** dev/design/scootnotify.md had deferred it until now. A scootui popup opened from a bar bell module with an unread count:
   - it slides in from the bar edge;
   - history is grouped by app, with collapse and clear-per-group;
   - Clear all;
   - a DND toggle and schedule;
   - restore and invoke actions from history;
   - keyboard nav and Esc;
   - fully IPC-drivable, including rects;
   - 0 idle wakeups.

   It builds on the existing history ring, `dnd`, `msg history` and `restore`. Lab first as well.
3. **Lab scene spec: a shader layer and a 3D terrain layer.** The user approved this. **Merged in #1013.**
   - regl/twgl for the fragment shader, three.js for `terrain3d`.
   - Both are declarative JSON layer types with schema, validator and cost-model entries, so agents can design with them.
   - Render deterministically on headless Chromium's SwiftShader, and bake to WebP. There is no runtime cost to scoot.
   - Ship 2–3 new wallpapers with screenshots.
   - Later idea: a native Rust/tiny-skia scene renderer, so `scoot look new` can generate wallpapers itself.
4. **Astro bump.** Dependabot already opened **#993** (astro 7.3.5 → 7.4.7, which clears 2 moderate and 2 low alerts). Review it and merge it if site checks pass.
5. **Follow-ups, as one small PR:**
   - the smoke test's `pgrep -n -x foot` is system-wide and flakes when another session runs foot (scope it: `-P "$scoot_pid"`);
   - the scoot-core `active_strip` invariant needs an exercised-count assertion;
   - afterglow's workspace pill touches the next label (`pill-shape = "pill"` with `item-gap = 2`);
   - backlog: `core/looks-after-retirement` (nine feature screenshots still show old looks; lab fidelity still lists #995/#996/#998 as gaps), `core/reduced-motion`, `core/aa-corners-tty-hardware`, `core/look-validate-missing-wallpaper`;
   - #998 leftovers:
     - the continuous ring is about 14% thicker at the diagonal;
     - an alpha-0 ring should count as ringless;
     - corners docs gaps;
     - a damage test for focus/color changes;
     - one source for state key names;
     - `%l/%k/%e` padding;
     - cargo-deny should scan the fuzz lockfiles;
     - bump rustix in the dev/spikes and scripts/niri-ab lockfiles;
     - `a_killed_scoot…` should read /proc instead of ps.
6. **Wallpaper transitions, pickers and generative styles.** The references are *inspiration only, not specs*: openvuture's Instagram reel (Nov 23, "smooth wallpaper transitions on my Linux laptop"), plus the gallery views and thumbnail sliders the user has seen elsewhere.
   - A scootbg **`reveal` transition**:
     - once per change, compute an edge map and a distance field of the incoming image at reduced resolution;
     - each frame draws a glowing stroke along the edges, then a mask grown outward from them blends old into new;
     - it costs about a fade per frame (~5 ms at 1080p) and nothing at idle, and works on any image, including bring-your-own.
   - Feathered edges for wipe and grow, and grow from the pointer.
   - A signature transition per look.
   - The bar and window chrome cross-fade with the wallpaper on `look apply` and the day/night switch.
   - **A wallpaper and look picker, layout open:** mock several in the lab (gallery grid, thumbnail slider/filmstrip, orbit, something new) and let the user choose. It's a scootui popup over a blurred backdrop, keyboard and scroll driven, and IPC-drivable. Today's look picker is a plain list (`scootctl` `look/pick.rs`). It shares popup work with the notification center.
   - **Generative wallpaper styles** from the same references: flat saturated backgrounds behind one subject, duotones, line art and outlines, pixel art. These become new lab scene layer types and styles, next to the shader and 3D layers.
7. **Later:** generated bar design (layout, shape, module chrome) as a generator and agent tool, not just colors. Also the remaining polish effects: preblur bar backdrop, window glass, ring glow, agent presence, parallax, font weights; gap ids are in `dev/design/scootui-polish-gaps.md`. Also an Alt/Super+Tab window switcher (`docs/backlog/core/window-switcher.md`). And CI time: every Linux job runs the suite twice (nextest and cargo test), which is the biggest lever.

## User's design direction

- Mac users should feel at home but find it better; Hyprland/Omarchy users should feel it's ahead. scoot's own polish, never a copy, and not just Mac-like.
- New looks good enough to throw out the old ones. The user prefers **afterglow** over hearth.
- Procedural wallpapers keep raising the bar. Agents must be able to drive the lab and create their own designs; outputs include Nix look code. Bring-your-own wallpaper works via `--from-image`.
- **Performance is never traded for looks:** CPU-only, GPU-free, damage-limited, 0 idle wakeups.
- **The default is the product** (the user, 2026-11-29): "Out of the box, with zero settings touched, the whole desktop — windows, bar, menu/launcher, notifications, center, toasts, pickers — must look incredible TOGETHER. Everything stays flexible and overridable, but the default is the product." Judge every visual PR by a full-desktop default screenshot (no user config: two or three windows, the bar and the relevant popups), not the component alone; post it for afterglow and linen.
- **Lab == native** (the user, 2026-11-29): the lab and the native implementation change in the same PR, never one without the other. Every decision lands in the lab's mocks and tokens and in the crates; `lab/src/fidelity.ts` names whatever still differs. Post lab and native previews side by side.
- **Hokum's feel, taken further:** keep its calm (soft, generous spacing, legible hierarchy, quiet dark cards) and add what only scoot can (per-app color identity, glow and depth from the look, inline progress, urgency, motion). Hokum and the other references are inspiration, never a template: write "inspired by", never "follows".
- Send the user screenshots when something looks great; they review on a phone.

## How this push ran (practical notes for this cloud container)

- **Worktrees:** every implementer works in its own `git worktree add /tmp/wt-<name> -b <branch> origin/main` with `CARGO_TARGET_DIR=/tmp/wt-<name>-target`. Reviewers reuse that worktree and target, never check out, and verify HEAD. Delete both after merge.
- **Disk:** fixed allowance (~250 GB total, ~40–50 GB free when idle). A cold target is 8–15 GB. Keep at most two builds alive.
- **CPU:** 4 cores.
- **kache:** `SCOOT_KACHE=1 devenv shell` shares compiler outputs between worktrees; a warm second worktree builds in seconds. Never run `kache init`. See `dev/kache.md`.
- **Nix checks behind the proxy:** sandboxed fetchgit fails TLS. The fix is to run the derivation's own `nix-prefetch-git --builder …` outside nix, then `nix store add --mode nar --name <drv name> <dir>`. The smithay (b65cbc5) and wayland-rs (70f81e0) forks and the docs-site pnpm deps were seeded in the previous container's store; a new container needs them seeded again. Use `path:<worktree>` flake refs, plus `--override-input crane "git+https://github.com/ipetkov/crane?rev=<rev from flake.lock>&shallow=1"`. The recipe: run `nix derivation show <drv>` to get the prefetch script path (from `srcs`) and the flags (`structuredAttrs`: url, rev, fetchSubmodules, fetchLFS); run `PATH=<git-lfs>/bin:$PATH bash /nix/store/<…>-nix-prefetch-git --builder --url <url> --out <dir> --rev <rev> [--fetch-submodules --fetch-lfs]`; then `nix store add --mode nar --name <drv name> <dir>`. The resulting store path must equal the derivation's output. For a pnpm deps FOD, run its builder outside the sandbox (`nix develop <drv>`, then `genericBuild` with `NODE_EXTRA_CA_CERTS` set to the proxy CA) and add the output the same way. Run the module checks locally before pushing nix test changes: CI stops at the first failure, so iterating there costs about 25 min a round.
- **GitHub:** only `gh api` REST works. Open PRs with `gh api repos/scoot-sh/scoot/pulls -X POST`, and merge with `gh api -X PUT …/pulls/N/merge -f merge_method=squash -f sha=<head>`. Poll check-runs with a background until-loop. After each merge, watch main's own workflow runs (release-plz, packaging and the docs deploy run only there). Branch deletion is blocked by the proxy, so merged branches stay.
- **Known environment-only test failures here (they pass in CI):**
  - scootbar `spawn::tests::the_child_leads_its_own_process_group`;
  - scootctl `a_killed_scoot_leaves_no_git_and_no_temp_dir`;
  - scoot `reload_with_an_unresolvable_cursor_theme_still_applies`;
  - site `test-install.sh` "install without systemctl".
- **macOS CI** runs client-crate tests, so avoid Linux-only APIs in their tests (e.g. `mknodat`).

## Where things are

- Gap analysis: `dev/design/scootui-polish-gaps.md`
- Lab: `lab/` (`README.md`, `LOOKS.md`); looks: `looks/<name>/`; example desktops: `docs/examples/<name>/`
- Generated app color files: `lab/scripts/look-leaves.py` (`--check` runs in the lab CI job)
- Research from this push: `dev/research/design-push-2026-11/` (`research-a.md`: Rune, Superlogical/Rex, UI best practices; `research-b.md`: Omarchy, Nuxt UI, Linear, Cursor, Zed; `rune-notify.md`: Hokum vs scootnotify). Screenshot paths in them pointed at the old session's scratchpad and are gone.
- Backlog entries filed during this push: `core/window-switcher`, `core/reduced-motion`, `core/looks-after-retirement`, `core/aa-corners-tty-hardware`, `core/look-validate-missing-wallpaper`.
