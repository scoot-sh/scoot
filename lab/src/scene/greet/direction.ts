// The direction the greeter actually draws, which the badges decide from too,
// so the two cannot drift apart. Pure.
import type { GreetVariant } from "../../greet"
import type { Look } from "../../tokens/schema"
import { editorialSide } from "../../tokens/greet"

export type EditorialSide = ReturnType<typeof editorialSide>

/** The direction drawn for `variant`: editorial falls back to hero where it has no side (a centered scene, a narrow output). */
export function greetDrawn(variant: GreetVariant, side: EditorialSide): GreetVariant {
  return variant === "editorial" && side === "center" ? "hero" : variant
}

/**
 * The editorial side and the drawn direction for `variant` over `look`'s
 * wallpaper on an output of `width` × `height`. The scene's composition
 * decides the side (tokens/greet.ts editorialSide); a photo states none.
 */
export function greetDirection(variant: GreetVariant, look: Look, photo: boolean, width: number, height: number): { side: EditorialSide; drawn: GreetVariant } {
  const composition = photo ? undefined : look.lab?.["wallpaper-scene"]?.composition
  const side = editorialSide(composition, width, height)
  return { side, drawn: greetDrawn(variant, side) }
}
