# The greeter's ReGreet launcher: what cage execs in place of `regreet`
# (ticket `regreet-gdk-disable`). On a machine with no GPU, greetd's
# `hardware.graphics` still installs Mesa, and GTK then loads Mesa and
# LLVM and renders on lavapipe: about 0.5 GiB RSS for a login screen.
# `GDK_DISABLE=gl,vulkan` keeps GDK off Mesa entirely (about 170 MiB,
# first frame about 3x faster; numbers in PR #1044).
#
# `softwareRendering`:
# - "auto": set `GDK_DISABLE=gl,vulkan` only when `driDir` holds no
#   DRM render node (`renderD*`), so a machine with a GPU keeps GTK's
#   GPU renderer. The check runs when the greeter starts: if the GPU
#   driver loads later (not in the initrd), the first greeter renders
#   in software, which fails safe; "off" forces the GPU renderer;
# - "on": set it always.
# ("off" never reaches here: the module leaves nixpkgs' own command.)
# Either way a `GDK_DISABLE` already in the environment (even empty) is
# left alone. The variable is exported here, in cage's child, so it
# reaches ReGreet and never cage itself.
#
# `driDir` is `/dev/dri` in the module; the check in `nix/tests.nix`
# builds one with a relative directory to run it against a fake tree.
{
  lib,
  writeShellScript,
  regreet,
  softwareRendering ? "auto",
  driDir ? "/dev/dri",
}:
assert lib.elem softwareRendering [
  "auto"
  "on"
];
writeShellScript "scoot-regreet" ''
  if [ -z "''${GDK_DISABLE+set}" ]; then
  ${
    if softwareRendering == "on" then
      ''
        export GDK_DISABLE=gl,vulkan
      ''
    else
      ''
        gpu=
        for node in ${lib.escapeShellArg driDir}/renderD*; do
          if [ -e "$node" ]; then gpu=1; break; fi
        done
        if [ -z "$gpu" ]; then export GDK_DISABLE=gl,vulkan; fi
      ''
  }
  fi
  exec ${lib.getExe regreet} "$@"
''
