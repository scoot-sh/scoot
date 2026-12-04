// Which slot the editor's token tabs edit (Look, Contrast, Apps, Gaps and
// File): A, the look on the stage, or B, the compare look. The switch is in
// the editor's head (EditorPanel.vue). Tabs whose actions name their own
// slot (Seeds, Generate, Scene and Bar) do not follow it.
//
// Module scope, not a component's: the editor can be hidden and shown, and
// the tabs mount one at a time, but they all edit the same slot.

import { computed, ref, watch } from "vue"
import type { Slot } from "../edit"
import { applyPreset, state } from "../state"

const chosen = ref<Slot>("a")

/** The slot the token tabs edit: B only while there is a look B. */
export const editSlot = computed<Slot>(() => (chosen.value === "b" && state.compare ? "b" : "a"))

/** The edited slot's look and desktop config. */
export const editLook = computed(() => (editSlot.value === "b" && state.compare ? state.compare.look : state.look))
export const editDesktop = computed(() => (editSlot.value === "b" && state.compare ? state.compare.desktop : state.desktop))

/** "slot A" or "slot B", for labels and notes. */
export const editSlotName = computed(() => `slot ${editSlot.value.toUpperCase()}`)

/** What the last switch did, for the switch's live region: "" until a change. */
export const slotNote = ref("")

/**
 * Edit slot A or B. Slot B is the compare look: with compare off, it turns
 * compare on with slot A's shipped look, without A's edits
 * (lab.compare(name) does the same), as
 * the Seeds, Generate and Scene tabs do.
 */
export function setEditSlot(slot: Slot) {
  if (slot !== "a" && slot !== "b") return
  if (slot === "b" && !state.compare) applyPreset(state.basePreset, "b")
  chosen.value = slot === "b" && state.compare ? "b" : "a"
  const look = editLook.value
  slotNote.value =
    chosen.value === "b"
      ? `Editing slot B, ${look.title ?? look.name}. The Look, Contrast, Apps, Gaps and File tabs edit it.`
      : slot === "b"
        ? "Slot B could not be turned on; editing slot A."
        : `Editing slot A, ${look.title ?? look.name}.`
}

// Compare turned off while B was edited: back to A, and say so. The
// computed above already falls back; this keeps the switch and the note
// in step with it.
watch(
  () => state.compare === null,
  (off) => {
    if (off && chosen.value === "b") {
      chosen.value = "a"
      slotNote.value = "Compare is off, so slot B is gone: editing slot A."
    }
  },
  // At once: compare turned on and off within one tick still counts.
  { flush: "sync" },
)
