import type { GapEffect } from "../types"

export default {
  id: "tabular-nums",
  title: "Tabular figures",
  description: "Fixed-width digits so the clock and percentages don't jitter. No OpenType features in scootui.",
  cost: "free",
  cheaperPath: "Manual tabular digits: advance every digit by the widest digit and centre it.",
  tokens: ["lab.tabular-nums"],
  surfaces: ["bar"],
  rendered: true,
} satisfies GapEffect
