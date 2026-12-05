<script setup lang="ts">
// scootgreet's login screen (https://linear.app/yackey-labs/document/scootgreet-design-def78e92022a, ux-brief
// https://linear.app/yackey-labs/document/lock-screen-and-greeter-ux-brief-for-the-scootui-input-components-d8bf3b337bdf §2), lab-only: no native
// greeter UI exists yet (fidelity.ts, gap:greeter). It runs before any
// session, so Desktop.vue draws it over the look's wallpaper alone: no bar,
// no windows.
//
// Four directions own the composition; the widgets inside are shared
// placeholders for the pending scootui input components, and every state is
// greetView's (src/greet.ts):
//
// - editorial (C, the default): the text column in the third opposite the
//   wallpaper's subject, one left edge like a magazine cover: the date as a
//   kicker, the clock, the user, the field, the session chip and the message
//   row. A scrim baked over the wallpaper, strongest behind the text and
//   lightest over the subject, keeps the subject vivid. Power sits in the
//   subject's corner, far from the field. A centered or absent composition
//   falls back to the hero direction.
// - hero (B): centered, the clock first, the avatar and field under it.
// - card (A): the clock over a frosted card holding the user and field.
// - column: the form in a frosted 1/3 column at the left edge, where the
//   session's first column will open (an alternate of scoot's own).
//
// Native cost per element is in fidelity.ts (gap:greeter): the scrim, glow
// and any blur are baked once per output size, everything is static between
// keystrokes, and the clock is the only idle wake (once a minute).
import { computed } from "vue"
import { OUTPUTS, state } from "../../state"
import { greetView } from "../../greet"
import { clockPx, editorialSide, editorialX, GLOW_ALPHA, GREET, greetColors, SCRIM, sizeClass } from "../../tokens/greet"
import { columnWidth } from "../layout"
import { rgba } from "../../tokens/color"
import { cornerShape, shadowCss, useTheme } from "../theme"
import GreetForm from "./GreetForm.vue"
import GreetPower from "./GreetPower.vue"

const t = useTheme()
const g = computed(() => state.greet)
const view = computed(() => greetView(g.value))
const p = computed(() => t.value.r.palette)
const c = computed(() => greetColors(p.value))
const dark = computed(() => t.value.r.polarity === "dark")
const out = computed(() => OUTPUTS[state.output])
const sz = computed(() => sizeClass(out.value.h))
const gap = computed(() => t.value.desktop.layout.gap)

// The scene's composition decides the editorial side; a photo has none, so it centers.
const composition = computed(() => (state.photo ? undefined : t.value.look.lab?.["wallpaper-scene"]?.composition))
const side = computed(() => editorialSide(composition.value, out.value.w, out.value.h))
// The direction actually drawn: editorial falls back to hero where it has no side.
const drawn = computed(() => (g.value.variant === "editorial" && side.value === "center" ? "hero" : g.value.variant))

// The clock: the lab's fixed sample time, a 12 h hero without its am/pm
// (brief §1.2), so captures are reproducible. Native ticks once a minute.
const clock = computed(() => {
  const raw = (state.clock ?? "9:06").replace(/\s*[ap]m$/i, "")
  const [h, m] = raw.split(":")
  return { h: h ?? raw, m: m ?? "" }
})
const date = "Tuesday, December 1"
const cpx = computed(() => clockPx(out.value.h))

const scrim = computed(() => (dark.value ? SCRIM.dark : SCRIM.light))
const backdrop = computed(() => {
  const k = c.value.scrim
  const s = scrim.value
  const glow = rgba(p.value.accent, (dark.value ? GLOW_ALPHA.dark : GLOW_ALPHA.light) / 255)
  const r = Math.round(0.9 * cpx.value * 2.4)
  if (drawn.value === "editorial") {
    const x = editorialX(out.value.w)
    const toward = side.value === "left" ? "90deg" : "270deg"
    const cx = side.value === "left" ? x + cpx.value * 1.2 : out.value.w - x - cpx.value * 1.2
    return {
      background: `radial-gradient(${r}px ${Math.round(r * 0.62)}px at ${Math.round(cx)}px var(--g-clock-y), ${glow}, transparent 70%), linear-gradient(${toward}, ${rgba(k, s.text)} 0%, ${rgba(k, s.text)} 34%, ${rgba(k, s.subject)} 68%, ${rgba(k, s.subject)} 100%)`,
    }
  }
  if (drawn.value === "hero")
    return { background: `radial-gradient(${r}px ${Math.round(r * 0.62)}px at 50% var(--g-clock-y), ${glow}, transparent 70%), ${rgba(k, s.flat)}` }
  return { background: rgba(k, s.panel) }
})

