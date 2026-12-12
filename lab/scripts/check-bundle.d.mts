// Types for check-bundle.mjs (run by node directly, imported by its test and vite-licenses.ts).
import type { OriginTrial } from "../origin-trial.mjs"
export type CoverCredit = { file: string; title: string; photographer: string; profile: string; taken: string; page: string; original: string; evidence: string[]; license: string; licenseUrl: string; sha256: string; bytes: number; transforms: string[] }
export const COVERS_DIR: string
export const COVER_LICENSES: string[]
export function coverCredits(dir?: string, credits?: { photos: CoverCredit[] }): { hashes: Set<string>; errors: string[] }
export function coverNotice(credits: { photos: CoverCredit[] }): string
export function shippedWallpapers(...looksDirs: string[]): Set<string>
export function checkBundle(dist: string, wallpapers: Set<string>, options?: { covers?: Set<string>; trials?: OriginTrial[]; now?: Date; warnings?: string[] }): string[]
