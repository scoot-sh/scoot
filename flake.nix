{
  # On Linux this flake builds the whole compositor; on macOS the same
  # `scoot` and `scoot-blood` are client-only (the compositor is left out,
  # `scoot msg` is the remote-control client) -- so the top level names both, and
  # each package's `meta.description` below comes from its own crate. (The
  # flake-level `description` here has to stay a string literal: the flake
  # loader rejects anything else.)
  description = "scoot: a scrolling-tiling Wayland compositor that runs without a GPU (on macOS, client-only: the scoot msg remote-control client)";

  # Prebuilt binaries of this flake's own packages, pushed by CI
  # (.github/workflows/nix-build.yml) on every merge to main. A flake's
  # `nixConfig` is *not* silently trusted: Nix asks whether to accept it on
  # first use (unless `accept-flake-config` is set), and substituter
  # settings from it apply only to trusted users -- see site/src/content/docs/start/binary-cache.md#use-it, which
  # shows the explicit `nix.settings` / `nix.conf` form that needs no
  # prompt and works for untrusted users too.
  nixConfig = {
    extra-substituters = [ "https://scoot-sh.cachix.org" ];
    extra-trusted-public-keys = [
      "scoot-sh.cachix.org-1:QMj7CMw8uqZxrvqqm6SggdxTHz6Q4prt30ydDcXJXCo="
    ];
  };

  # Pinned by rev (bumped on purpose; devenv.yaml carries the same rev). vm/
  # follows nixos-unstable through its own lock and may differ.
  inputs.nixpkgs.url = "github:NixOS/nixpkgs/78cc855faf4382e44b781c23bf9f456b924ef0e2";

  # The Rust build library: each package below is a cheap `buildPackage`
  # over a shared `buildDepsOnly` compiled-dependencies derivation, so a
  # code-only change stops recompiling Smithay once per package
  # (https://linear.app/yackey-labs/issue/YAC-761). Pinned by rev like nixpkgs
  # above (this is crane v0.24.0); it takes no inputs of its own, so the
  # lock gains exactly this one node. `devenv.yaml`/vm revs untouched.
  inputs.crane.url = "github:ipetkov/crane/32daa78aa882b7a43c508d1d5a5ad18a7968d731";

  # Picks the tests that an edit can reach, for `nix develop .#blood` only.
  # Pinned by rev like the others.
  inputs.bloodtest = {
    url = "github:steveyackey/bloodtest/031963bff286741d717215f1dba83b43e739757d";
    inputs.nixpkgs.follows = "nixpkgs";
  };

  outputs =
    {
      self,
      nixpkgs,
      crane,
      bloodtest,
    }:
    let
      systems = [
        "aarch64-linux"
        "x86_64-linux"
        "aarch64-darwin"
        # No `x86_64-darwin`: nixpkgs dropped that platform in 26.11, and
        # in the pinned rev `legacyPackages.x86_64-darwin` throws at
        # eval, so no per-system definition can even be reached. Keeping
        # it would mean repinning the whole tree (and vm/ with it) to
        # 26.05, whose security fixes end with 2026, for a platform Apple
        # itself discontinued. Nothing Intel-specific blocks the client:
        # the Darwin build shares one arch-independent `cfg(not(target_os
        # = "linux"))` path, so `cargo build` from source still works on
        # an Intel Mac -- it is just outside what this flake provides.
      ];
      forEach = f: nixpkgs.lib.genAttrs systems (system: f nixpkgs.legacyPackages.${system});
      # The repository's one version (docs/versioning.md).
      repoVersion = nixpkgs.lib.trim (builtins.readFile ./VERSION);
      # scoot and its apps, built from blood/.
      bloodApps =
        pkgs:
        pkgs.callPackage ./nix/blood-apps.nix {
          version = repoVersion;
        };
      # What the module wrappers below fill the `package` options from: this
      # flake's programs, or its Rust builds with
      # `programs.scoot.blood.enable = false`.
      builtFor =
        { pkgs, config }:
        let
          built = self.packages.${pkgs.stdenv.hostPlatform.system} or { };
          rust = nixpkgs.lib.filterAttrs (_: p: p != null) (
            nixpkgs.lib.mapAttrs (name: _: built."${name}-rust" or null) built
          );
        in
        if config.programs.scoot.blood.enable or true then
          built
        else
          built // rust // nixpkgs.lib.optionalAttrs (built ? scoot-rust) { default = built.scoot-rust; };
      # The Linux `meta.description` below reads the compositor crate's own
      # metadata (same `readFile`/`fromTOML` shape as `version`), and the
      # client's reads its crate's the same way, so no description can drift
      # from the crate it names; the flake-level `description` above has to
      # stay a hand-written literal (see its comment).
      crateDescription =
        (builtins.fromTOML (builtins.readFile ./crates/scoot/Cargo.toml)).package.description;
      scootbgDescription =
        (builtins.fromTOML (builtins.readFile ./crates/scootbg/Cargo.toml)).package.description;
      scootbarDescription =
        (builtins.fromTOML (builtins.readFile ./crates/scootbar/Cargo.toml)).package.description;
      scootlaunchDescription =
        (builtins.fromTOML (builtins.readFile ./crates/scootlaunch/Cargo.toml)).package.description;
      scootnotifyDescription =
        (builtins.fromTOML (builtins.readFile ./crates/scootnotify/Cargo.toml)).package.description;
      scootlockDescription =
        (builtins.fromTOML (builtins.readFile ./crates/scootlock/Cargo.toml)).package.description;
      scootgreetDescription =
        (builtins.fromTOML (builtins.readFile ./crates/scootgreet/Cargo.toml)).package.description;
      portalDescription =
        (builtins.fromTOML (builtins.readFile ./crates/scoot-globalshortcuts-portal/Cargo.toml))
        .package.description;
    in
    {
      # `nix build` / `nix run`, for getting the binaries without a dev shell.
      # `scoot` is the whole compositor (plus the `scoot msg` client, the
      # only client), built `-p scoot` so `$out/bin` carries only the `scoot`
      # binary. It is the single build: the default Cargo features compile
      # the GPU scanout tier with libgbm reached at run time through the
      # in-tree stub (no libgbm `DT_NEEDED` -- `readelf -d` is the audit),
      # so `--renderer gpu` scans out from the GPU on real hardware and
      # `auto` (the default request) picks the CPU renderer where there is
      # no GPU stack -- see site/src/content/docs/reference/builds.md.
      # The `xwayland` Cargo feature is on by default too, and Linux builds
      # append nixpkgs' Xwayland to `PATH` (X11 apps under `--xwayland` --
      # see site/src/content/docs/scoot/xwayland.md). The CPU-only minimal
      # build is cargo-only (`cargo build --no-default-features`: no GBM
      # code, no C stub, no libgbm, no X11 code -- see the builds page);
      # there is no published minimal Nix package.
      # On Darwin the compositor is cfg'd out of the crate, so `scoot`
      # there is the client (`scoot msg` drives a compositor running
      # elsewhere, e.g. in a VM) -- and `scoot --headless` there exits with
      # a message saying exactly that, so the same package is honest on
      # both (see README's Install section).
      # On Darwin the compositor is cfg'd out of the crate, so `scoot`
      # there is the client (`scoot msg` drives a compositor running
      # elsewhere, e.g. in a VM) -- and `scoot --headless` there exits with
      # a message saying exactly that, so the same package is honest on
      # both (see README's Install section).
      packages = forEach (
        pkgs:
        let
          # The repository's one version (docs/versioning.md): every crate
          # inherits `[workspace.package] version`, so every package below,
          # and the dependency artifacts, carry it. Read, not repeated, so it
          # cannot drift from Cargo.toml.
          #
          # No `self.rev` label here on purpose. A rev in any derivation
          # changes its hash on every commit, so each merge would rebuild
          # every package (docs-only ones included) and a `github:` user at
          # a docs-only HEAD would miss Cachix and build locally -- the cost
          # the `src` fileset below exists to avoid. Nix builds print the
          # plain version; the git label (`0.2.0+14.g615608c`) comes from
          # scoot-version's build.rs where a `.git` exists
          # (docs/versioning.md).
          version = (builtins.fromTOML (builtins.readFile ./Cargo.toml)).workspace.package.version;
          # Scoped to exactly what the build reads, so doc-only edits
          # (README/ROADMAP/CLAUDE, docs/, dev/, vm/, scripts/) -- and, worse,
          # the whole working-tree copy this replaced, which dragged
          # target/ (~1GB in-store) and .git along -- no longer bust the
          # derivation's cache and force a full rebuild. Everything else
          # this flake reads at eval time (./Cargo.toml for `version`,
          # ./crates/{scoot,scootbg,scootbar}/Cargo.toml for the
          # descriptions, ./Cargo.lock for crane's vendor step,
          # ./vm/compositor-deps.nix for buildInputs) resolves against
          # the flake tree, not `src`, so it stays out of the filter.
          # Verified to cover the build: no build.rs outside crates/, one
          # include_str! of a file outside it (the built-in bar), no
          # .cargo/config or toolchain file, and `license.workspace`
          # is a string, not a file read. scootbg's, scootbar's,
          # scootlaunch's, scootnotify's and scootgreet's fuzz crates are
          # left out: each is its own workspace (never built here), and its
          # corpus changing must not rebuild the packages.
          src = pkgs.lib.fileset.toSource {
            root = ./.;
            fileset = pkgs.lib.fileset.unions [
              ./Cargo.toml
              ./Cargo.lock
              ./resources/default-bar.toml
              (pkgs.lib.fileset.difference ./crates (
                pkgs.lib.fileset.unions [
                  ./crates/scootbg/fuzz
                  ./crates/scootbar/fuzz
                  ./crates/scootlaunch/fuzz
                  ./crates/scootnotify/fuzz
                  ./crates/scootgreet/fuzz
                ]
              ))
            ];
          };

          # The Rust builds below are crane (`buildDepsOnly` for the
          # compiled dependencies, `buildPackage` for each binary), not
          # `buildRustPackage`: one dependency artifact, reused by every
          # package build until the lock or a fork rev changes, instead of
          # one whole-graph compile per package per change.
          craneLib = crane.mkLib pkgs;

          # Shared by every crane derivation below: the fileset source, the
          # lockfile, and the hashes of the two git checkouts. `src`
          # already excludes everything but the workspace (see its
          # comment); `buildDepsOnly` derives dummy manifests from it, so a
          # code-only edit leaves the dependency artifact's hash alone.
          craneCommon = {
            inherit src;
            # Read from the flake tree, not from `src`: the vendor step
            # needs the lock even when it only sees dummy sources.
            cargoLock = ./Cargo.lock;
            # Two dependencies come from git, both scoot-sh forks pinned by
            # rev (dev/forks.md): Smithay (crates/scoot/Cargo.toml, upstream
            # `0ff00983` plus twenty-seven commits) and wayland-backend (the root
            # Cargo.toml's `[patch.crates-io]`, the 0.3.17 release plus three
            # commits). A git source carries no crates.io checksum to vendor
            # against, so each checkout hash has to be recorded here, keyed
            # by the source URL as it appears in Cargo.lock (crane's
            # `outputHashes` format, unlike `buildRustPackage`'s
            # name-version keys). The wayland-backend entry covers
            # `wayland-sys` too (one repository, one fetch) and includes the
            # repository's `wayland-protocols` submodule. Bumping either rev
            # changes its hash and fails the build loudly, printing the one
            # it got -- it cannot drift out of sync quietly. Nothing else
            # in Cargo.lock comes from git.
            outputHashes = {
              "git+https://github.com/scoot-sh/smithay?rev=b65cbc5f6b1279e4f03aab950d7ee2a817f4ddfb#b65cbc5f6b1279e4f03aab950d7ee2a817f4ddfb" =
                "sha256-9+flWML4hGRNd4vsdGikC3wiDFM+Bp9GZALaAZty90w=";
              "git+https://github.com/scoot-sh/wayland-rs?rev=2e85192e25423423fe515f9c9066819883d8fe74#2e85192e25423423fe515f9c9066819883d8fe74" =
                "sha256-7fwo2QO9iSrbsozzjRz41Ju4Ys4TXt/UgP7TclzPtRg=";
            };
            strictDeps = true;
            # No test run in any crane derivation here, deliberately, for
            # two reasons. This workspace's release profile sets
            # `panic = "abort"`, which cargo ignores for test targets (a
            # test harness has to unwind), so `cargo test --release`
            # rebuilds the whole dependency tree a second time -- and on
            # Linux the tree it would rebuild includes Smithay. On top of
            # that the compositor's tests bind a real wayland socket and so
            # need a writable `$XDG_RUNTIME_DIR`, which the build sandbox
            # has no reason to provide. `nix build` is the path to a
            # binary; `cargo test` in `nix develop` is where the suite runs.
            doCheck = false;
          };

          # The `-lEGL` link injection, shared by every derivation below that
          # links it, so the flag string cannot drift between them. Cargo
          # hashes `RUSTFLAGS` into every unit's fingerprint: a dependency
          # artifact built without these flags can serve no package built
          # with them (and vice versa) -- cargo finds no fingerprint for the
          # differently-flagged units and recompiles the whole graph. So each
          # artifact below carries exactly the flags of the package builds
          # that consume it. (Measured on aarch64-linux: without this parity
          # a code-only `scoot` rebuild recompiled all 129 units.)
          eglRustflags = pkgs.lib.optionalString pkgs.stdenv.hostPlatform.isLinux (
            toString (
              map (arg: "-C link-arg=" + arg) [
                "-Wl,--push-state,--no-as-needed"
                "-lEGL"
                "-Wl,--pop-state"
              ]
            )
          );

          # The `-p`/feature selection, shared by each compositor dependency
          # artifact and the package builds over it, for the same reason:
          # cargo unifies features over the selected packages, so `-p scoot`
          # and a workspace-wide selection resolve shared crates (serde and
          # friends) to differently-featured, differently-hashed units, and
          # the package build recompiles that subgraph. Reading byte-identical
          # here on both sides is what makes the reuse real.
          scootArgs =
            features:
            "--locked -p scoot"
            + pkgs.lib.optionalString (features != [ ]) (
              " --features " + pkgs.lib.concatStringsSep "," features
            );

          # The compiled dependencies, as their own store paths -- one per
          # distinct (Cargo feature set, RUSTFLAGS) pair, two in all, and
          # why not fewer: cargo unifies features across the resolve, so the
          # flags above are why the compositor's set is separate from the
          # base set: `scoot` links libEGL,
          # while the client, the wallpaper and the bar link nothing beyond
          # what std links. The base set is shared by `scootbg` and
          # `scootbar` alike: scootbar's feature flags gate only its own
          # modules' code, and its one dependency-bearing flag (`icon-image`
          # → `png`) names a crate the base set already compiles for scootbg,
          # so every `.override` feature set reuses this same artifact --
          # up to the small subgraph whose unified features differ between
          # the workspace-wide selection here and a `-p` selection in the
          # package build (measured: 9--12 crates, seconds, in the serde and
          # wayland-client graphs; Smithay is recompiled in no package).
          # On Darwin the base set below is scoped to the crate that
          # builds there: the wallpaper and the bar refuse non-Linux
          # (`compile_error!` in `scootbg-mem`), so a workspace-wide check
          # would fail where today nothing compositor-shaped is ever
          # compiled.
          mkDeps =
            {
              pname,
              version,
              scope,
              withEglLink ? false,
            }:
            craneLib.buildDepsOnly (
              craneCommon
              // {
                # `buildDepsOnly` appends its own `-deps` suffix, so `scoot`
                # below lands as e.g. `scoot-deps-0.1.0`.
                inherit pname version;
                nativeBuildInputs = [ pkgs.pkg-config ];
                # The -sys build scripts probe and link these, whatever `-p`
                # scope the artifact is built for.
                buildInputs = pkgs.lib.optionals pkgs.stdenv.hostPlatform.isLinux (
                  import ./vm/compositor-deps.nix pkgs
                );
                cargoExtraArgs = scope;
                # Exactly the flags of the consuming package builds (see
                # `eglRustflags` above): present here if and only if present
                # there. Absent entirely when the consumers link nothing --
                # an empty string would do the same work, but absence keeps
                # `nix derivation show` honest about what the build sees.
                env = pkgs.lib.optionalAttrs withEglLink { RUSTFLAGS = eglRustflags; };
              }
            );
          # No `-p` scope on Linux: the whole workspace, so one artifact
          # covers every default package (Darwin scopes to the crates that
          # build there; see the comment above).
          depsBase = mkDeps {
            pname = "scoot-base";
            inherit version;
            scope = if pkgs.stdenv.hostPlatform.isDarwin then "--locked -p scoot" else "--locked";
          };
          # The compositor's own set: `-p scoot` at the default features
          # (byte-identical to the package build's selection via `scootArgs`)
          # with the link flags. A separate artifact from the base set
          # above, not a scope tweak of it: flags and scope both enter the
          # fingerprint, so sharing would recompile one side's graph inside
          # every build.
          depsScoot = mkDeps {
            pname = "scoot";
            inherit version;
            scope = scootArgs [ ];
            withEglLink = true;
          };
          # The look tool's own set: `-p scoot-look`, whose closure is
          # serde, toml and rustix only (no Smithay, no EGL flags) — a
          # separate artifact from the base set above, not a scope tweak
          # of it, for the same fingerprint reason. Builds everywhere
          # the crate does (Linux and Darwin alike: nothing
          # platform-specific links in).
          depsLook = mkDeps {
            pname = "scoot-look";
            inherit version;
            scope = "--locked -p scoot-look";
          };

          # Arguments shared by every package build below: sources plus the
          # lock the vendor step needs, with tests off for the reasons
          # above. Each package adds the one `version`,
          # its own `cargoArtifacts` (the dependency set matching its
          # features), its `-p` selection, and the inputs its own link step
          # needs.
          cranePackage = craneCommon;

          scoot = craneLib.buildPackage (
            cranePackage
            // {
              pname = "scoot";
              inherit version;
              cargoArtifacts = depsScoot;

              # Just this crate, not the whole workspace: `$out/bin` carries
              # only `scoot` (`scoot msg` is part of that binary, not a
              # second one). Without this, the build compiles the whole
              # workspace and ships binaries nothing installs (gh #172).
              # Byte-identical to the `depsScoot` selection via `scootArgs`
              # (see above): any drift recompiles the dependency graph.
              cargoExtraArgs = scootArgs [ ];

              # Read by CI (`ci.yml` asserts the feature pairs) and kept as
              # plain data: crane consumes the features through
              # `cargoExtraArgs` above, while `buildRustPackage` took them as
              # `cargoBuildFeatures` -- the name stays so existing readers
              # keep working.
              passthru.cargoBuildFeatures = [ ];
              passthru.cargoBuildNoDefaultFeatures = false;

              nativeBuildInputs = [
                pkgs.pkg-config
              ]
              ++ pkgs.lib.optionals pkgs.stdenv.hostPlatform.isLinux [ pkgs.makeBinaryWrapper ];
              # The same list the dev shell uses, Linux-only for the same reason:
              # nothing outside the compositor links against them. The dev shell's
              # LIBRARY_PATH hook below needs no counterpart here -- in a
              # derivation the stdenv cc wrapper puts every buildInput on the link
              # path through NIX_LDFLAGS, which is what those -sys crates' bare
              # -lfoo resolves against. Checked by building, not by assuming.
              buildInputs = pkgs.lib.optionals pkgs.stdenv.hostPlatform.isLinux (
                import ./vm/compositor-deps.nix pkgs
              );

              # Smithay reaches libEGL through `dlopen`, not a link-time
              # `DT_NEEDED`, so the cc wrapper's RUNPATH logic (correct for
              # `-lfoo` above) puts nothing in the RUNPATH for it -- and
              # `--renderer gpu` dies in Smithay's ffi with `Failed to load
              # LibEGL` before device enumeration ever runs (gh #177). Forced
              # the way nixpkgs' own niri package does it
              # (`pkgs/by-name/ni/niri/package.nix`: "Force linking with
              # libEGL ... so they can be discovered by `dlopen()`"):
              # `--no-as-needed -lEGL` lands libEGL.so.1 in `DT_NEEDED`, which
              # the loader resolves through the RUNPATH the cc wrapper builds
              # from `buildInputs` -- so the `dlopen` then finds the
              # already-loaded handle. No wrapper script and no
              # `LD_LIBRARY_PATH` leaking into every spawned client;
              # `readelf -d` shows the `NEEDED` entry, which is the audit. A
              # `postFixup` `patchelf --add-rpath` would do the same job with
              # a hand-computed store path; this reuses the wrapper's own
              # path computation instead of duplicating it.
              #
              # Deliberately derivation-only, never an in-tree `RUSTFLAGS` or
              # cargo config: CI's `ldd` gate asserts the plain `cargo build`
              # links no libEGL, and that gate must keep passing. The closure
              # always carries libglvnd, so this costs GPU-free operation
              # nothing: libEGL *loads* everywhere, and what fails on a
              # driverless box is device enumeration -- the designed startup
              # error, reached through the compositor's own pre-flight probe.
              #
              # Mesa's vendor ICDs are NOT bundled here: they come from the
              # host OS's OpenGL setup (on NixOS, `hardware.graphics`), the
              # standard nixpkgs pattern -- bundling Mesa would risk shadowing
              # the host's drivers (notably Asahi's) with wrong ones. So
              # `--renderer gpu` from this package needs an OS that provides
              # EGL drivers; see site/src/content/docs/start/install.md#which-build-do-i-need.
              #
              # Linux-only: these are GNU-ld flags and Apple's ld rejects
              # them (`ld: unknown option: --push-state`), and there is no
              # libEGL to link on Darwin anyway -- the compositor is cfg'd
              # out there, so nothing reaches EGL. (Upstream niri, where this
              # trick comes from, is Linux-only and never hits the question.)
              # Shared with every `buildDepsOnly` artifact that serves a
              # package built with these flags (see `eglRustflags` above).
              env.RUSTFLAGS = eglRustflags;

              # The workspace's release profile sets `strip = true`, and unlike
              # nixpkgs' cargo hook (which used to export
              # `CARGO_PROFILE_RELEASE_STRIP=false` and hand stripping to
              # stdenv, keeping the symbol table: 4,843,776 against 3,619,464
              # measured here) crane leaves the profile alone, so cargo
              # strips fully itself. `stripAllList` stays as the backstop for
              # whatever stdenv's fixup still finds.
              # (No `cargo-auditable` `.dep-v0` section anymore: that came
              # from the old hook's wrapper, not from the profile. Nothing
              # reads it -- no check asserts it -- so it is simply gone.)
              stripAllList = [ "bin" ];

              # `scoot-session`, the greeter-started systemd session launcher
              # (`resources/scoot-session`): beside the binary it launches, so
              # it finds `scoot` next to itself with no path baked in. A
              # direct store-path reference, not part of `src`'s fileset: the
              # script changes without rebuilding the Rust tree, and the tree
              # rebuilds without re-copying anything but this one file.
              postInstall = ''
                cp ${./resources/scoot-session} $out/bin/scoot-session
                chmod +x $out/bin/scoot-session
              '';

              # XWayland on `PATH` (Linux only): Smithay starts the server as
              # `Command::new("Xwayland")`, a `PATH` lookup and nothing else,
              # so a `--tty` login whose `PATH` lacks the binary would be a
              # Wayland-only session (logged loudly, never a failure). The
              # wrapper appends nixpkgs' Xwayland to `PATH` -- appends, so an
              # Xwayland already on the session's `PATH` (NixOS
              # `programs.xwayland.enable`) still wins -- which also means
              # every program the session starts sees that directory at the
              # end of its `PATH`: it holds `Xwayland` and nothing else.
              # `makeBinaryWrapper`, not the shell `makeWrapper`: a small
              # compiled `exec`, so `scoot` stays an ELF binary. The runtime
              # closure grows by Xwayland's own (344 MiB in all, measured on
              # x86_64-linux, of which everything but ~12 MiB is Xwayland's
              # closure). `ldd` shows no new library: the feature links
              # nothing new (pure-Rust `x11rb`). No wrapper on Darwin: there
              # is no X server, or compositor, there.
              #
              # And libgbm back in the RUNPATH, which is what makes the GPU
              # scanout tier reachable at all on a Nix host. The tier calls
              # libgbm through the in-tree stub's `dlopen("libgbm.so.1")`
              # (`crates/scoot/gbm-stub/gbm_stub.c`) -- deliberately, because
              # a `DT_NEEDED libgbm` is exactly what GPU-free operation
              # forbids and what CI's audit fails on. But the cc wrapper
              # builds the RUNPATH from `buildInputs` and `fixupPhase` then
              # runs `patchelf --shrink-rpath`, which drops every entry no
              # `DT_NEEDED` library resolves from -- so mesa-libgbm's lib
              # dir, a `buildInput` since the tier landed
              # (`vm/compositor-deps.nix`), was being stripped right back
              # out of the shipped binary. Measured on v0.6.21 aarch64: the
              # surviving RUNPATH named libinput, seatd, systemd (libudev),
              # pixman, libxkbcommon, libglvnd, glibc and libgcc -- one dir
              # per `DT_NEEDED` soname and nothing else, with libgbm,
              # libdrm, libdisplay-info and dbus all gone.
              #
              # The consequence was silent and total on NixOS, where the
              # loader has nowhere else to look: `/run/opengl-driver/lib`
              # carries the vendor ICDs and the gbm *backend*
              # (`gbm/dri_gbm.so`), never libgbm itself, and there is no
              # ld.so cache. Every `--tty` session took the CPU tier on
              # hardware with a working GPU -- `renderer chosen ... tier=cpu
              # reason=no-gbm` under `auto`, and under a forced `gpu` a
              # `GbmDevice::new` failure with `Function not implemented`,
              # which is the stub's own fail-closed `errno = ENOSYS` when
              # the `dlopen` returned NULL. Seen on an Asahi M2 running the
              # published flake (2026-10-31), where `--nested --renderer
              # gpu` reaches `GL Renderer: "Apple M2 (G14G B0)"` perfectly
              # well: EGL was never the broken half.
              #
              # The `-lEGL` injection above cannot be reused here (it works
              # by creating the very `DT_NEEDED` entry the no-GPU
              # requirement rules out), so this is the hand-computed store
              # path that comment calls the alternative -- and it has to run
              # after `fixupPhase`, which `postFixup` does. Not
              # `LD_LIBRARY_PATH` on a wrapper: RUNPATH is read by this
              # binary alone, while the variable would leak into every
              # client the compositor spawns and shadow each one's own
              # libgbm. It also keeps the override order right -- the loader
              # reads `LD_LIBRARY_PATH` ahead of `DT_RUNPATH`, so a host
              # libgbm still wins where one exists. No driver is shadowed by
              # this: libgbm loads the backend out of the host's own
              # `/run/opengl-driver/lib/gbm` at run time, which is why
              # nixpkgs' libgbm 26.1.3 drives this box's Mesa 26.2.2 backend
              # (`gbm_create_device` succeeds on `/dev/dri/renderD128` and
              # on the KMS node `card2`, backend `drm`).
              #
              # `pkgs.libgbm or pkgs.mesa` for the same reason
              # `vm/compositor-deps.nix` does it: gbm moved out of the mesa
              # attribute in newer nixpkgs.
              postFixup = pkgs.lib.optionalString pkgs.stdenv.hostPlatform.isLinux ''
                # Loud if the chosen attribute holds no libgbm at all:
                # `--add-rpath` would otherwise add a dead entry and hand back
                # exactly the silent CPU-tier session this block exists to
                # prevent. Both attributes are right for the pinned nixpkgs,
                # but consumers are told to point this flake's nixpkgs at
                # their own (site/src/content/docs/reference/nix.md), and no
                # CI run on a pinned rev can see that case.
                test -e ${pkgs.libgbm or pkgs.mesa}/lib/libgbm.so.1
                patchelf --add-rpath ${pkgs.libgbm or pkgs.mesa}/lib $out/bin/scoot

                wrapProgram $out/bin/scoot \
                  --suffix PATH : ${pkgs.lib.makeBinPath [ pkgs.xwayland ]}
              '';

              meta = {
                # Linux builds the whole compositor, so the crate's own
                # description is the honest one; on Darwin the compositor is
                # cfg'd out and the package is just `scoot msg` (see the
                # comment on `packages` above and README's Install section), so the
                # metadata says that instead of advertising a compositor macOS
                # never runs.
                description =
                  if pkgs.stdenv.hostPlatform.isDarwin then
                    "Remote-control client (`scoot msg`) for the scoot scrolling-tiling Wayland compositor"
                  else
                    crateDescription;
                homepage = "https://github.com/scoot-sh/scoot";
                license = pkgs.lib.licenses.mit;
                mainProgram = "scoot";
                platforms = pkgs.lib.platforms.linux ++ pkgs.lib.platforms.darwin;
              };
            }
          );

          # The wallpaper daemon, its own package (the
          # `scoot` package stays `scoot` only): `-p scootbg` puts just the
          # one binary in `$out/bin`. Pure Rust on the `linux_raw` rustix
          # backend, so, like the client inside `scoot`, nothing to probe or
          # link beyond what std links
          # (https://linear.app/yackey-labs/issue/YAC-1095 §9).
          # Linux only: it is a Wayland client that never runs on a Mac,
          # and does not build there, so no Darwin package is offered.
          scootbg = craneLib.buildPackage (
            cranePackage
            // {
              pname = "scootbg";
              inherit version;
              cargoArtifacts = depsBase;
              cargoExtraArgs = "--locked -p scootbg";
              passthru.cargoBuildFeatures = [ ];
              # Same strip backstop and no other inputs as the package above.
              stripAllList = [ "bin" ];
              # `curl` on `PATH` for runtime downloads: `fetch.rs` spawns
              # `curl` by name, so a session `PATH` without it (a minimal
              # NixOS, a container) would fail every URL download loudly
              # (`FetchError::Spawn`). The wrapper appends nixpkgs' curl to
              # `PATH` -- appends, so a `curl` already on the session's
              # `PATH` still wins, and a `scootbg` from anywhere else keeps
              # its plain `PATH` lookup. `makeBinaryWrapper`, not the shell
              # `makeWrapper`, like the Xwayland wrapper below: `scootbg`
              # stays an ELF binary. No new linkage either way -- `curl`
              # is spawned, never linked.
              nativeBuildInputs = [ pkgs.makeBinaryWrapper ];
              postFixup = ''
                wrapProgram $out/bin/scootbg \
                  --suffix PATH : ${pkgs.lib.makeBinPath [ pkgs.curl ]}
              '';
              meta = {
                description = scootbgDescription;
                homepage = "https://github.com/scoot-sh/scoot";
                license = pkgs.lib.licenses.mit;
                mainProgram = "scootbg";
                platforms = pkgs.lib.platforms.linux;
              };
            }
          );

          # The look format tool, its own package (the `scoot` package
          # stays `scoot` only): `-p scoot-look` puts just the one binary
          # in `$out/bin`. Pure Rust with no Smithay in its closure, so
          # this is what the look catalog derivations run at build time
          # — never the whole compositor. Builds on every system (the
          # crate builds on macOS beside `scoot-core`, per the design's
          # section 3.3), so unlike `scootbg` this is no Linux-only
          # package.
          scoot-look = craneLib.buildPackage (
            cranePackage
            // {
              pname = "scoot-look";
              inherit version;
              cargoArtifacts = depsLook;
              cargoExtraArgs = "--locked -p scoot-look";
              passthru.cargoBuildFeatures = [ ];
              # Same strip backstop and no other inputs as the packages
              # above: nothing to probe or link beyond what std links.
              stripAllList = [ "bin" ];
              meta = {
                description =
                  (builtins.fromTOML (builtins.readFile ./crates/scoot-look/Cargo.toml)).package.description;
                homepage = "https://github.com/scoot-sh/scoot";
                license = pkgs.lib.licenses.mit;
                mainProgram = "scoot-look";
                platforms = pkgs.lib.platforms.linux ++ pkgs.lib.platforms.darwin;
              };
            }
          );

          # The status bar, the same shape as scootbg (Linux only, one
          # binary, nothing linked beyond what std links, no font in its
          # closure), in its own file so that its Cargo features are
          # `callPackage` arguments and a build with other modules is an
          # `.override` (see nix/scootbar.nix). Shares the base dependency
          # artifact (see `mkDeps` above for why every feature set can).
          scootbar = pkgs.callPackage ./nix/scootbar.nix {
            inherit version;
            inherit craneLib;
            inherit (craneCommon)
              src
              cargoLock
              outputHashes
              strictDeps
              doCheck
              ;
            cargoArtifacts = depsBase;
            description = scootbarDescription;
          };

          # The launcher, the same shape as the bar (Linux only, one
          # binary, nothing linked beyond std's and libxkbcommon, no
          # font in its closure), in its own file so that its Cargo
          # features are `callPackage` arguments and a different build
          # is an `.override` (see nix/scootlaunch.nix). Shares the
          # base dependency artifact (see `mkDeps`).
          scootlaunch = pkgs.callPackage ./nix/scootlaunch.nix {
            inherit version;
            inherit craneLib;
            inherit (craneCommon)
              src
              cargoLock
              outputHashes
              strictDeps
              doCheck
              ;
            cargoArtifacts = depsBase;
            description = scootlaunchDescription;
          };

          # The notification daemon, the same shape as the bar (Linux
          # only, one binary, nothing linked beyond what std links, no
          # font in its closure), in its own file so that its Cargo
          # features are `callPackage` arguments and a different build
          # is an `.override` (see nix/scootnotify.nix). Shares the
          # base dependency artifact (see `mkDeps`).
          scootnotify = pkgs.callPackage ./nix/scootnotify.nix {
            inherit version;
            inherit craneLib;
            inherit (craneCommon)
              src
              cargoLock
              outputHashes
              strictDeps
              doCheck
              ;
            cargoArtifacts = depsBase;
            description = scootnotifyDescription;
          };

          # The screen locker (Linux only, one binary, libxkbcommon and
          # libpam past std's), in its own file as the other shell apps
          # (see nix/scootlock.nix). Shares the base dependency artifact
          # (see `mkDeps`).
          scootlock = pkgs.callPackage ./nix/scootlock.nix {
            inherit version;
            inherit craneLib;
            inherit (craneCommon)
              src
              cargoLock
              outputHashes
              strictDeps
              doCheck
              ;
            cargoArtifacts = depsBase;
            description = scootlockDescription;
          };

          # The greeter for greetd (Linux only, one binary, libxkbcommon
          # past std's), in its own file as the other shell apps (see
          # nix/scootgreet.nix). Shares the base dependency artifact (see
          # `mkDeps`). `programs.scootgreet` writes its two scripts.
          scootgreet = pkgs.callPackage ./nix/scootgreet.nix {
            inherit version;
            inherit craneLib;
            inherit (craneCommon)
              src
              cargoLock
              outputHashes
              strictDeps
              doCheck
              ;
            cargoArtifacts = depsBase;
            description = scootgreetDescription;
          };

          # The GlobalShortcuts portal backend, the same shape as the
          # notification daemon (Linux only, one binary, nothing linked
          # beyond what std links), in its own file so that its Cargo
          # features are `callPackage` arguments and a different build
          # is an `.override`
          # (see nix/scoot-globalshortcuts-portal.nix). Shares the
          # base dependency artifact (see `mkDeps`).
          scoot-globalshortcuts-portal = pkgs.callPackage ./nix/scoot-globalshortcuts-portal.nix {
            inherit version;
            inherit craneLib;
            inherit (craneCommon)
              src
              cargoLock
              outputHashes
              strictDeps
              doCheck
              ;
            cargoArtifacts = depsBase;
            description = portalDescription;
          };

          # One compositor build: `scoot` above, over the dependency artifact
          # compiled with the same default features (see `mkDeps`). The
          # CPU-only minimal build is cargo-only
          # (`cargo build --no-default-features`); there is no published
          # minimal Nix package and no `-xwayland` suffixed packages: the
          # single `scoot` carries XWayland compiled in with the binary on
          # `PATH` via the wrapper above.
          blood = (bloodApps pkgs).packages;
        in
        {
          # On Linux the compositor, on Darwin the client-only build (`scoot
          # msg` drives a compositor elsewhere).
          default = blood.scoot;
        }
        # The programs, written in Blood (nix/blood-apps.nix, blood/PACKAGE.md),
        # each with its name before they were the default ones beside it:
        # `scoot-blood` is `scoot`. On Darwin scoot and scoot-look alone.
        // blood
        // pkgs.lib.mapAttrs' (name: pkgs.lib.nameValuePair "${name}-blood") blood
        # Those written in Rust before, for one more release.
        // {
          scoot-rust = scoot;
          scoot-look-rust = scoot-look;
        }
        // pkgs.lib.optionalAttrs (pkgs.stdenv.hostPlatform.system == "x86_64-linux") {
          # The docs site (site/, nix/docs-site.nix): Astro Starlight over
          # pnpm, built offline with hash-pinned dependencies. x86_64-linux
          # only: the pnpm deps hashes are that system's, and fetchPnpmDeps
          # vendors a different tree on aarch64 and Darwin, so the package
          # declares that one platform and is not offered elsewhere.
          # It serves the design lab (lab/, nix/design-lab.nix, its own
          # derivation) at /lab/; `.#docs-site.lab` builds the lab alone.
          # It declares the Unsplash License of the evergreen screenshots
          # it shows (NOTICE), which nixpkgs counts unfree, so it is built
          # from a package set that allows that one licence and nothing
          # else (nix/lib/allow-unsplash-only.nix): `nix build .#docs-site`
          # and `nix flake check` need no `allowUnfree`. Every other output
          # stays on `pkgs`, nixpkgs' default config.
          docs-site =
            let
              docsPkgs = import nixpkgs {
                localSystem = pkgs.stdenv.hostPlatform.system;
                overlays = [ ];
                config.allowUnfreePredicate = import ./nix/lib/allow-unsplash-only.nix {
                  inherit (pkgs) lib;
                };
              };
            in
            docsPkgs.callPackage ./nix/docs-site.nix {
              design-lab = docsPkgs.callPackage ./nix/design-lab.nix { };
            };
        }
        // pkgs.lib.optionalAttrs pkgs.stdenv.hostPlatform.isLinux {
          scootbg-rust = scootbg;
          scootbar-rust = scootbar;
          scootlaunch-rust = scootlaunch;
          scootnotify-rust = scootnotify;
          scootlock-rust = scootlock;
          scootgreet-rust = scootgreet;
          scoot-globalshortcuts-portal-rust = scoot-globalshortcuts-portal;
          # The desktop profile's default cursor theme (Mocu white plus
          # Mocu-Black), built from the vendored SVGs scoot also draws
          # as its built-in cursors (see nix/mocu-cursor-theme.nix).
          mocu-cursor-theme = pkgs.callPackage ./nix/mocu-cursor-theme.nix { };
          # scootbar with a nixpkgs font as its default `--font`, so
          # `nix run .#scootbar-demo` shows a clock on a box with no font
          # where the bar looks; a separate output so `scootbar` never
          # carries one (see nix/scootbar-demo.nix).
          scootbar-demo = pkgs.callPackage ./nix/scootbar-demo.nix { inherit (blood) scootbar; };
          # `nix run .#promo`: the promo screenshots and clips, shot in a
          # NixOS VM (see nix/promo.nix).
          promo = pkgs.callPackage ./nix/promo.nix {
            binaries = [
              blood.scoot
              blood.scoot-look
              blood.scootbg
              blood.scootbar
              blood.scootnotify
              blood.scootlaunch
              blood.scootlock
            ];
          };
          # Every program under one roof.
          scoot-blood-all = (bloodApps pkgs).all;
        }
      );

      # So `nix run . -- --headless -- foot` and `nix run . -- msg windows`
      # work, `nix run .#scoot -- --headless --xwayland -- xterm` the XWayland
      # one (Linux only, Xwayland on `PATH` via the wrapper),
      # `nix run .#scootbar -- daemon --font
      # F` the bar and `nix run .#scootbar-demo` the bar with a font (Linux
      # only). Each `mainProgram` would resolve
      # without the explicit naming; keeping it explicit rather than implied.
      apps = forEach (
        pkgs:
        {
          default = {
            type = "app";
            program = pkgs.lib.getExe self.packages.${pkgs.stdenv.hostPlatform.system}.default;
          };
        }
        # `nix run .#scoot-blood -- --headless -- foot`: each program in Blood.
        //
          nixpkgs.lib.mapAttrs
            (_: p: {
              type = "app";
              program = pkgs.lib.getExe p;
            })
            (
              nixpkgs.lib.filterAttrs (
                name: _: nixpkgs.lib.hasSuffix "-blood" name
              ) self.packages.${pkgs.stdenv.hostPlatform.system}
            )
        // nixpkgs.lib.optionalAttrs pkgs.stdenv.hostPlatform.isLinux {
          scootbar = {
            type = "app";
            program = pkgs.lib.getExe self.packages.${pkgs.stdenv.hostPlatform.system}.scootbar;
          };
          scootbar-demo = {
            type = "app";
            program = pkgs.lib.getExe self.packages.${pkgs.stdenv.hostPlatform.system}.scootbar-demo;
          };
          promo = {
            type = "app";
            program = pkgs.lib.getExe self.packages.${pkgs.stdenv.hostPlatform.system}.promo;
          };
        }
      );

      # The contents live in nix/dev-shell.nix, shared with devenv.nix, so
      # `nix develop` and `devenv shell` cannot drift apart. Beyond the
      # toolchain and the compositor's libraries they carry the smoke test's
      # tools, the `soft-egl` wrapper for the GLES tests, and an
      # `$XDG_RUNTIME_DIR` and a UTF-8 `LANG` for boxes that set neither --
      # all in the VM's system closure too, so entering it there fetches
      # nothing new (the `soft-egl` script is a trivial local build).
      devShells = forEach (
        pkgs:
        let
          dev = import ./nix/dev-shell.nix pkgs;
        in
        rec {
          default = pkgs.mkShell {
            nativeBuildInputs =
              dev.toolchain
              ++ dev.extras
              # Not on Linux: the VM's system closure deliberately drops
              # rust-analyzer to keep erofs packing fast, and `nix develop` there
              # should stay a subset of that closure -- nothing new to fetch.
              ++ pkgs.lib.optional pkgs.stdenv.hostPlatform.isDarwin pkgs.rust-analyzer;
            # The compositor's C dependencies exist only on Linux; the core, the
            # IPC crate and the `scoot msg` client build anywhere.
            buildInputs = dev.compositorDeps;

            # `nix develop`'s setup hooks already add -L for every buildInput, so
            # this shellHook only matters inside the dev shell itself: a couple
            # of the compositor's -sys crates (xkbcommon-sys, pixman-sys) probe
            # via pkg-config for cflags but link with a bare -lfoo, which has
            # nothing to find on NixOS without an explicit LIBRARY_PATH. (The
            # VM's system profile hits the same gap outside any dev shell --
            # that's fixed separately, in configuration.nix.)
            #
            # `LD_LIBRARY_PATH` is a separate problem from `LIBRARY_PATH` above,
            # and only libglvnd goes on it. `LIBRARY_PATH` is link time; Smithay
            # **dlopens** `libEGL.so.1` at *run* time, and a plain `cargo build`
            # deliberately links no libEGL at all (CI's `ldd` gate asserts that,
            # and the package instead link-injects `-lEGL` by derivation-only
            # RUSTFLAGS -- see `packages.scoot` above). NixOS has no global
            # `libEGL.so.1`: `/run/opengl-driver/lib` carries the vendor ICD
            # (`libEGL_mesa.so`), not the dispatch library. So without this, two
            # tests that reach EGL (`render::gles::tests::
            # libegl_loads_where_the_suite_runs` and `render::tests::
            # a_capture_covers_the_whole_target_at_the_backends_own_size`) fail
            # in `nix develop` on any NixOS host -- found on the Asahi M2,
            # 2026-09-21, where `cargo nextest run --workspace` was 2-red for
            # this reason alone while the dev VM stayed green (its *system*
            # profile supplies the path, per configuration.nix) and CI stayed
            # green (it resolves a software EGL).
            #
            # Only libglvnd, never the whole `compositor-deps` list: that list
            # includes `libgbm`/`mesa`, and putting nixpkgs' Mesa ahead of the
            # host's on `LD_LIBRARY_PATH` is the same driver-shadowing hazard
            # `packages.scoot` refuses to risk by bundling ICDs. libglvnd is the
            # vendor-neutral dispatch; it finds the host's real driver through
            # `/run/opengl-driver`, so it shadows no *driver* -- verified live on
            # Asahi, where a `gles` run through this path reaches
            # `GL Renderer: "Apple M2 (G14G B0)"`.
            #
            # It is not, however, true that it shadows *nothing*: glibc resolves
            # `LD_LIBRARY_PATH` ahead of `DT_RUNPATH`, and the export is
            # inherited by every child of the shell, so a GL app launched from
            # `nix develop` (a client the compositor spawns included) gets this
            # libglvnd rather than its own pinned one. That is the same
            # "`LD_LIBRARY_PATH` leaking into every spawned client" the package
            # itself avoids. Accepted here and only here: glvnd's ABI is stable,
            # this is a dev shell rather than anything shipped, and the
            # alternative is a test suite that cannot run on a NixOS host.
            shellHook =
              pkgs.lib.optionalString pkgs.stdenv.hostPlatform.isLinux ''
                export LIBRARY_PATH="''${LIBRARY_PATH:+$LIBRARY_PATH:}${dev.libraryPath}"
                export LD_LIBRARY_PATH="''${LD_LIBRARY_PATH:+$LD_LIBRARY_PATH:}${dev.ldLibraryPath}"
                ${dev.xdgRuntimeDirHook}
                ${dev.localeHook}
              ''
              # Opt-in, every platform kache builds on (nix/dev-shell.nix).
              + dev.kacheHook;
          };

          # `nix develop .#blood`: the same shell with the Blood compiler, for
          # `blood/`. A shell of its own, so that nobody who builds the Rust,
          # CI included, fetches a compiler for it. `scripts/update-blood` moves
          # it to a newer release.
          blood = pkgs.mkShell {
            inputsFrom = [ default ];
            nativeBuildInputs = [
              (pkgs.callPackage ./nix/blood.nix { })
              bloodtest.packages.${pkgs.stdenv.hostPlatform.system}.default
              # Its sha256sum uses the processor's own instructions, the
              # shell's plain one does not: a third of `blood-build`'s time.
              pkgs.coreutils-full
            ];
            SCOOT_TEST_FONTS = (bloodApps pkgs).testFonts;
            # /tmp, as a socket's path has 107 bytes at most: nix develop's own
            # folder is too long for the tests'.
            # What Blood compiled is shared by all checkouts, and Blood keeps it
            # to this many GB. Each checkout's store is trimmed by the script.
            BLOOD_CACHE_MAX_GB = "2";
            shellHook = ''
              export TMPDIR=/tmp
              bash ${./scripts/blood-trim} > /dev/null 2>&1 || true
            '';
          };
        }
        # Only what Blood's programs and their tests take, for CI's blood job:
        # a tenth of the shell above.
        // pkgs.lib.optionalAttrs pkgs.stdenv.hostPlatform.isLinux {
          blood-ci = (bloodApps pkgs).shell;
        }
      );

      # Look packs: a directory whose subdirectories are source looks,
      # for `programs.scoot.looks` (see nix/look-catalog.nix). A plain
      # path, so a pack evaluates nothing. `nix flake check` prints
      # `unknown flake output 'lookPacks'` for it: expected (Nix has no
      # schema for the name) and harmless. `shipped` is scoot's own looks,
      # also the in-repo example of the layout.
      lookPacks.shipped = ./looks;

      # `pkgs.scoot` and (Linux only, where they build)
      # `pkgs.scootbg` and `pkgs.scootbar`: this flake's own builds, the
      # same derivations as `packages`, so an overlay user runs exactly
      # what the flake ships -- scoot and scootbg from one revision, the
      # `apply-config` pair matched -- and builds nothing twice. Not rebuilt against the
      # consumer's nixpkgs (`final.rustPlatform`): that would tie the
      # build to whatever Rust their nixpkgs carries (this workspace needs
      # edition 2024) and split the pinned pair. With it applied, the
      # modules below default `package` and `wallpaper.package` to these,
      # so a direct-module user needs no hand-set package. A system this
      # flake does not build for gets nothing rather than an eval error.
      overlays.default =
        final: prev:
        let
          built = self.packages.${prev.stdenv.hostPlatform.system} or { };
        in
        nixpkgs.lib.getAttrs (builtins.filter (name: built ? ${name}) [
          "scoot"
          "scoot-look"
          "scootbg"
          "mocu-cursor-theme"
          # Not `scootbar-demo`: a demo to run, not a package to build on
          # (it is scootbar plus a font a system's own font setup provides).
          "scootbar"
          "scootlaunch"
          "scootnotify"
          "scootlock"
          "scootgreet"
          "scoot-globalshortcuts-portal"
        ]) built
        # `pkgs.scoot-blood` and so on: the names these programs had before.
        // nixpkgs.lib.filterAttrs (name: _: nixpkgs.lib.hasSuffix "-blood" name) built
        # The add-on looks (addons/looks/, nix/look-addon.nix): looks whose
        # wallpaper is not free, outside scoot's own catalog. Built from the
        # consumer's package set, so their `allowUnfree` decides; never in
        # `packages` (see nix/look-addon.nix). Nothing installs one unless
        # asked to.
        // {
          scoot-look-evergreen = final.callPackage ./nix/look-addon.nix { look = "evergreen"; };
        };

      # `programs.scoot`: a home-manager module (per-user config file,
      # session script hook, portals.conf install) and a NixOS module
      # (system package + opt-in login-screen session entry). Split the
      # way they are because the config file is per-user while session
      # wiring is system-level -- most compositors ship both, thin.
      # Each wrapper below is `mkDefault`s for `package` and
      # `wallpaper.package` over the pure module in `nix/modules/`: the
      # flake's own builds (the same per-system defaults as `packages`)
      # are injected here, whether or not the overlay is applied, and an
      # explicit setting still wins -- except on Darwin on the HM side
      # (see below). See site/src/content/docs/desktop/index.md.
      homeModules =
        let
          hmWrapper =
            { pkgs, config, ... }:
            let
              built = builtFor { inherit pkgs config; };
              # The launcher's menu behind `desktop.launcher.daemon`,
              # but only while it names scootlaunch (the default): the
              # flake's own build on every menu default that follows the
              # daemon, null where it does not build (Darwin). With
              # `daemon = "fuzzel"` no definition lands here and the pure
              # module's nixpkgs fuzzel stands -- the one-line escape
              # hatch keeps working for flake consumers too. Without
              # either the slots refuse loudly naming the fix, the way
              # every Linux-only tool does.
              scootlaunchMenu = nixpkgs.lib.mkIf (
                config.programs.scoot.desktop.launcher.daemon == "scootlaunch"
              ) (nixpkgs.lib.mkDefault (built.scootlaunch or null));
              # The notification daemon behind
              # `desktop.notifications.daemon`, but only while it names
              # scootnotify (the default): the flake's own build,
              # null where it does not build (Darwin). With
              # `daemon = "mako"` no definition lands here and the pure
              # module's lean mako stands -- the one-line escape hatch
              # keeps working for flake consumers too. Without either
              # the slot refuses loudly naming the fix, the way every
              # Linux-only tool does.
              scootnotifyDaemon = nixpkgs.lib.mkIf (
                config.programs.scoot.desktop.notifications.daemon == "scootnotify"
              ) (nixpkgs.lib.mkDefault (built.scootnotify or null));
              # The locker behind `desktop.idle.lock.daemon`, but only
              # while it names scootlock (the default): the flake's own
              # build, null where it does not build (Darwin). With a
              # swaylock daemon no definition lands here and the pure
              # module's nixpkgs swaylock stands.
              scootlockLocker = nixpkgs.lib.mkIf (config.programs.scoot.desktop.idle.lock.daemon == "scootlock") (
                nixpkgs.lib.mkDefault (built.scootlock or null)
              );
            in
            {
              imports = [
                ./nix/modules/home.nix
                ./nix/modules/blood.nix
              ];
              # The flake's own `scoot` build: on Darwin that package is
              # client-only (`scoot msg` drives a remote session), so the
              # default is honest there too. The macOS use in
              # site/src/content/docs/start/install.md is config management
              # (the config edited here deploys to a Linux box), which a
              # files-only setup also serves -- but the default now installs
              # the client rather than nothing.
              programs.scoot.package = nixpkgs.lib.mkDefault (built.default or null);
              # The look catalog's render binary: the flake's own
              # `scoot-look` build, beside `package` above.
              programs.scoot.lookPackage = nixpkgs.lib.mkDefault (built.scoot-look or null);
              # scootbg is Linux-only: null elsewhere (and on Darwin a
              # `[wallpaper]` renders as written, for the Linux box).
              programs.scoot.wallpaper.package = nixpkgs.lib.mkDefault (built.scootbg or null);
              programs.scoot.desktop.launcher.package = scootlaunchMenu;
              programs.scoot.desktop.clipboard.menuPackage = scootlaunchMenu;
              programs.scoot.desktop.apps.network.menuPackage = scootlaunchMenu;
              programs.scoot.desktop.apps.bluetooth.menuPackage = scootlaunchMenu;
              programs.scoot.desktop.capture.menuPackage = scootlaunchMenu;
              programs.scoot.desktop.notifications.package = scootnotifyDaemon;
              programs.scootnotify.package = nixpkgs.lib.mkDefault (built.scootnotify or null);
              programs.scoot.desktop.idle.lock.package = scootlockLocker;
            };
        in
        {
          default = hmWrapper;
          scoot = hmWrapper;
          # `programs.scootbar` (nix/modules/scootbar-home.nix): its own
          # module, not part of `default`, so importing scoot's changes
          # nothing about the bar. The flake's build is `mkDefault`, as
          # above; null where it does not build (Darwin), where enabling
          # the option is then refused by name.
          scootbar =
            { pkgs, config, ... }:
            {
              imports = [
                ./nix/modules/scootbar-home.nix
                ./nix/modules/blood.nix
              ];
              programs.scootbar.package = nixpkgs.lib.mkDefault (
                (builtFor { inherit pkgs config; }).scootbar or null
              );
            };
          # `programs.scootlaunch` (nix/modules/scootlaunch-home.nix):
          # its own module, not part of `default`, so importing scoot's
          # changes nothing about the launcher. The flake's build is
          # `mkDefault`, as above; null where it does not build
          # (Darwin), where enabling the option is then refused by name.
          scootlaunch =
            { pkgs, config, ... }:
            {
              imports = [
                ./nix/modules/scootlaunch-home.nix
                ./nix/modules/blood.nix
              ];
              programs.scootlaunch.package = nixpkgs.lib.mkDefault (
                (builtFor { inherit pkgs config; }).scootlaunch or null
              );
            };
          # `programs.scootnotify` (nix/modules/scootnotify-home.nix):
          # also imported by the profile (`default`), so an explicit
          # import beside it merges harmlessly (same file). The flake's
          # build is `mkDefault`, as above; null where it does not
          # build (Darwin), where enabling the option is then refused
          # by name.
          scootnotify =
            { pkgs, config, ... }:
            {
              imports = [
                ./nix/modules/scootnotify-home.nix
                ./nix/modules/blood.nix
              ];
              programs.scootnotify.package = nixpkgs.lib.mkDefault (
                (builtFor { inherit pkgs config; }).scootnotify or null
              );
            };
          # `programs.scoot-globalshortcuts-portal`
          # (nix/modules/scoot-globalshortcuts-portal-home.nix): its own
          # module, not part of `default`. The flake's build is
          # `mkDefault`, as above; null where it does not build
          # (Darwin), where enabling the option is then refused by name.
          scoot-globalshortcuts-portal =
            { pkgs, config, ... }:
            {
              imports = [
                ./nix/modules/scoot-globalshortcuts-portal-home.nix
                ./nix/modules/blood.nix
              ];
              programs.scoot-globalshortcuts-portal.package = nixpkgs.lib.mkDefault (
                (builtFor { inherit pkgs config; }).scoot-globalshortcuts-portal or null
              );
            };
        };

      # Home-manager modules (`homeModules.*`): the only spelling. There is
      # no `homeManagerModules` alias: it was removed clean in 2026-10-06
      # (breaking), per the sole-user-no-compat rule.
      nixosModules =
        let
          osWrapper =
            { pkgs, config, ... }:
            let
              built = builtFor { inherit pkgs config; };
              # The launcher's menu behind `desktop.launcher.daemon`,
              # but only while it names scootlaunch (the default): the
              # flake's own build on every menu default that follows the
              # daemon. With `daemon = "fuzzel"` no definition lands here
              # and the pure module's nixpkgs fuzzel stands.
              scootlaunchMenu = nixpkgs.lib.mkIf (
                config.programs.scoot.desktop.launcher.daemon == "scootlaunch"
              ) (nixpkgs.lib.mkDefault (built.scootlaunch or null));
              # The notification daemon behind
              # `desktop.notifications.daemon`, but only while it names
              # scootnotify (the default): the flake's own build. With
              # `daemon = "mako"` no definition lands here and the pure
              # module's lean mako stands.
              scootnotifyDaemon = nixpkgs.lib.mkIf (
                config.programs.scoot.desktop.notifications.daemon == "scootnotify"
              ) (nixpkgs.lib.mkDefault (built.scootnotify or null));
              # The locker behind `desktop.idle.lock.daemon`, only while
              # it names scootlock: the flake's own build.
              scootlockLocker = nixpkgs.lib.mkIf (config.programs.scoot.desktop.idle.lock.daemon == "scootlock") (
                nixpkgs.lib.mkDefault (built.scootlock or null)
              );
            in
            {
              imports = [
                ./nix/modules/nixos.nix
                ./nix/modules/blood.nix
              ];
              programs.scoot.package = nixpkgs.lib.mkDefault (built.default or null);
              # The login screen behind `greeter.enable` (the profile
              # imports `programs.scootgreet`): the flake's
              # own build.
              programs.scootgreet.package = nixpkgs.lib.mkDefault (built.scootgreet or null);
              # The look catalog's render binary: the flake's own
              # `scoot-look` build, beside `package` above.
              programs.scoot.lookPackage = nixpkgs.lib.mkDefault (built.scoot-look or null);
              programs.scoot.wallpaper.package = nixpkgs.lib.mkDefault (built.scootbg or null);
              programs.scoot.desktop.launcher.package = scootlaunchMenu;
              programs.scoot.desktop.clipboard.menuPackage = scootlaunchMenu;
              programs.scoot.desktop.apps.network.menuPackage = scootlaunchMenu;
              programs.scoot.desktop.apps.bluetooth.menuPackage = scootlaunchMenu;
              programs.scoot.desktop.capture.menuPackage = scootlaunchMenu;
              programs.scoot.desktop.notifications.package = scootnotifyDaemon;
              programs.scootnotify.package = nixpkgs.lib.mkDefault (built.scootnotify or null);
              programs.scoot.desktop.idle.lock.package = scootlockLocker;
            };
        in
        {
          default = osWrapper;
          scoot = osWrapper;
          # `programs.scootbar` (nix/modules/scootbar-nixos.nix), as the
          # home-manager one: separate from `default`.
          scootbar =
            { pkgs, config, ... }:
            {
              imports = [
                ./nix/modules/scootbar-nixos.nix
                ./nix/modules/blood.nix
              ];
              programs.scootbar.package = nixpkgs.lib.mkDefault (
                (builtFor { inherit pkgs config; }).scootbar or null
              );
            };
          # `programs.scootlaunch` (nix/modules/scootlaunch-nixos.nix),
          # as the home-manager one: separate from `default`.
          scootlaunch =
            { pkgs, config, ... }:
            {
              imports = [
                ./nix/modules/scootlaunch-nixos.nix
                ./nix/modules/blood.nix
              ];
              programs.scootlaunch.package = nixpkgs.lib.mkDefault (
                (builtFor { inherit pkgs config; }).scootlaunch or null
              );
            };
          # `programs.scootnotify` (nix/modules/scootnotify-nixos.nix),
          # as the home-manager one: also imported by the profile.
          scootnotify =
            { pkgs, config, ... }:
            {
              imports = [
                ./nix/modules/scootnotify-nixos.nix
                ./nix/modules/blood.nix
              ];
              programs.scootnotify.package = nixpkgs.lib.mkDefault (
                (builtFor { inherit pkgs config; }).scootnotify or null
              );
            };
          # `programs.scootgreet` (nix/modules/scootgreet-nixos.nix): the
          # greeter on its own, without the scoot profile (which imports
          # it too). NixOS only: a login screen is system-wide.
          scootgreet =
            { pkgs, config, ... }:
            {
              imports = [
                ./nix/modules/scootgreet-nixos.nix
                ./nix/modules/blood.nix
              ];
              programs.scootgreet.package = nixpkgs.lib.mkDefault (
                (builtFor { inherit pkgs config; }).scootgreet or null
              );
            };
          # `programs.scoot-globalshortcuts-portal`
          # (nix/modules/scoot-globalshortcuts-portal-nixos.nix), as the
          # home-manager one: separate from `default`.
          scoot-globalshortcuts-portal =
            { pkgs, config, ... }:
            {
              imports = [
                ./nix/modules/scoot-globalshortcuts-portal-nixos.nix
                ./nix/modules/blood.nix
              ];
              programs.scoot-globalshortcuts-portal.package = nixpkgs.lib.mkDefault (
                (builtFor { inherit pkgs config; }).scoot-globalshortcuts-portal or null
              );
            };
        };

      # Hermetic module checks (see nix/tests.nix): standalone
      # evalModules + rendered-file content assertions. Eval-time Nix,
      # so no benchmark applies -- nothing here runs per-event or
      # per-frame; it runs once per `nix flake check`.
      checks = forEach (
        pkgs:
        {
          scoot-modules = pkgs.callPackage ./nix/tests.nix {
            # The flake's own wrappers, overlay and packages, so the checks
            # cover what a flake consumer imports, not just the pure modules;
            # and aarch64-darwin's package set, evaluated (never built) to
            # prove a macOS home-manager config with a `[wallpaper]` table
            # evaluates (the Linux-only idle tools stay null there, refused
            # loudly if the policy is enabled).
            flake = {
              inherit (self)
                overlays
                packages
                homeModules
                nixosModules
                ;
              homeModule = self.homeModules.scoot;
              nixosModule = self.nixosModules.scoot;
            };
            darwinPkgs = nixpkgs.legacyPackages.aarch64-darwin;
          };
        }
        // nixpkgs.lib.optionalAttrs (nixpkgs.lib.meta.availableOn pkgs.stdenv.hostPlatform pkgs.kache) {
          # The dev shell's opt-in kache config names only keys kache reads
          # (nix/kache-config-check.nix): kache ignores unknown keys silently.
          kache-config = pkgs.callPackage ./nix/kache-config-check.nix { };
        }
        // nixpkgs.lib.optionalAttrs pkgs.stdenv.hostPlatform.isDarwin {
          # The client in Blood against the one in Rust (nix/scoot-client-check.nix).
          scoot-client = pkgs.callPackage ./nix/scoot-client-check.nix {
            rust = self.packages.aarch64-darwin.scoot-rust;
            blood = self.packages.aarch64-darwin.scoot-blood;
          };
        }
        // nixpkgs.lib.optionalAttrs pkgs.stdenv.hostPlatform.isLinux {
          # The scootbar modules (nix/scootbar-tests.nix): evaluated with and
          # without Stylix, and the rendered file run through the real bar.
          scootbar-modules = pkgs.callPackage ./nix/scootbar-tests.nix {
            inherit (self.packages.${pkgs.stdenv.hostPlatform.system}) scootbar;
            scootLook = self.packages.${pkgs.stdenv.hostPlatform.system}.scoot-look;
            homeModule = self.homeModules.scootbar;
            nixosModule = self.nixosModules.scootbar;
          };
          # The switch to the programs in Blood (nix/blood-tests.nix), evaluated,
          # also as a Mac has it.
          blood-switch = pkgs.callPackage ./nix/blood-tests.nix {
            darwinPkgs = nixpkgs.legacyPackages.aarch64-darwin;
            darwinPackages = self.packages.aarch64-darwin;
            packages = self.packages.${pkgs.stdenv.hostPlatform.system};
            nixosModule = self.nixosModules.scoot;
            homeModule = self.homeModules.scoot;
            inherit (self) homeModules;
          };
          # A stock NixOS's fonts, found with no `--font` and no look
          # (nix/scootui-nixos-fonts-check.nix): the real bar's font check
          # against the /etc/fonts a NixOS evaluation builds.
          scootui-nixos-fonts = pkgs.callPackage ./nix/scootui-nixos-fonts-check.nix {
            inherit (self.packages.${pkgs.stdenv.hostPlatform.system}) scootbar;
          };
          # The scootlaunch modules (nix/scootlaunch-tests.nix): the
          # rendered file holds only the user's settings, and the real
          # launcher validates every rendered file with `--check`.
          scootlaunch-modules = pkgs.callPackage ./nix/scootlaunch-tests.nix {
            inherit (self.packages.${pkgs.stdenv.hostPlatform.system}) scootlaunch;
            homeModule = self.homeModules.scootlaunch;
            nixosModule = self.nixosModules.scootlaunch;
          };
          # The scootnotify modules (nix/scootnotify-tests.nix): the
          # rendered file holds only the user's settings, the unit
          # reloads (never restarts) on a config change, the profile
          # runs the daemon by default on both sides with mako one line
          # away, and the real daemon validates every
          # rendered file with `daemon --check`.
          scootnotify-modules = pkgs.callPackage ./nix/scootnotify-tests.nix {
            inherit (self.packages.${pkgs.stdenv.hostPlatform.system}) scootnotify;
            homeModule = self.homeModules.scootnotify;
            nixosModule = self.nixosModules.scootnotify;
          };
          # The scootgreet modules (nix/scootgreet-tests.nix): real NixOS
          # evaluations of `programs.scootgreet` and the profile's
          # `greeter.enable`, and the filled-in scripts run
          # against stand-ins.
          scootgreet-modules = pkgs.callPackage ./nix/scootgreet-tests.nix {
            nixosModule = self.nixosModules.scoot;
            scootgreetModule = self.nixosModules.scootgreet;
          };
          # The portal backend modules
          # (nix/scoot-globalshortcuts-portal-tests.nix): the unit is a
          # `Type=dbus` service owning the backend bus name with the
          # D-Bus activation file and the `.portal` file beside it, on
          # both sides.
          portal-modules = pkgs.callPackage ./nix/scoot-globalshortcuts-portal-tests.nix {
            portal = self.packages.${pkgs.stdenv.hostPlatform.system}.scoot-globalshortcuts-portal;
            homeModule = self.homeModules.scoot-globalshortcuts-portal;
            nixosModule = self.nixosModules.scoot-globalshortcuts-portal;
          };
        }
      );

      # scootgreet as greetd's greeter in NixOS VMs
      # (nix/scootgreet-vm-test.nix): the real login screen on the scoot
      # desktop in both shipped looks, up past its deadline, with a typed
      # login through it; a failing, an aborting and a missing one falling
      # back to the text login; and one with no font. Not a `checks`
      # entry: it boots five VMs, so CI builds it in its own job
      # (scootgreet-nixos, on the greeter-vm gate), never in every
      # `nix flake check`. x86_64 only: it needs
      # KVM, which CI's x86_64 runners have. Run it with
      # `nix build -L .#legacyPackages.x86_64-linux.scootgreet-vm`.
      legacyPackages.x86_64-linux.scootgreet-vm =
        nixpkgs.legacyPackages.x86_64-linux.callPackage ./nix/scootgreet-vm-test.nix
          {
            nixosModule = self.nixosModules.scoot;
            scootgreetModule = self.nixosModules.scootgreet;
            inherit (self.packages.x86_64-linux) scootgreet;
          };

      # scootlock and the session's own screen reader in a NixOS VM
      # (nix/scootlock-vm-test.nix): a headless scoot as a user's
      # compositor, the real at-spi bus and registry, a libatspi listener
      # and Orca, then a lock and an unlock through PAM. Not a `checks`
      # entry (it needs KVM): CI builds it in its own job
      # (scootlock-nixos). Run it with
      # `nix build -L .#legacyPackages.x86_64-linux.scootlock-vm`.
      legacyPackages.x86_64-linux.scootlock-vm =
        nixpkgs.legacyPackages.x86_64-linux.callPackage ./nix/scootlock-vm-test.nix
          {
            inherit (self.packages.x86_64-linux) scoot scootlock;
          };

      # A whole login with the programs written in Blood
      # (nix/blood-vm-test.nix): greetd, PAM, logind, the session, the lock.
      # The `-slow` one is for a host without KVM. Run it with
      # `nix build -L .#legacyPackages.x86_64-linux.scoot-blood-vm`.
      legacyPackages.x86_64-linux.scoot-blood-vm =
        nixpkgs.legacyPackages.x86_64-linux.callPackage ./nix/blood-vm-test.nix
          { inherit (self) nixosModules packages; };
      legacyPackages.aarch64-linux.scoot-blood-vm =
        nixpkgs.legacyPackages.aarch64-linux.callPackage ./nix/blood-vm-test.nix
          { inherit (self) nixosModules packages; };
      legacyPackages.aarch64-linux.scoot-blood-vm-slow =
        nixpkgs.legacyPackages.aarch64-linux.callPackage ./nix/blood-vm-test.nix
          {
            inherit (self) nixosModules packages;
            slow = true;
          };

      # To another terminal and back while typing, in Rust and in Blood
      # (nix/vt-switch-vm-test.nix). By hand:
      # `nix build -L .#legacyPackages.x86_64-linux.scoot-vt-switch-vm`.
      legacyPackages.x86_64-linux.scoot-vt-switch-vm =
        nixpkgs.legacyPackages.x86_64-linux.callPackage ./nix/vt-switch-vm-test.nix
          { inherit (self) packages; };

      # The programs in Blood as packages for Debian, Fedora, openSUSE and Arch
      # (nix/blood-distro.nix, blood/DISTRO.md); either machine builds both:
      # `nix build .#legacyPackages.x86_64-linux.scoot-blood-distro.amd64`.
      legacyPackages.x86_64-linux.scoot-blood-distro =
        nixpkgs.legacyPackages.x86_64-linux.callPackage ./nix/blood-distro.nix
          {
            version = repoVersion;
            date = self.lastModified or 315532800;
          };
      legacyPackages.aarch64-linux.scoot-blood-distro =
        nixpkgs.legacyPackages.aarch64-linux.callPackage ./nix/blood-distro.nix
          {
            version = repoVersion;
            date = self.lastModified or 315532800;
          };

      formatter = forEach (pkgs: pkgs.nixfmt);
    };
}
