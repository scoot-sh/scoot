# The pnpm deps hashes (`nix/docs-site.nix`, `nix/design-lab.nix`)

`nix/docs-site.nix` pins the vendored site dependencies with
`pnpmDeps.hash`, and `nix/design-lab.nix` pins the design lab's (the
bundle served at `/lab/`). Each must match its lockfile:
`site/pnpm-lock.yaml` and `lab/pnpm-lock.yaml`. The hash is
x86_64-linux's: aarch64 and Darwin compute a different one, so both
packages declare that one platform and the flake offers `.#docs-site`
nowhere else.

The line above each pin, `# pnpm-lock sha256: <sha>`, records the
lockfile it was computed from. `scripts/check-repo-rules` compares it with
the lockfile's sha256, so a lockfile changed without a re-pin fails the
`repo rules` job in seconds instead of the Docs site Nix build.

## When to run the helper

After any change to `site/pnpm-lock.yaml` or `lab/pnpm-lock.yaml`: a
dependabot PR, a manual `pnpm update`, an added or removed dependency.
The `repo rules` job fails at once, naming this command, until the record
matches; the Docs site job fails with `hash mismatch` until the pin does.

```sh
scripts/update-pnpm-deps-hash     # on x86_64 Linux
git diff nix/                     # the changed pins and records
```

Commit the changed lines to the PR branch. The script re-pins both and
rewrites each lockfile record, building only `.#docs-site.pnpmDeps` and
`.#docs-site.lab.pnpmDeps`, not the site. It restores a file if its build
fails or is interrupted, so a pin is never left blank, and a pin and record
that are already right are left untouched. It refuses to run anywhere but
x86_64 Linux.

Where it can't run (a Mac, the aarch64 dev VM, a cloud session whose
proxy blocks the pnpm fetch), push the
lockfile change, copy the `got: sha256-...` value from CI's Docs site log
into the pin, and set the record to `sha256sum <site or lab>/pnpm-lock.yaml`.

Nothing pushes the fix for you: CI checks the record (`repo rules`) and
the pin (Docs site), it does not edit the branch.
