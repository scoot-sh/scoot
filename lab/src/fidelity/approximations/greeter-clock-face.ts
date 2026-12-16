import type { LabApproximation } from "../types"

export default {
  id: "greeter-clock-face",
  what: "The greeter clock draws Inter at 300 (dark looks) or 400 (light), the time in the variable Inter at its display optical size (the kit's Clock; natively scootui's display face, the opsz axis at its maximum). Native scootui draws any weight (text/face.rs) by CSS's nearest-face rule, so 300 draws as 300 only where the family has a Light face; otherwise the nearest lighter face if there is one, else Regular. The clock is the auth kit's Clock, its colon two dots placed by hand as scootui's ClockPainter places them.",
} satisfies LabApproximation
