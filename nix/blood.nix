# The Blood compiler, from its release archives, pinned by hash;
# `scripts/update-blood` moves it to another release. The binary must stay
# byte-identical and know itself by its own file, because its precompiled
# std-store refuses any other compiler: so on Linux it is not patched. In Nix's
# sandbox the loader starts it (./blood-itself.c), so that a build asks nothing
# of the system; elsewhere it runs in bubblewrap, where /lib holds the loader.
#
# What it calls is clang, on LLVM code, once per batch and once to link. Clang
# as nixpkgs ships it brings 2 GB (static libraries, gcc, Python, tools), so
# `cc` below is the driver with its two libraries, gcc's start files and lld.
{
  lib,
  stdenv,
  fetchurl,
  runCommand,
  runCommandCC,
  writeShellScript,
  runtimeShell,
  makeWrapper,
  patchelf,
  removeReferencesTo,
  bubblewrap,
  cacert,
  coreutils,
  gitMinimal,
  llvmPackages,
  zlib,
  libffi,
  libxml2,
}:
let
  version = "0.0.24";
  archives = {
    aarch64-linux = {
      host = "linux-arm64";
      sha256 = "668b100fa33ad18a6ecd06977bf758c0c24eccdcdf2ea8f813d37d83c7f483d9";
    };
    x86_64-linux = {
      host = "linux-x86_64";
      sha256 = "e17a873659d8efbc8b772a50fdfda5d4caa34918f03d69b7bbc519028aceda94";
    };
    aarch64-darwin = {
      host = "macos-arm64";
      sha256 = "092cfc0b1a1b47b59e237d0ccf419a0c39ccc57e2f88b348fea947490574fac7";
    };
  };
  archive = archives.${stdenv.hostPlatform.system};
  meta = {
    description = "The Blood compiler";
    homepage = "https://github.com/anomalyco/blood";
    license = lib.licenses.mit;
    platforms = builtins.attrNames archives;
    mainProgram = "blood";
  };
  toolchain = stdenv.mkDerivation {
    pname = "blood-toolchain";
    inherit version;
    src = fetchurl {
      url = "https://github.com/anomalyco/blood/releases/download/v${version}/blood-${version}-${archive.host}.tar.gz";
      inherit (archive) sha256;
    };
    sourceRoot = ".";
    nativeBuildInputs = lib.optional stdenv.hostPlatform.isDarwin makeWrapper;
    # Stripping or signing it again would make it another compiler.
    dontFixup = true;
    # The std-store must stay beside the binary, mtimes included.
    installPhase = ''
      mkdir -p $out/libexec/blood $out/bin
      cp -a blood std-store share $out/libexec/blood/
    ''
    + lib.optionalString stdenv.hostPlatform.isDarwin ''
      makeWrapper $out/libexec/blood/blood $out/bin/blood
      mkdir -p $out/share/blood
      ln -s $out/libexec/blood/share/skill $out/share/blood/skill
    '';
    inherit meta;
  };
  loader = baseNameOf stdenv.cc.bintools.dynamicLinker;
  # The path written into the compiler.
  fhsLoader =
    {
      aarch64-linux = "/lib/${loader}";
      x86_64-linux = "/lib64/${loader}";
    }
    .${stdenv.hostPlatform.system};
  gcc = stdenv.cc.cc;
  libc = stdenv.cc.libc;
  clang = llvmPackages.clang-unwrapped;
  llvm = llvmPackages.libllvm;

  cc =
    runCommand "blood-cc-${clang.version}"
      {
        nativeBuildInputs = [
          patchelf
          removeReferencesTo
        ];
        # Any of these back in would undo the point of this.
        disallowedReferences = [
          llvmPackages.lld
          llvmPackages.lld.lib
          clang
          clang.lib
          llvm
          llvm.lib
          gcc
        ];
        passthru = { inherit clang; };
      }
      ''
        mkdir -p $out/bin $out/lib/clang $out/gcc $out/libexec
        major=${lib.versions.major clang.version}
        cp -L ${clang}/bin/clang-$major $out/libexec/clang
        for so in $(patchelf --print-needed $out/libexec/clang); do
          for from in ${clang.lib}/lib ${llvm.lib}/lib; do
            if [ -e $from/$so ]; then cp -L $from/$so $out/lib/$so; fi
          done
        done
        # It links in a third of GNU ld's time, and what is shipped is linked with it too
        # (./blood-apps.nix). Around it nixpkgs' own script for ld, which writes the run path.
        cp -L ${llvmPackages.lld}/bin/lld $out/libexec/ld.lld
        for so in $(patchelf --print-needed $out/libexec/ld.lld); do
          if [ ! -e $out/lib/$so ] && [ -e ${llvmPackages.lld.lib}/lib/$so ]; then cp -L ${llvmPackages.lld.lib}/lib/$so $out/lib/$so; fi
        done
        substitute ${stdenv.cc.bintools}/bin/ld $out/libexec/ld \
          --replace-fail ${stdenv.cc.bintools.bintools}/bin/ld $out/libexec/ld.lld
        chmod +x $out/libexec/ld
        cp ${gcc}/lib/gcc/*/*/crt*.o ${gcc}/lib/gcc/*/*/libgcc*.a $out/gcc/
        # For the C that a package brings along (scootpam/converse.c).
        cp -r ${clang.lib}/lib/clang/$major $out/lib/clang/
        chmod -R u+w $out
        for f in $out/libexec/clang $out/libexec/ld.lld $out/lib/*.so*; do
          patchelf --set-rpath ${
            lib.makeLibraryPath [
              (placeholder "out")
              gcc.lib
              zlib
              libffi
              libxml2
              libc
            ]
          } $f
          remove-references-to -t ${clang} -t ${clang.lib} -t ${llvm} -t ${llvm.lib} \
            -t ${llvmPackages.lld} -t ${llvmPackages.lld.lib} $f
        done
        cat > $out/bin/clang <<'END'
        #!${runtimeShell}
        # Blood asks these two with every link, the second before and after it: 8 ms each. All that
        # we link with is fixed here, but for LIBRARY_PATH. Clang would also name folders of the machine, such as
        # /lib, if they are there; the answers leave them out. What else clang heeds, it answers itself.
        asked=
        case "$*" in
          "-v --target=${stdenv.hostPlatform.config}") asked=version ;;
          "-### -v --target=${stdenv.hostPlatform.config} -o /dev/null /dev/null") asked=linker ;;
        esac
        if [ -n "$asked" ] && [ -e @out@/libexec/$asked ] &&
          [ -z "$COMPILER_PATH$CCC_OVERRIDE_OPTIONS$CLANG_CONFIG_FILE_SYSTEM_DIR$CLANG_CONFIG_FILE_USER_DIR$CLANG_NO_DEFAULT_CONFIG" ]; then
          case ":$LIBRARY_PATH:" in
            ::) dirs= ;;
            *::* | *[!A-Za-z0-9/:._+-]*) asked= ;;
            *) dirs="\"-L''${LIBRARY_PATH//:/\" \"-L}\" " ;;
          esac
          if [ -n "$asked" ]; then
            IFS= read -rd "" text < @out@/libexec/$asked
            printf %s "''${text/@dirs@/$dirs}" >&2
            exit 0
          fi
        fi
        file=
        for word in "$@"; do
          case $word in
            -c) exec @out@/libexec/clang -resource-dir @out@/lib/clang/${lib.versions.major clang.version} -idirafter ${lib.getDev libc}/include -Wno-unused-command-line-argument "$@" ;;
            -*) ;;
            *) file=1 ;;
          esac
        done
        # Only asked something, as by Blood's `clang -v --target=...`. -Wl, below counts as a file: clang would
        # link, fail, and Blood would keep no verdict of a test that links a library (0.0.24).
        [ -n "$file" ] || exec @out@/libexec/clang "$@"
        exec @out@/libexec/clang -B@out@/gcc -B${libc}/lib -L@out@/gcc -L${lib.getLib gcc}/lib -L${libc}/lib \
          --ld-path=@out@/libexec/ld \
          -Wl,-dynamic-linker=${stdenv.cc.bintools.dynamicLinker} "$@"
        END
        substituteInPlace $out/bin/clang --replace-fail @out@ $out
        chmod +x $out/bin/clang
        $out/bin/clang -v
        # What clang answers to the two questions above, written down by itself, and compared.
        ask() { LIBRARY_PATH=$1 $out/bin/clang "''${@:2}" 2>&1; }
        version=(-v --target=${stdenv.hostPlatform.config})
        linker=('-###' -v --target=${stdenv.hostPlatform.config} -o /dev/null /dev/null)
        ask "" "''${version[@]}" > version
        ask @dirs@ "''${linker[@]}" | sed 's/"-L@dirs@" /@dirs@/' > linker
        grep -qF @dirs@ linker
        for dirs in "" /a /a:/b.c/d-1:/a; do ask "$dirs" "''${version[@]}"; ask "$dirs" "''${linker[@]}"; done > by-clang
        cp version linker $out/libexec/
        for dirs in "" /a /a:/b.c/d-1:/a; do ask "$dirs" "''${version[@]}"; ask "$dirs" "''${linker[@]}"; done > by-hand
        cmp by-clang by-hand
        # Its own headers and glibc's, as a package's C asks for them.
        printf '#include <stddef.h>\n#include <stdlib.h>\nint main(void) { return 0; }\n' > probe.c
        $out/bin/clang -c probe.c -o probe.o
        $out/bin/clang probe.o -o probe && ./probe
      '';

  itself = runCommandCC "blood-itself.so" { } ''
    $CC -O2 -Wall -Werror -shared -fPIC -DBLOOD='"${toolchain}/libexec/blood/blood"' ${./blood-itself.c} -o $out
  '';

  # Everything stays where it is but for /lib and /lib64. So a program of a
  # system like Ubuntu finds no library in there but glibc's, and Blood would
  # take /usr/bin/git before any on PATH.
  run = writeShellScript "blood" ''
    export BLOOD_CC=${"$"}{BLOOD_CC:-${cc}/bin/clang} BLOOD_GIT=${"$"}{BLOOD_GIT:-${gitMinimal}/bin/git}
    [ -e /etc/ssl/certs/ca-certificates.crt ] || export GIT_SSL_CAINFO=${"$"}{GIT_SSL_CAINFO:-${cacert}/etc/ssl/certs/ca-bundle.crt}
    binds=()
    for dir in /*; do
      case $dir in
        /lib | /lib64 | /proc | /dev) ;;
        *) if [ -L "$dir" ]; then
             binds+=(--symlink "$(${coreutils}/bin/readlink "$dir")" "$dir")
           else
             binds+=(--bind "$dir" "$dir")
           fi ;;
      esac
    done
    # With an lld in sight Blood links with that one, not with the script of `cc`
    # that writes the run path. An lld from outside would not start in here either.
    hides=
    IFS=:
    for dir in $PATH /usr/bin /usr/local/bin /usr/lib/llvm-*/bin; do
      for lld in "$dir"/ld.lld*; do
        [ ! -f "$lld" ] || { hides=1; binds+=(--ro-bind /dev/null "$(${coreutils}/bin/readlink -e "$lld")"); }
      done
    done
    unset IFS
    # Nix's sandbox has nothing to hide, and many a system refuses a namespace in there (Ubuntu since 24.04).
    if [ -z "$hides" ] && [ ! -e /lib ] && [ ! -e /lib64 ]; then
      exec ${libc}/lib/${loader} --preload ${itself} ${toolchain}/libexec/blood/blood "$@"
    fi
    # On NixOS nobody can write to the store, and our programs trust a font there
    # to stay as it is. Elsewhere only Nix itself does: the same is true in here.
    [ -w /nix/store ] || binds+=(--ro-bind /nix/store /nix/store)
    ${bubblewrap}/bin/bwrap "${"$"}{binds[@]}" \
      --dev-bind /dev /dev --proc /proc \
      --symlink ${libc}/lib/${loader} ${fhsLoader} \
      --die-with-parent \
      ${toolchain}/libexec/blood/blood "$@"
    code=$?
    # 1 is the compiler's answer too, or bwrap's that it could not start it: then it cannot start this either.
    if [ $code = 1 ] && ! ${bubblewrap}/bin/bwrap --ro-bind / / ${coreutils}/bin/true 2>/dev/null; then
      ${coreutils}/bin/cat >&2 <<END
    blood: this system lets no ordinary program make a user namespace, and outside
    Nix's sandbox the Blood compiler needs one.
      A package of scoot: take it from the cache https://scoot-sh.cachix.org, and nothing
      is built; or set "sandbox = true" in nix.conf, and the build needs no namespace.
      A build by hand, on Ubuntu 24.04 or later, allows them until the next start with:
      sudo sysctl -w kernel.apparmor_restrict_unprivileged_userns=0
    END
    fi
    exit $code
  '';
in
if stdenv.hostPlatform.isDarwin then
  toolchain
else
  runCommand "blood-${version}"
    {
      inherit version meta;
      pname = "blood";
      passthru = { inherit cc toolchain; };
    }
    ''
      mkdir -p $out/bin $out/share/blood
      ln -s ${run} $out/bin/blood
      # The agent skill of this very version.
      ln -s ${toolchain}/libexec/blood/share/skill $out/share/blood/skill
    ''
