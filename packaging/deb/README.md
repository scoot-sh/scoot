# packaging/deb

What a release builds and tries for Debian, Ubuntu, Fedora, openSUSE and Arch
are the packages of the programs in Blood
([blood/DISTRO.md](../../blood/DISTRO.md)). They bring this folder's services,
desktop files, portal files, `README.Debian` texts and examples, and those of
[rpm](../rpm) and [arch](../arch).

`build-deb.sh` and `deb-meta.py`, the specs in `rpm/` and the PKGBUILDs in
`arch/` made the packages of scoot in Rust, up to 0.10.0. Nothing builds a
release with them any more. They stay for one check:
[nix/blood-rust-packages.nix](../../nix/blood-rust-packages.nix) makes the old
packages from them, with a stand-in for each program, and
[nix/blood-upgrade-check.nix](../../nix/blood-upgrade-check.nix) puts the new
ones over those, as somebody's package manager will. Do not change what they
install.

## The signed apt repository (designed, not yet live)

Decision: `reprepro` (maintainer-away, reversible -- the repo is
static files either way). It is in the Debian archive (no third-party
binary to trust), handles several distributions in one repository
(`conf/distributions`), and signs with an ordinary GPG key at export
time. `aptly` would do the same job with its own database and more
moving parts; if it ever fits better, only the publisher side
changes -- the `.deb`s and the client setup below do not.

What ships here (needs no secret): `make-repo-index.sh` builds the
unsigned metadata (`Packages`, `Packages.gz`, `Release`) from a
directory of `.deb`s. Up to 0.10.0 CI installed from such a tree, with
`[trusted=yes]`, as it has no key; nothing runs it now.

What the maintainer must provide before the repository goes live
(nothing here invents any of it):

1. A GPG key reserved for the repository (generated offline, ideally
   signing-only), and its key id and fingerprint, recorded in
   `conf/distributions` (`SignWith:`) when `reprepro` is set up.
2. The public half, published where clients can fetch it over HTTPS
   (the repository host, a keyserver, or a `scoot-archive-keyring`
   package -- whichever, the client setup names exactly one).
3. The repository host and base URL (static file hosting is enough:
   `dists/`, `pool/`, the key).
4. The distributions to publish (`bookworm`, `trixie`, `noble`, ... --
   one `reprepro` codename each, all served from the bookworm-built
   `.deb`s while the glibc floor stays 2.36).
5. Where the private half lives for CI publishing (a hardware token, a
   CI secret, or a maintainer-side sign-and-upload -- decided then;
   no secret name or value is pre-created here).

Publishing then looks like this (maintainer runs it, not CI, until
item 5 is decided):

```sh
reprepro -b /srv/apt/scoot includedeb bookworm scoot_0.2.1-1_amd64.deb
reprepro -b /srv/apt/scoot includedeb bookworm scoot_0.2.1-1_arm64.deb
# ... every .deb, every codename; reprepro signs Release into InRelease
# with the item-1 key at export time.
```

and clients point at it with the key pinned (no key ever lands in the
deprecated global keyring):

```sh
# /etc/apt/sources.list.d/scoot.sources (DEB822):
# Types: deb
# URIs: https://apt.scoot.sh/
# Suites: bookworm
# Components: main
# Signed-By: /usr/share/keyrings/scoot-archive-keyring.gpg
```

(Host and key paths are the item-2/item-3 decisions; this file is the
shape, not the values.) Never tag, release or push to any registry
from here: attaching the `.deb`s to the GitHub Release and feeding
the repository stays maintainer-run until the key exists.
