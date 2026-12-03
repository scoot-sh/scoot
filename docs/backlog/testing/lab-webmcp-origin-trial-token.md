---
title: "Lab: the WebMCP origin trial token for www.scoot.sh"
status: "open"
area: "testing"
priority: "medium"
blocked: "a person with a Google account registers the origin (agents cannot mint tokens)"
---

# Lab: the WebMCP origin trial token for www.scoot.sh

Filed 2026-12-03, split off `lab-webmcp-enabled` (resolved). Serves
**computer use**: with the token, a visitor's Chrome has WebMCP on the
published lab without a flag, so an agent in the browser reaches the
`lab_*` tools directly.

## The gap

The mechanism has landed: `lab/origin-trial.mjs` records the WebMCP trial
(chromestatus trial id 4163014905550602241, Chrome 149 to 162, ends
2027-03-30), `lab/vite.config.ts` writes the token's
`<meta http-equiv="origin-trial">` tag, and `lab/scripts/check-bundle.mjs`
checks it (feature, origin, recorded expiry). The token itself is `null`:
minting one needs a Google account, so on www.scoot.sh/lab/
`lab.snapshot().webmcp` is `"absent"` unless the visitor enabled
`chrome://flags/#enable-webmcp-testing`.

## What to do

1. Register `https://www.scoot.sh` at
   <https://developer.chrome.com/origintrials/#/view_trial/4163014905550602241>.
2. Set the WebMCP entry's `token` and `expires` in `lab/origin-trial.mjs`
   (lab/README.md, "The origin trial token"). The bundle gate fails if
   `expires` is not the token's own expiry.
3. After the deploy, open www.scoot.sh/lab/ in a stable Chrome 150-162
   (the trial spans 149-162, but Chrome 149 has only
   `navigator.modelContext`, which the lab reads as absent) without the flag and check that `lab.snapshot().webmcp` is `"on"`.
4. Renew it before it expires (check-bundle warns 30 days ahead). When the
   trial ends (2027-03-30), drop the entry and follow whatever Chrome ships.

## Not in this ticket

Anything more in the lab code: the registration, status and browser check
landed with `lab-webmcp-enabled`.
