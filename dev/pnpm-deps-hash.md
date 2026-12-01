# The pnpm deps hashes (`nix/docs-site.nix`, `nix/design-lab.nix`)

`nix/docs-site.nix` pins the vendored site dependencies with
`pnpmDeps.hash`, and `nix/design-lab.nix` pins the design lab's (the
bundle served at `/lab/`). Each must match its lockfile:
`site/pnpm-lock.yaml` and `lab/pnpm-lock.yaml`. The hash is
Linux-specific: a Mac computes a different value, so Linux is canonical.

## When to run the helper

After any change to `site/pnpm-lock.yaml` or `lab/pnpm-lock.yaml`: a
dependabot PR, a manual `pnpm update`, an added or removed dependency. The
CI `docs-site` job fails with `hash mismatch` until the pin is updated, and
its log ends with an annotation naming this command.

```sh
scripts/update-pnpm-deps-hash     # on Linux, e.g. the dev VM
git diff nix/                     # one line per changed pin
```

Commit the changed lines to the PR branch. The script checks both pins,
building only `.#docs-site.pnpmDeps` and `.#docs-site.lab.pnpmDeps`, not
the site. It restores a file if its build fails or is interrupted, so a pin
is never left blank, and a pin that is already right is left untouched. It
refuses to run off Linux.

Nothing pushes the fix for you: CI checks the pin (the `docs-site` job), it
does not edit the branch.
