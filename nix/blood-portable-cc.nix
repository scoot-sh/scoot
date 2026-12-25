# The C compiler that Blood calls (BLOOD_CC) for programs that run beyond Nix:
# clang and lld with the headers and libraries of Debian 12, the oldest system
# scoot's packages are for. The programs then ask for its glibc, 2.36, and
# nothing newer, and name no path in /nix. The machine that builds may be
# of either architecture.
#
# Real files of that system, pinned by hash, and not an "old glibc" made up by a
# linker: what links here is what a build on Debian 12 would link. A container
# would bring the same files and 300 MB more, and Nix cannot run one.
{
  lib,
  stdenvNoCC,
  fetchurl,
  writeShellScriptBin,
  dpkg,
  llvmPackages,
  # The clang that nix/blood.nix gives the compiler.
  blood,
  # Debian's word for the architecture: arm64 or amd64.
  arch,
  # What to say to the linker about the order of functions (nix/blood-apps.nix).
  orderFlags ? "",
}:
let
  # Files on this server stay, those of the mirrors go with each update.
  archive = "https://snapshot.debian.org/archive/debian/20261215T000000Z/pool/main";
  system = {
    arm64 = {
      triple = "aarch64-linux-gnu";
      loader = "/lib/ld-linux-aarch64.so.1";
      hashes = {
        "g/glibc/libc6_2.36-9+deb12u14" =
          "01f4330719fd4f65580e16ea5a0527f372fca750e8f588d26deaf09f2d3b1cf4";
        "g/glibc/libc6-dev_2.36-9+deb12u14" =
          "8bc395bf2ee9939f1a6ae395f974cffdcf541d98f99adfe89ce7e4bef36d159e";
        "g/gcc-12/libgcc-12-dev_12.2.0-14+deb12u1" =
          "c83d28b7c3397c25f15ae17783fce78716a3d7cd415940940cc2af8dc4db8d6d";
        "g/gcc-12/libgcc-s1_12.2.0-14+deb12u1" =
          "576926b283613db80168ddf76380a3bd877602778cf0d226caa7bfbfa71eacf3";
        "l/linux/linux-libc-dev_6.1.176-1" =
          "eeca5ec13bed7206f8171fab9a48e84119dcc20cc79557f104628447a524ad10";
        "libx/libxkbcommon/libxkbcommon0_1.5.0-1" =
          "ec518d8a19796a399ab95e7bc4dfbb6bd2ed8e151f77b222df26208db412d852";
        "libx/libxkbcommon/libxkbcommon-dev_1.5.0-1" =
          "7d39b34b202fe58e18992b439c79c149ebb1b821b58dfb863ff4898e06420699";
        "p/pam/libpam0g_1.5.2-6+deb12u2" =
          "f04916b56a3225cb109e1c283ebfb163524797a406148875a6871816dc8939cd";
        "p/pam/libpam0g-dev_1.5.2-6+deb12u2" =
          "e3b2f42ca0603778413d27ac3b36cf9d19ddef359ab0abc34031eac701566788";
      };
    };
    amd64 = {
      triple = "x86_64-linux-gnu";
      loader = "/lib64/ld-linux-x86-64.so.2";
      hashes = {
        "g/glibc/libc6_2.36-9+deb12u14" =
          "ba4f88f73dbc3ae9055f3c20f4523bfdbaf1ad13ff95e258924f77d20b4fbedf";
        "g/glibc/libc6-dev_2.36-9+deb12u14" =
          "0218fc2befcd784c1b0c6292c0a137ce89fad054efaa579ad083bee0f2c01aae";
        "g/gcc-12/libgcc-12-dev_12.2.0-14+deb12u1" =
          "d720259380a84f2ffc6fe516eff5cbe9c8a005138e8d6a5748747ba4b3404a82";
        "g/gcc-12/libgcc-s1_12.2.0-14+deb12u1" =
          "3016e62cb4b7cd8038822870601f5ed131befe942774d0f745622cc77d8a88f7";
        "l/linux/linux-libc-dev_6.1.176-1" =
          "8bb258735b9dffbb111da778ebdd024750878e435ffd9dfcadcb6762ede6b4cf";
        "libx/libxkbcommon/libxkbcommon0_1.5.0-1" =
          "e3fe045b9a33a101de1c5a912a4a10928db055c3f68930f47eccbb44d7c7d54e";
        "libx/libxkbcommon/libxkbcommon-dev_1.5.0-1" =
          "48a360a789e19277814f0c86887e629c3fc787645f94abe89b4e427c7bcc3a80";
        "p/pam/libpam0g_1.5.2-6+deb12u2" =
          "a06f889caf9e97ccf04dedec0905573916bc6ec3366ade2c6ef8900047fd5cc1";
        "p/pam/libpam0g-dev_1.5.2-6+deb12u2" =
          "acee39196e2e3ccf51fd7ccdf1247d7a4bd061cd6fd17c277eccbdcc87d6b6f1";
      };
    };
  };
  own = system.${arch};
  inherit (own) triple loader;

  sysroot = stdenvNoCC.mkDerivation {
    name = "debian-12-${arch}";
    debs = lib.mapAttrsToList (
      path: sha256:
      fetchurl {
        url = "${archive}/${path}_${arch}.deb";
        inherit sha256;
      }
    ) own.hashes;
    nativeBuildInputs = [ dpkg ];
    buildCommand = ''
      mkdir -p $out
      for deb in $debs; do dpkg-deb -x $deb $out; done
      rm -rf $out/usr/share $out/etc $out/usr/sbin $out/sbin
      # Links that begin at / would leave this folder.
      find $out -type l -lname '/*' | while read -r link; do
        ln -sfn "$out$(readlink "$link")" "$link"
      done
    '';
  };
in
(writeShellScriptBin "clang" ''
  # Nix's own libraries have no place here.
  unset LIBRARY_PATH CPATH C_INCLUDE_PATH
  own=(--target=${triple} --sysroot=${sysroot} --gcc-install-dir=${sysroot}/usr/lib/gcc/${triple}/12
    -resource-dir ${blood.cc}/lib/clang/${lib.versions.major llvmPackages.clang.version} -Wno-unused-command-line-argument)
  for word in "$@"; do
    if [ "$word" = -c ]; then exec ${blood.cc}/libexec/clang "''${own[@]}" "$@"; fi
  done
  exec ${blood.cc}/libexec/clang "''${own[@]}" --ld-path=${llvmPackages.lld}/bin/ld.lld \
    -Wl,-dynamic-linker=${loader} ${orderFlags} "$@"
'').overrideAttrs
  (_: {
    passthru = {
      inherit sysroot triple loader;
      glibc = "2.36";
    };
  })
