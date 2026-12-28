import type { LabApproximation } from "../types"

export default {
  id: "auth-clock-digits",
  what: "The auth kit's clock (Clock.vue) is native as scootui's ClockPainter (blood/scootui/draw/text_clock.blood): the kicker, above, below and inline layouts, the hand-placed colon and the minute tick. Its tabular digits differ in kind: the lab asks the font for tnum (Inter's own tabular figures), native centers each digit in the widest digit's advance (Digits::Tabular), so a digit can sit up to a pixel or two apart at 160 px. Both draw the time in Inter's display optical size: the lab through the variable Inter's opsz axis (font-optical-sizing), native through scootui's display face (the variable file's opsz at its maximum, or a collection's Inter Display faces), the date in the text face. The date's names are English natively; the lab formats them with Intl in the Clock's locale prop, en-US by default, which gives the same words.",
} satisfies LabApproximation
