// A home folder for scootlaunch's file rows (src/scootlaunch/scan.blood):
// found by name from two letters on, each typed word in one piece, after all
// programs, windows and commands.
import { holds } from "./session-rows"

export interface FileRow {
  name: string
  folder: string
}

export const FILES: FileRow[] = [
  { name: "Forest walk.jpg", folder: "~/Pictures" },
  { name: "Form 1040.pdf", folder: "~/Documents/Taxes" },
  { name: "Holiday plans.odt", folder: "~/Documents" },
  { name: "Invoice 2026-11.pdf", folder: "~/Documents" },
  { name: "Recipes", folder: "~/Documents" },
  { name: "scoot-wallpaper.png", folder: "~/Pictures" },
]

const SHORTEST = 2

export function filesFor(text: string): FileRow[] {
  return text.length < SHORTEST ? [] : FILES.filter((f) => holds(text, f.name))
}
