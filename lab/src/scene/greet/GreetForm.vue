<script setup lang="ts">
// The login form every direction places (ux-brief §2, "Greeter in the same
// grammar"): who, the conversation's finished steps, its live prompt(s), and
// one row under them with the message lines, then the session chip.
//
// Who, by mode:
// - typed (the default, nothing enumerated): a Username field, then Password;
// - list (the config's `users`): every listed user as a 56 px row, the
//   chosen one with the selected fill, the user's hue wash and a check;
//   "Other…" last. `who="stack"` draws the chosen user as a 64 px avatar over
//   the name instead (the centered directions), the rest as 40 px avatars.
//
// The avatar and the list are placeholders for scootui's "user and avatar
// picker", the chip and its popup for its "session picker" (both pending).
import { computed } from "vue"
import { CAPS_TEXT, type GreetRow, type GreetView } from "../../greet"
import { userColor } from "../../tokens/greet"
import { rgba } from "../../tokens/color"
import { WASH_ALPHA, WASH_REACH_PCT } from "../../tokens/surface"
import { useTheme } from "../theme"
import GreetField from "./GreetField.vue"
import { PATH } from "./icons"

const props = withDefaults(defineProps<{ view: GreetView; who?: "rows" | "stack"; align?: "start" | "center"; sessionUp?: boolean }>(), {
  who: "rows",
  align: "start",
  sessionUp: false,
})
const t = useTheme()
const p = computed(() => t.value.r.palette)
const tile = (name: string) => {
  const c = userColor(name, p.value)
  return { background: c.fill, color: c.ink }
}
const wash = (name: string) => `linear-gradient(90deg, ${rgba(userColor(name, p.value).fill, WASH_ALPHA / 255)}, transparent ${WASH_REACH_PCT}%)`
const nameField = computed(() => props.view.fields.find((f) => f.id === "user") ?? null)
const prompts = computed(() => props.view.fields.filter((f) => f.id !== "user"))
const others = computed<GreetRow[]>(() => props.view.list?.filter((u) => !u.chosen) ?? [])
</script>

