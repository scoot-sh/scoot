# The dev shell's contents, as one list shared by `nix develop` (flake.nix's
# devShell) and `devenv shell` (devenv.nix), so the two cannot drift apart --
# the same reason vm/compositor-deps.nix exists. Each consumer keeps its own
# explanation of *why* the library paths are what they are (flake.nix has
# the long form); this file only says *what*.
{
  pkgs,
  # The compiler (blood-nix).
  blood,
}:
let
  inherit (pkgs) lib;
  isLinux = pkgs.stdenv.hostPlatform.isLinux;
in
rec {
  tools = [
    # What src/ is built with (scripts/update-blood moves it).
    blood
    # Its sha256sum uses the processor's own instructions, the shell's plain
    # one does not: a third of `blood-build`'s time.
    pkgs.coreutils-full
    # The flake's formatter, for scripts/pre-push where `nix fmt` cannot
    # read the checkout (a git worktree).
    pkgs.nixfmt
    # `scoot look install GIT-URL` spawns `git`, and its tests build local
    # repositories with it and clone them over `file://`.
    pkgs.git
    pkgs.pkg-config
  ]
  ++ smokeTools;

  # The libraries that the programs link and open, on Linux only.
  # Plus libpam for scootlock's password check: not in
  # vm/compositor-deps.nix, which is the compositor's own list and the VM's
  # closure.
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
  # a program would silently link against a smoke-test leftover.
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

  # Blood's own skill, for agents.
  skillHook = import ./blood-skill.nix { inherit lib blood; };

  # For the linker.
  libraryPath = lib.makeLibraryPath compositorDeps;
  # Run time: libEGL is opened by name. libglvnd only, never Mesa.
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
}
