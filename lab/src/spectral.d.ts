// Types for the part of spectral.js (MIT, https://github.com/rvanwijnen/spectral.js)
// the riso style stage uses: a color's 38-band reflectance, and a reflectance's
// linear sRGB. The package ships no types of its own.
declare module "spectral.js" {
  export class Color {
    /** An sRGB triple in 0..255, a CSS color string, or a 38-band reflectance. */
    constructor(c: readonly number[] | string)
    /** The 38-band reflectance, 380 to 750 nm in 10 nm steps. */
    readonly R: number[]
    /** Linear sRGB, 0..1. */
    readonly lRGB: number[]
    /** sRGB, 0..255, rounded. */
    readonly sRGB: number[]
  }
  export function mix(...colors: [Color, number][]): Color
}
