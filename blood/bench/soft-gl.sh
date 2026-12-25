#!/usr/bin/env bash
# soft-gl.sh COMMAND...: runs it where OpenGL is drawn by the processor and no
# device of a GPU is seen, so that the tests of the GPU's part run on any Linux.
# Ends with 75 when there is no Mesa: VENDOR is its file, which it else finds
# through MESA, the folder of the package.
set -eu
here=$(cd "$(dirname "$0")" && pwd)
vendor=${VENDOR:-${MESA:-/run/opengl-driver}/share/glvnd/egl_vendor.d/50_mesa.json}
[ -e "$vendor" ] || { echo "soft-gl.sh: not run, there is no $vendor: MESA is to be Mesa's folder" >&2; exit 75; }
NODE='' LIBGL_ALWAYS_SOFTWARE=1 __EGL_VENDOR_LIBRARY_FILENAMES=$vendor exec bash "$here/no-card.sh" "$@"