<template>
  <div class="gform" :class="align" data-greet-form>
    <!-- Stack: the chosen user large, the others as small avatars above it. -->
    <div v-if="view.user && who === 'stack'" class="stack">
      <div v-if="others.length" class="others" role="listbox" aria-label="Users">
        <span v-for="u in others" :key="u.name" class="av s40" :style="tile(u.name)" role="option" :aria-label="u.title">{{ u.initials }}</span>
        <span class="av s40 other" role="option" aria-label="Other…">
          <svg viewBox="0 0 24 24" width="18" height="18" aria-hidden="true"><path d="M11 5h2v6h6v2h-6v6h-2v-6H5v-2h6z" fill="currentColor" /></svg>
        </span>
      </div>
      <span class="av s64" :style="tile(view.user.name)">{{ view.user.initials }}</span>
      <div class="name">{{ view.user.title }}</div>
      <div v-if="view.user.sub" class="sub">{{ view.user.sub }}</div>
    </div>
    <!-- Rows: the config's list, "Other…" last. -->
    <div v-else-if="view.list" class="rows" role="listbox" aria-label="Users">
      <div
        v-for="u in view.list"
        :key="u.name"
        class="urow"
        :class="{ chosen: u.chosen }"
        role="option"
        :aria-selected="u.chosen"
        :style="u.chosen ? { backgroundImage: wash(u.name) } : undefined"
      >
        <span class="av s40" :style="tile(u.name)">{{ u.initials }}</span>
        <span class="who">
          <span class="title">{{ u.title }}</span>
          <span v-if="u.sub" class="sub">{{ u.sub }}</span>
        </span>
        <svg v-if="u.chosen" viewBox="0 0 24 24" width="18" height="18" class="check" aria-hidden="true"><path :d="PATH.check" fill="currentColor" /></svg>
      </div>
      <div class="urow" role="option" aria-selected="false">
        <span class="av s40 other"><svg viewBox="0 0 24 24" width="18" height="18" aria-hidden="true"><path d="M11 5h2v6h6v2h-6v6h-2v-6H5v-2h6z" fill="currentColor" /></svg></span>
        <span class="who"><span class="title quiet">Other…</span></span>
      </div>
    </div>

    <!-- The typed name first, then the finished prompts, then the live ones. -->
    <GreetField v-if="nameField" :field="nameField" :layout="view.layout" />
    <div v-for="d in view.done" :key="d.label" class="done">
      <svg viewBox="0 0 24 24" width="16" height="16" aria-hidden="true"><path :d="PATH.check" fill="currentColor" /></svg>
      <span>{{ d.label }}</span>
    </div>
    <template v-for="f in prompts" :key="f.id">
      <!-- A prompt other than "Password" stays readable once the field has content (the placeholder is gone). -->
      <div v-if="f.prompt !== 'Password' && (f.echo ? !!f.text : f.dots > 0)" class="plabel" data-greet-prompt>{{ f.prompt }}</div>
      <GreetField :field="f" :layout="view.layout" :shake="view.shake && f.id === 'secret'" />
    </template>
    <div v-if="view.hints.length || view.messages.length" class="msgs" role="status">
      <div v-for="h in view.hints" :key="h" class="msg hint" :class="h === CAPS_TEXT ? 'caps' : 'checking'" data-greet-hint>{{ h }}</div>
      <div v-for="(m, i) in view.messages" :key="i" class="msg" :class="m.kind" :data-greet-message="m.kind">{{ m.text }}</div>
    </div>

    <div class="under">
      <div v-if="view.sessionChip" class="chipwrap">
        <button type="button" class="chip" :class="{ on: view.sessionOpen }" :aria-label="`Session ${view.session}`" :aria-expanded="view.sessionOpen" data-greet-session>
          {{ view.session }}
          <svg viewBox="0 0 24 24" width="14" height="14" aria-hidden="true"><path :d="PATH.chevron" fill="currentColor" /></svg>
        </button>
        <div v-if="view.sessionOpen" class="popup" :class="{ up: sessionUp }" role="listbox" aria-label="Sessions">
          <div v-for="s in view.sessions" :key="s.name" class="prow" :class="{ chosen: s.chosen }" role="option" :aria-selected="s.chosen">
            <span>{{ s.name }}</span>
            <svg v-if="s.chosen" viewBox="0 0 24 24" width="15" height="15" aria-hidden="true"><path :d="PATH.check" fill="currentColor" /></svg>
          </div>
        </div>
      </div>
    </div>
  </div>
</template>

