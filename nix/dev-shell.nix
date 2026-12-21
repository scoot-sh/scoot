# The dev shell's contents, as one list shared by `nix develop` (flake.nix's
# devShell) and `devenv shell` (devenv.nix), so the two cannot drift apart --
# the same reason vm/compositor-deps.nix exists. Each consumer keeps its own
# explanation of *why* the library paths are what they are (flake.nix has
# the long form); this file only says *what*.
#
# Everything Linux-only here is also in the dev VM's system closure
# (vm/configuration.nix), so entering the shell on the VM fetches nothing
# new beyond a local build of the tiny `soft-egl` script.
pkgs:
let
  inherit (pkgs) lib;
  isLinux = pkgs.stdenv.hostPlatform.isLinux;
in
rec {
  toolchain = [
    pkgs.rustc
    pkgs.cargo
    pkgs.clippy
    pkgs.rustfmt
    # The flake's formatter, for scripts/pre-push where `nix fmt` cannot
    # read the checkout (a git worktree).
    pkgs.nixfmt
    # Part of the verification set (`dev/README.md`, "Verifying a change").
    pkgs.cargo-nextest
    # `scoot look install GIT-URL` spawns `git`, and scootctl's tests build
    # local repositories with it and clone them over `file://`.
    pkgs.git
    # Enforces deny.toml (licenses + RustSec advisories): the packaging
    # workflow's deny jobs and scripts/vendor-release.sh's inventory step.
    pkgs.cargo-deny
    pkgs.pkg-config
  ];

  # The compositor's C dependencies exist only on Linux; the core, the IPC
  # crate and the `scoot msg` client build anywhere.
  # Plus libpam for scootlock's password check (`-lpam` at link time, its
  # modules for the PAM tests): not in vm/compositor-deps.nix, which is the
  # compositor's own list and the VM's closure.
  compositorDeps = lib.optionals isLinux (
    import ../vm/compositor-deps.nix pkgs ++ [ pkgs.linux-pam ]
  );

  # What scripts/smoke-test.sh drives: `foot` as the client (without it the
  # script cannot run at all), `jq` for IPC replies, ImageMagick to sample
  # screenshot pixels, `wayland-info` for the dmabuf check. The same four CI
  # hands its smoke step through `nix shell`.
  #
  # Wrapped as one package holding only `bin/` symlinks, not listed bare:
  # mkShell runs every input through `chooseDevOutputs`, so a bare
  # `jq`/`imagemagick` brings its `-dev` output and everything that
  # propagates -- about fifty `-dev` outputs (openssl, curl, zlib,
  # freetype, ...) on PKG_CONFIG_PATH and the compiler's search paths, where
  # a future `-sys` crate would silently link against a smoke-test leftover.
  # (`lib.getBin` alone is not enough: imagemagick has no `bin` output, so
  # its `lib/` would still land on NIX_LDFLAGS.) Only the executables are
  # wanted, and this adds nothing but PATH.
  smokeTools = lib.optional isLinux (
    pkgs.runCommandLocal "scoot-smoke-tools" { } ''
      mkdir -p $out/bin
      for tool in ${
        lib.concatMapStringsSep " " (p: "${lib.getBin p}/bin") [
          pkgs.foot
          pkgs.jq
          pkgs.imagemagick
          pkgs.wayland-utils
        ]
      }; do
        ln -s "$tool"/* $out/bin/
      done
    ''
  );

  # `soft-egl <cmd>` runs one command against Mesa's software EGL, the way
  # CI's test steps do ("Resolve a software EGL" in .github/workflows/ci.yml):
  # the GLES tests fail rather than skip without a loadable EGL device.
  # Scoped to the one command and never exported shell-wide, for CI's
  # reasons -- a smoke run must not be handed Mesa it would not otherwise
  # have, and nixpkgs' Mesa must not shadow a host's real driver.
  softEgl = pkgs.writeShellScriptBin "soft-egl" ''
    LD_LIBRARY_PATH="''${LIBRARY_PATH:+$LIBRARY_PATH:}${pkgs.mesa}/lib" \
    __EGL_VENDOR_LIBRARY_DIRS="${pkgs.mesa}/share/glvnd/egl_vendor.d" \
      exec "$@"
  '';

  # mold, for CI's debug and test links (scripts/ci-linker). Nothing uses it
  # unless that script is named as the linker: `cc` still links with GNU ld.
  extras =
    smokeTools
    ++ lib.optionals isLinux [
      softEgl
      pkgs.mold
    ];

  # Link time: a few -sys crates link with a bare -lfoo.
  libraryPath = lib.makeLibraryPath compositorDeps;
  # Run time: Smithay dlopens libEGL. libglvnd only, never Mesa.
  ldLibraryPath = lib.makeLibraryPath [ pkgs.libglvnd ];

  # A UTF-8 locale when the shell has none at all. A container or CI shell
  # often sets no LANG/LC_*, which leaves clients in the "C" locale: `foot`
  # warns and falls back to C.UTF-8 on every launch, and the compositor's
  # compose table (`table_from_session_locale`) resolves against "C". Checks
  # the effective LC_CTYPE (LC_ALL, then LC_CTYPE, then LANG) and fills only
  # a gap -- an explicit locale, `C` included, is the user's to keep.
  # C.UTF-8 is built into glibc (2.35+), so it needs no locale archive.
  localeHook = lib.optionalString isLinux ''
    if [ -z "''${LC_ALL:-''${LC_CTYPE:-''${LANG:-}}}" ]; then
      export LANG=C.UTF-8
    fi
  '';

  # The compositor, and the tests that bind a real wayland socket, need a
  # writable $XDG_RUNTIME_DIR. A login session provides one; a container or
  # CI shell often doesn't. Only fill the gap, never override a real one.
  # The path must be stable across shell entries -- `scoot msg` in a second
  # `devenv shell` finds the compositor's socket through it -- and owned by
  # us, not a symlink, so another user cannot pre-create it and receive the
  # compositor's sockets. /run/user/<uid> first (scripts/smoke-test.sh
  # defaults there), then /tmp/scoot-runtime-<uid> (plain /tmp, not
  # $TMPDIR, which `nix develop` deletes on exit), and a one-off mktemp dir
  # only when both are taken by someone else.
  xdgRuntimeDirHook = lib.optionalString isLinux ''
    if [ -z "''${XDG_RUNTIME_DIR:-}" ] || [ ! -w "$XDG_RUNTIME_DIR" ]; then
      XDG_RUNTIME_DIR=
      for candidate in "/run/user/$(id -u)" "/tmp/scoot-runtime-$(id -u)"; do
        mkdir -p -m 0700 "$candidate" 2>/dev/null
        if [ ! -L "$candidate" ] && [ -O "$candidate" ] && [ -w "$candidate" ]; then
          XDG_RUNTIME_DIR=$candidate
          break
        fi
      done
      if [ -z "$XDG_RUNTIME_DIR" ]; then
        XDG_RUNTIME_DIR=$(mktemp -d /tmp/scoot-runtime.XXXXXX)
      fi
      export XDG_RUNTIME_DIR
    fi
  '';

  # Opt-in kache (dev/kache.md): `SCOOT_KACHE=1` before entering the shell
  # routes rustc through kache, a content-addressed compiler cache shared
  # by every worktree and target directory on the box. Unset, the shell
  # exports nothing and the build is unchanged. Only environment variables:
  # never `kache init`, which edits ~/.cargo/config.toml and the shell rc
  # files. The config is the repository's (nix/kache.toml, every daemon
  # cleanup off); `KACHE_HOST_CONFIG=` drops the machine-wide
  # /etc/kache/config.toml layer. The cache directory is the user's choice
  # when KACHE_CACHE_DIR is already set; every other inherited KACHE_*
  # variable is unset, because kache lets one override the file
  # (`KACHE_AUTO_CLEAN_ORPHANED_TARGETS=1` would turn that cleanup back on).
  # A RUSTC_WRAPPER that is not kache (sccache, say) is kept, and kache
  # skipped with a warning: two wrappers do not stack.
  #
  # kache's closure is 78 MiB, so it is not a shell input: the paths below
  # carry no string context, and the hook fetches kache (`nix-store
  # --realise`, from the binary cache, else built) only when opted in. A
  # shell that never sets SCOOT_KACHE, CI's and the VM's among them, fetches
  # nothing new.
  kacheHook =
    let
      kache = pkgs.kache;
      noContext = builtins.unsafeDiscardStringContext;
      exe = noContext (lib.getExe kache);
      out = noContext kache.outPath;
      drv = noContext kache.drvPath;
    in
    lib.optionalString (lib.meta.availableOn pkgs.stdenv.hostPlatform kache) ''
      if [ "''${SCOOT_KACHE:-}" = 1 ] && [ -n "''${RUSTC_WRAPPER:-}" ] \
        && [ "''${RUSTC_WRAPPER##*/}" != kache ]; then
        echo "SCOOT_KACHE=1: RUSTC_WRAPPER is already $RUSTC_WRAPPER; leaving it, building without kache" >&2
      elif [ "''${SCOOT_KACHE:-}" = 1 ]; then
        if [ -x ${exe} ] \
          || nix-store --realise ${out} >/dev/null 2>&1 \
          || nix-store --realise ${drv} >/dev/null; then
          for var in $(compgen -e); do
            case $var in
              # Kept, or set again just below.
              KACHE_CACHE_DIR | KACHE_RUNTIME_DIR | KACHE_CONFIG | KACHE_HOST_CONFIG) ;;
              KACHE_*)
                echo "SCOOT_KACHE=1: unsetting $var (nix/kache.toml decides)" >&2
                unset "$var"
                ;;
            esac
          done
          export RUSTC_WRAPPER=${exe}
          # For `kache stats`, `kache explain` and `kache daemon stop`.
          export PATH="${out}/bin:$PATH"
          export KACHE_CACHE_DIR="''${KACHE_CACHE_DIR:-''${XDG_CACHE_HOME:-$HOME/.cache}/scoot-kache}"
          export KACHE_RUNTIME_DIR="$KACHE_CACHE_DIR/run"
          export KACHE_CONFIG=${./kache.toml}
          export KACHE_HOST_CONFIG=
        else
          echo "SCOOT_KACHE=1: could not fetch kache (${out}); building without it" >&2
        fi
      fi
    '';
}
