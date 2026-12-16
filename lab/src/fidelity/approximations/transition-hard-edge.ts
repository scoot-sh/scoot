import type { LabApproximation } from "../types"

export default {
  id: "transition-hard-edge",
  what: "A wipe or grow with feather 0 is a 1/65535 feather on the cell field here; scootbg's hard wipe and grow test each pixel's exact projection or distance. The edge can sit a pixel apart.",
} satisfies LabApproximation
