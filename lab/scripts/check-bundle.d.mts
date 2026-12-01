// Types for check-bundle.mjs (run by node directly, imported by its test).
export function shippedWallpapers(...looksDirs: string[]): Set<string>
export function checkBundle(dist: string, wallpapers: Set<string>): string[]
