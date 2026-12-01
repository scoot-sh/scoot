// Types for check-assets.mjs (imported by tests/assets.test.ts).
export const LAB: string
export const REPO: string
export function sceneFiles(repo?: string): string[]
export function checkAssets(opts?: { assetsDir?: string; scenes?: string[]; root?: string }): { errors: string[]; assets: number }
