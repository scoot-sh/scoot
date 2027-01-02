// What scoot asks before a key ends the session: the twin of
// src/scoot/question.blood (tests/question.test.ts compares the two).
import { parseHex, toHex } from "./color"

export const QUESTION = {
  title: "Quit scoot?",
  warning: "Every open program closes, and unsaved work is lost.",
  keys: [
    ["Enter", "quit"],
    ["Esc", "cancel"],
  ],
  w: 440,
  h: 138,
  pad: 26,
  large: { line: 43, unit: 1.16, pen: 2 },
  small: { line: 70, unit: 0.76, pen: 1.4 },
  label: { line: 109, unit: 0.76, pen: 1.4 },
  key: { top: 92, h: 26, pad: 8, radius: 7, after: 7, apart: 20 },
  /** How far each ink is from the paper to white or black, of 255. */
  inks: { strong: 235, soft: 200, key: 18, edge: 60 },
  /** At this gray white and black are read as well as each other. */
  middle: 117,
} as const

export interface QuestionInks {
  paper: string
  strong: string
  soft: string
  key: string
  edge: string
}

/** Light on dark and dark on light (Inks.on). */
export function questionInks(paper: string): QuestionInks {
  const { r, g, b } = parseHex(paper)
  const far = r * r * 2126 + g * g * 7152 + b * b * 722 < QUESTION.middle ** 2 * 10_000 ? 255 : 0
  const ink = (part: number) => {
    const to = (v: number) => Math.floor((v * (255 - part) + far * part + 127) / 255)
    return toHex({ r: to(r), g: to(g), b: to(b) })
  }
  const { strong, soft, key, edge } = QUESTION.inks
  return { paper, strong: ink(strong), soft: ink(soft), key: ink(key), edge: ink(edge) }
}