const vars = computed(() => {
  const k = c.value
  return {
    "--g-fg": k.fg,
    "--g-body": k.body,
    "--g-body-wall": rgba(k.fg, 0.84),
    "--g-faint": k.faint,
    "--g-field": rgba(k.field, k.panelAlpha),
    "--g-field-rest": rgba(k.field, k.panelAlpha * GREET.field.restAlpha),
    "--g-chip": rgba(k.panel, GREET.chip.alpha),
    "--g-selected": rgba(k.selected, k.panelAlpha),
    "--g-hairline": rgba(k.fg, 26 / 255),
    "--g-accent": k.accent,
    "--g-accent-fg": k.accentFg,
    "--g-urgent": k.urgent,
    "--g-urgent-fg": k.urgentFg,
    "--g-halo": rgba(p.value.background, GREET.ring.halo),
    "--g-ring-glow": `0 0 6px 2px ${rgba(k.accent, 0.35)}`,
    "--g-panel-a": rgba(k.panel, k.panelAlpha),
    "--g-panel-solid": k.panel,
    "--g-blur": "30px",
    "--g-radius": Math.max(t.value.r.radius, 12) + "px",
    "--g-shadow": shadowCss(t.value.r.effects.shadow),
    "--g-contact": dark.value ? "0 2px 8px rgb(0 0 0 / 0.25)" : `0 2px 8px ${rgba(p.value.foreground, 0.08)}`,
    // A lit top edge on dark looks only (white at the ladder's highlight step, 15/255).
    "--g-lit": dark.value ? "inset 0 1px 0 rgb(255 255 255 / 0.06)" : "inset 0 0 0 0 transparent",
    "--g-on-wall": "none",
    "--g-field-h": GREET.field.height[sz.value] + "px",
    "--g-field-w": GREET.field.width[sz.value] + "px",
    "--g-clock": cpx.value + "px",
    "--g-clock-weight": dark.value ? "300" : "400",
    "--g-clock-y": drawn.value === "hero" ? `${Math.round(out.value.h * 0.24 + cpx.value * 0.7)}px` : "var(--g-clock-y-ed)",
    "--g-x": editorialX(out.value.w) + "px",
    fontFamily: "var(--font-ui)",
    ...cornerShape(t.value),
  }
})
// The editorial stack is centered vertically; its clock sits about here.
const clockYEditorial = computed(() => Math.round(out.value.h * (g.value.users === "list" ? 0.27 : 0.34)))
const columnW = computed(() => columnWidth(out.value.w - 2 * gap.value, gap.value, GREET.column.proportion))
</script>

<template>
  <div
    class="greeter"
    :class="[drawn, 'side-' + side, { small: sz === 1 }]"
    :style="{ ...vars, '--g-clock-y-ed': clockYEditorial + 'px' }"
    data-surface="greeter"
    :data-greet-variant="g.variant"
    :data-greet-drawn="drawn"
    :data-greet-scenario="g.scenario"
    role="region"
    aria-label="Login"
  >
    <div class="scrim" :style="backdrop" />

    <!-- Editorial (C) -->
    <section v-if="drawn === 'editorial'" class="ed" :class="side">
      <div class="kicker">{{ date }}</div>
      <div class="time"><span>{{ clock.h }}</span><span class="colon">:</span><span>{{ clock.m }}</span></div>
      <div class="ed-form">
        <GreetForm :view="view" who="rows" />
      </div>
    </section>

    <!-- Hero clock (B) -->
    <section v-else-if="drawn === 'hero'" class="hero">
      <div class="date">{{ date }}</div>
      <div class="time"><span>{{ clock.h }}</span><span class="colon">:</span><span>{{ clock.m }}</span></div>
      <div class="hero-form">
        <GreetForm :view="view" who="stack" align="center" session-up />
      </div>
    </section>

    <!-- Calm card (A) -->
    <section v-else-if="drawn === 'card'" class="cardwrap">
      <div class="time"><span>{{ clock.h }}</span><span class="colon">:</span><span>{{ clock.m }}</span></div>
      <div class="date">{{ date }}</div>
      <div class="panel calm" :style="{ width: GREET.card.width + 'px' }">
        <GreetForm :view="view" who="stack" align="center" />
      </div>
    </section>

    <!-- First column -->
    <section v-else class="panel colpanel" :style="{ left: gap + 'px', top: gap + 'px', bottom: gap + 'px', width: columnW + 'px' }">
      <div class="kicker">{{ date }}</div>
      <div class="time"><span>{{ clock.h }}</span><span class="colon">:</span><span>{{ clock.m }}</span></div>
      <div class="col-form">
        <GreetForm :view="view" who="rows" session-up />
      </div>
    </section>

    <GreetPower :confirm="g.confirm" class="power" :class="drawn === 'editorial' && side === 'right' ? 'at-left' : 'at-right'" />
  </div>
