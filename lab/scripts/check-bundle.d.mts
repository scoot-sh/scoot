// Types for check-bundle.mjs (run by node directly, imported by its test).
import type { OriginTrial } from "../origin-trial.mjs"
export function shippedWallpapers(...looksDirs: string[]): Set<string>
export function checkBundle(dist: string, wallpapers: Set<string>, options?: { trials?: OriginTrial[]; now?: Date; warnings?: string[] }): string[]
