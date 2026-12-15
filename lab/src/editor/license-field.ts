// The Look tab's `license` field, as the kept-license note's button reaches
// it: the note sits with the wallpaper fields, the field under About.

/** The license field's control: TokenField names each control by its token path. */
const LICENSE_FIELD = '[aria-label="license"]'

/**
 * Bring the license field into view and focus it. False when `root` holds
 * no license field (or there is no root): nothing moved.
 */
export function focusLicenseField(root: ParentNode | null | undefined): boolean {
  const field = root?.querySelector<HTMLElement>(LICENSE_FIELD)
  if (!field) return false
  field.scrollIntoView({ block: "center" })
  field.focus({ preventScroll: true })
  return true
}

/** How long after a click, and how far from it, the next press is that click's double-click (the common desktop defaults). */
export const DOUBLE_CLICK_MS = 500
export const DOUBLE_CLICK_PX = 8

/** The events of one press, in the order the browser sends them. */
const PRESS = ["pointerdown", "mousedown", "pointerup", "mouseup", "click", "dblclick"] as const

/** The guard the last pointer click armed, if any. */
let disarm: (() => void) | null = null

/**
 * The "Edit license" button: focus the license field and, after a pointer
 * click, keep it focused through the rest of a double-click. The click
 * scrolls the panel, so the double-click's second press lands on whatever
 * slid under the pointer: it would take the focus (or toggle a control).
 * That press, near the click and within the double-click interval, is
 * swallowed whole; any other press disarms the guard and goes through. A
 * keyboard click (detail 0) arms nothing.
 */
export function editLicense(root: ParentNode | null | undefined, click: MouseEvent): boolean {
  disarm?.()
  if (!focusLicenseField(root)) return false
  const win = click.view
  if (click.detail > 0 && win) guardDoubleClick(win, click)
  return true
}

function guardDoubleClick(win: EventTarget, click: MouseEvent) {
  // Waiting for the second press; then swallowing it until its dblclick (or the next press).
  let swallowing = false
  const on = (e: Event) => {
    const m = e as MouseEvent
    if (e.type === "pointerdown") {
      if (swallowing) return off()
      const near = Math.abs(m.clientX - click.clientX) <= DOUBLE_CLICK_PX && Math.abs(m.clientY - click.clientY) <= DOUBLE_CLICK_PX
      if (!near || m.timeStamp - click.timeStamp > DOUBLE_CLICK_MS) return off()
      swallowing = true
    }
    // A keyboard click (detail 0) is never part of a press.
    if (!swallowing || (e.type === "click" && m.detail === 0)) return
    e.preventDefault()
    e.stopImmediatePropagation()
    if (e.type === "dblclick") off()
  }
  // Capture on the window: the guard runs before anything under the pointer hears the press.
  const capture = { capture: true }
  const off = () => {
    for (const type of PRESS) win.removeEventListener(type, on, capture)
    if (disarm === off) disarm = null
  }
  for (const type of PRESS) win.addEventListener(type, on, capture)
  disarm = off
}