</template>

<style scoped>
.greeter {
  position: absolute;
  inset: 0;
  z-index: 70;
  color: var(--g-fg);
  isolation: isolate;
}
.scrim {
  position: absolute;
  inset: 0;
}
.time {
  font-size: var(--g-clock);
  line-height: 0.92;
  font-weight: var(--g-clock-weight);
  letter-spacing: -0.02em;
  font-variant-numeric: tabular-nums;
  color: var(--g-fg);
  white-space: nowrap;
}
/* The colon at 70 %, raised onto the digits' center (scootui has no calt). */
.colon {
  display: inline-block;
  opacity: 0.7;
  transform: translateY(-0.07em);
  /* Inter's tabular colon takes a digit's advance; pull the digits in around it. */
  margin: 0 -0.045em;
}
.kicker {
  font-size: 13px;
  font-weight: 600;
  letter-spacing: 0.08em;
  text-transform: uppercase;
  color: var(--g-fg);
  opacity: 0.8;
  margin-bottom: 14px;
}
.date {
  font-size: calc(var(--g-clock) * 0.14);
  font-weight: 500;
  color: var(--g-fg);
}

/* Editorial */
.ed {
  position: absolute;
  top: 0;
  bottom: 0;
  display: flex;
  flex-direction: column;
  justify-content: center;
  padding-bottom: 2%;
}
.ed.left {
  left: var(--g-x);
}
.ed.right {
  right: var(--g-x);
}
.ed .time {
  margin-left: -0.05em;
}
.ed-form {
  margin-top: 44px;
}
.small .ed-form {
  margin-top: 28px;
}

/* Hero */
.hero {
  position: absolute;
  inset: 0;
  display: flex;
  flex-direction: column;
  align-items: center;
  padding-top: 18vh;
}
.hero .date {
  margin-bottom: 6px;
}
.hero-form {
  position: absolute;
  left: 50%;
  top: 58%;
  translate: -50% 0;
}

/* Card */
.cardwrap {
  position: absolute;
  inset: 0;
  display: flex;
  flex-direction: column;
  align-items: center;
  padding-top: 12%;
}
.cardwrap .date {
  margin: 8px 0 36px;
}
.panel {
  box-sizing: border-box;
  background: var(--g-panel-a);
  backdrop-filter: blur(var(--g-blur)) saturate(1.1);
  -webkit-backdrop-filter: blur(var(--g-blur)) saturate(1.1);
  border-radius: var(--g-radius);
  box-shadow:
    var(--g-lit),
    inset 0 0 0 1px var(--g-hairline),
    var(--g-shadow);
}
.calm {
  padding: 32px 40px 24px;
  display: flex;
  justify-content: center;
}
/* Inside the card, messages wrap within it (two lines at most) instead of running past its edge. */
.calm :deep(.msgs) {
  max-width: 100%;
  width: auto;
}

/* Column */
.colpanel {
  position: absolute;
  display: flex;
  flex-direction: column;
  padding: 0 40px;
  justify-content: center;
}
.col-form {
  margin-top: 40px;
}

.power {
  position: absolute;
  bottom: 24px;
}
.power.at-right {
  right: 24px;
}
.power.at-left {
  left: 24px;
}
</style>
