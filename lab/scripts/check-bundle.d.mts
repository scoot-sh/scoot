// Types for check-bundle.mjs (run by node directly, imported by its test and vite-licenses.ts).
import type { OriginTrial } from "../origin-trial.mjs"
export type CoverCredit = { file: string; title: string; photographer: string; profile: string; taken: string; page: string; original: string; evidence: string[]; license: string; licenseUrl: string; sha256: string; bytes: number; transforms: string[] }
export const COVERS_DIR: string
export const COVER_LICENSES: string[]
export function coverCredits(dir?: string, credits?: { photos: CoverCredit[] }): { hashes: Set<string>; errors: string[]; credits: { photos: CoverCredit[] } | null }
export function coverNotice(credits: { photos: CoverCredit[] }): string
export type LookCredit = { title: string; author: string; credit: string; profile?: string; kind?: string; published: string; page: string; original: string; originalSize?: [number, number]; originalSha256?: string; license: string; licenseUrl: string; evidence: string[]; provenance?: string; transforms: string[]; files: { file: string; sha256: string; bytes: number; crop?: [number, number, number, number] }[] }
export const WALLPAPER_CREDITS: string
export const FREE_WALLPAPER_LICENSES: string[]
export const CREDIT_LICENSES: string[]
export function lookCredits(dir: string, credits?: LookCredit): { hashes: Set<string>; errors: string[]; license: string | null }
export function shippedWallpapers(...looksDirs: string[]): Set<string>
export function shippedWallpapersChecked(looksDirs: string[]): { hashes: Set<string>; errors: string[] }
export function creditedLooks(...looksDirs: string[]): { look: string; credits: LookCredit }[]
export function wallpaperNotice(looks: { look: string; credits: LookCredit }[]): string
export function checkBundle(dist: string, wallpapers: Set<string>, options?: { covers?: Set<string>; trials?: OriginTrial[]; now?: Date; warnings?: string[] }): string[]
