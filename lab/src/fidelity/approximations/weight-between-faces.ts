import type { LabApproximation } from "../types"

export default {
  id: "weight-between-faces",
  what: "The lab's Inter is fontsource's static 400, 500, 600 and 700 files, so a weight between them (510, 550) draws the face CSS's rule picks (600). scootui picks the same face from static files, but instances a variable font (NixOS's InterVariable.ttf) at the exact weight. The shipped looks use 500 and 600 only, which every install has.",
} satisfies LabApproximation
