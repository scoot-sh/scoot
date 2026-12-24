# Clang with its headers beside it as real files. Blood lets a package's C read
# only headers that resolve under the compiler's own prefix, and in nixpkgs
# those are links into other store paths.
{
  pkgs ? import (builtins.getFlake "nixpkgs") { },
  gui ? false,
}:
let
  inherit (pkgs) lib;
  cc = pkgs.clang;
  major = lib.versions.major (lib.getVersion cc.cc);
  libs = lib.optionals gui (
    with pkgs;
    [
      wayland
      libxkbcommon
      libxcb
      freetype
      harfbuzz
      fontconfig
      wgpu-native
    ]
  );
  dev = [
    pkgs.stdenv.cc.libc.dev
    pkgs.linuxHeaders
  ]
  ++ map lib.getDev libs;
in
pkgs.runCommand "blood-cc${lib.optionalString gui "-gui"}" { } ''
  mkdir -p $out/bin $out/include $out/lib/clang/${major}
  cp -rL ${lib.getLib cc.cc}/lib/clang/${major}/include $out/lib/clang/${major}/
  for d in ${lib.concatStringsSep " " dev}; do
    [ -d $d/include ] && cp -rL --no-preserve=mode $d/include/. $out/include/
  done
  cat > $out/bin/clang <<EOF
  #!${pkgs.runtimeShell}
  exec ${cc}/bin/clang -nostdinc -isystem $out/lib/clang/${major}/include -isystem $out/include \
    ${lib.optionalString gui "-I$out/include/freetype2 -I$out/include/harfbuzz"} \
    ${
      lib.concatMapStringsSep " " (l: "-L${lib.getLib l}/lib -Wl,-rpath,${lib.getLib l}/lib") libs
    } "\$@"
  EOF
  chmod +x $out/bin/clang
''
