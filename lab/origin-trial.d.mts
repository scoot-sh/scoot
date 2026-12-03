// Types for origin-trial.mjs (read by vite.config.ts and scripts/check-bundle.mjs, imported by tests/origin-trial.test.ts).
export interface OriginTrial {
  feature: string
  origin: string
  token: string | null
  expires: string | null
  trialEnds: string
}
export const ORIGIN_TRIALS: OriginTrial[]
export const RENEW_DAYS: number
export function decodeTrialToken(token: string): { version: number; origin: string; feature: string; expiry: Date; isSubdomain: boolean; isThirdParty: boolean }
export function trialMetaTags(trials?: OriginTrial[]): { tag: "meta"; attrs: Record<string, string>; injectTo: "head-prepend" }[]
export function trialTokensIn(html: string): string[]
export function checkOriginTrials(html: string, trials?: OriginTrial[], now?: Date): { failures: string[]; warnings: string[] }