<style scoped>
.gform {
  display: flex;
  flex-direction: column;
  gap: 12px;
  width: var(--g-field-w);
}
.gform.center {
  align-items: center;
}
.av {
  border-radius: 50%;
  display: grid;
  place-items: center;
  font-weight: 600;
  flex: none;
  letter-spacing: 0.01em;
}
.s64 {
  width: 64px;
  height: 64px;
  font-size: 26px;
}
.s40 {
  width: 40px;
  height: 40px;
  font-size: 16px;
}
.av.other {
  background: var(--g-panel-a);
  color: var(--g-body);
  box-shadow: inset 0 0 0 1px var(--g-hairline);
}
.stack {
  display: flex;
  flex-direction: column;
  align-items: center;
  gap: 8px;
  margin-bottom: 6px;
}
.others {
  display: flex;
  gap: 10px;
  margin-bottom: 14px;
}
.others .av {
  opacity: 0.9;
}
.name {
  font-size: 20px;
  font-weight: 500;
  color: var(--g-fg);
  text-shadow: var(--g-on-wall);
}
.sub {
  font-size: 13px;
  color: var(--g-body);
}
.rows {
  display: flex;
  flex-direction: column;
  margin: 0 -6px 4px;
}
.urow {
  display: flex;
  align-items: center;
  gap: 12px;
  height: 56px;
  padding: 0 12px 0 8px;
  border-radius: 8px;
}
.urow.chosen {
  background-color: var(--g-selected);
}
.who {
  flex: 1;
  display: flex;
  flex-direction: column;
  min-width: 0;
}
.title {
  font-size: 16px;
  font-weight: 500;
  color: var(--g-fg);
  white-space: nowrap;
  overflow: hidden;
  text-overflow: ellipsis;
}
.title.quiet {
  font-weight: 400;
  color: var(--g-body);
}
.urow .sub {
  line-height: 16px;
}
.check {
  color: var(--g-accent);
}
.done {
  display: flex;
  align-items: center;
  gap: 8px;
  height: 24px;
  padding: 0 20px;
  font-size: 14px;
  color: var(--g-fg);
}
.plabel {
  padding: 0 20px;
  margin-bottom: -4px;
  font-size: 13px;
  font-weight: 500;
  color: var(--g-body-wall);
}
.done svg {
  color: var(--g-accent);
}
.under {
  display: flex;
  min-height: 28px;
  width: 100%;
}
.center .under {
  justify-content: center;
}
.chipwrap {
  position: relative;
  flex: none;
}
.chip {
  all: unset;
  box-sizing: border-box;
  height: 28px;
  padding: 0 8px 0 12px;
  border-radius: 999px;
  display: inline-flex;
  align-items: center;
  gap: 4px;
  font-size: 13px;
  color: var(--g-body);
  background: var(--g-chip);
  box-shadow: inset 0 0 0 1px var(--g-hairline);
}
.chip.on {
  color: var(--g-fg);
  box-shadow:
    0 0 0 2px var(--g-accent),
    0 0 0 3px var(--g-halo);
}
.popup {
  position: absolute;
  left: 0;
  top: calc(100% + 8px);
  min-width: 180px;
  box-sizing: border-box;
  padding: 8px;
  border-radius: 12px;
  background: var(--g-panel-solid);
  box-shadow:
    var(--g-lit),
    inset 0 0 0 1px var(--g-hairline),
    0 10px 28px rgb(0 0 0 / 0.3);
  z-index: 5;
}
.popup.up {
  top: auto;
  bottom: calc(100% + 8px);
}
.prow {
  height: 34px;
  padding: 0 6px 0 10px;
  margin: 0 -2px;
  border-radius: 8px;
  display: flex;
  align-items: center;
  justify-content: space-between;
  font-size: 14px;
  color: var(--g-body);
}
.prow.chosen {
  background: var(--g-selected);
  color: var(--g-fg);
}
.prow svg {
  color: var(--g-accent);
}
/* Up to MAX_MESSAGES rows (greet.ts bounds each to 512 bytes); each row
   is clamped to two lines here, and the row may run past the field toward
   the output's edge (24 px short of it), so the brief's longest string,
   "That username and password didn't match. Try again.", stays on one line. */
.msgs {
  display: flex;
  flex-direction: column;
  gap: 2px;
  padding: 0 20px;
  width: max-content;
  max-width: calc(var(--g-field-w) + var(--g-x, 152px) - 44px);
  box-sizing: border-box;
}
.center .msgs {
  align-items: center;
  text-align: center;
}
.msg {
  font-size: 14px;
  line-height: 20px;
  color: var(--g-fg);
  text-shadow: var(--g-on-wall);
  overflow-wrap: anywhere;
  display: -webkit-box;
  -webkit-line-clamp: 2;
  -webkit-box-orient: vertical;
  overflow: hidden;
}
/* The Caps line is a warning (weight 500, never urgent); "Signing in…" and PAM's info are quieter. */
.msg.caps {
  font-weight: 500;
}
.msg.checking,
.msg.info {
  color: var(--g-body-wall);
}
</style>

<style scoped>
/* At most 5 rows, 4 on an 800-class output, then a 24 px fade at the clipped edge (ux-brief §1.9; scrolls natively). */
.rows {
  max-height: calc(5 * 56px);
  overflow: hidden;
}
:global(.greeter.small) .rows {
  max-height: calc(4 * 56px);
  mask-image: linear-gradient(#000 calc(100% - 24px), transparent);
}
</style>
