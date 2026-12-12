// The shipped style stages, one file each in this directory. A new stage
// adds its file and one line here (see lab/README.md, "Adding a style stage").
// The order here is the catalog's order.

import type { StageDef } from "../types.ts"
import { film } from "./film.ts"
import { paper } from "./paper.ts"
import { quantize } from "./quantize.ts"
import { riso } from "./riso.ts"

export const SHIPPED_STAGES: readonly StageDef[] = [quantize, paper, film, riso]
