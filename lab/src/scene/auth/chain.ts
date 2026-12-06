// Keyboard-only navigation for an auth screen (brief §1.7): Tab and
// Shift+Tab walk the screen's focus chain (every `[data-chain]` control in
// order, wrapping both ways, as scootui's FocusChain does), Escape from a
// control backs out to the password field, and a printable key while focus
// is off the field moves focus to the field and types it, so nothing the
// user types is lost. Up/Down, Enter and Space belong to the focused
// control (the user list, the session chip, the buttons).
//
// Native twin: scootui's entry::AuthChain, which also names the stops'
// kinds (a button activates on Enter and Space, a picker takes Up and
// Down) that the DOM gives the lab for free.
//
// Keys are stopped at the screen, so the lab's own shortcuts (Escape
// closes the lock mock) do not fire while an auth screen has focus.

import type { Ref } from "vue"

export interface ChainOptions {
  /** A printable key arrived while focus was off the field: type it there. */
  typeIntoField?: (count: number) => void
  /** Whether typing off the field may move focus to it (the greeter: only once a user is chosen). */
  canType?: () => boolean
}

/** The chain's members in DOM order, skipping disabled and hidden ones. */
export function chainOf(root: HTMLElement): HTMLElement[] {
  return [...root.querySelectorAll<HTMLElement>("[data-chain]")].filter(
    (el) => !(el as HTMLButtonElement).disabled && el.getAttribute("aria-disabled") !== "true" && el.tabIndex >= 0 && el.offsetParent !== null,
  )
}

// Node.compareDocumentPosition's bits, spelled out so the helper runs
// outside a DOM.
const PRECEDING = 2
const FOLLOWING = 4

/**
 * The member `delta` steps from `from` (wrapping). When `from` is not a
 * member (focus parked on a field that went off in a lockout), the nearest
 * member after it in document order (before it, going back), as scootui's
 * AuthChain walks on from a parked stop; with nothing focused, the first
 * (or last).
 */
export function stepFrom(list: readonly HTMLElement[], from: Element | null, delta: number): HTMLElement | null {
  if (!list.length) return null
  const i = from ? list.findIndex((el) => el === from || el.contains(from)) : -1
  if (i >= 0) return list[(((i + delta) % list.length) + list.length) % list.length]!
  if (from && from.compareDocumentPosition) {
    const side = delta < 0 ? PRECEDING : FOLLOWING
    const near = delta < 0 ? [...list].reverse() : list
    const next = near.find((el) => from.compareDocumentPosition(el) & side)
    if (next) return next
  }
  return list[delta < 0 ? list.length - 1 : 0]!
}

export function useFocusChain(root: Ref<HTMLElement | null>, opts: ChainOptions = {}) {
  function field(): HTMLElement | null {
    return root.value?.querySelector<HTMLElement>("[data-field]") ?? null
  }
  function onKeydown(e: KeyboardEvent) {
    const el = root.value
    if (!el) return
    const active = document.activeElement
    const onField = !!active && !!field()?.contains(active)
    if (e.key === "Tab" && !e.altKey && !e.ctrlKey && !e.metaKey) {
      const next = stepFrom(chainOf(el), active, e.shiftKey ? -1 : 1)
      next?.focus({ focusVisible: true } as FocusOptions)
      e.preventDefault()
    } else if (e.key === "Escape" && !onField) {
      field()?.focus()
      e.preventDefault()
    } else if (!onField && [...e.key].length === 1 && e.key !== " " && !e.ctrlKey && !e.metaKey && !e.altKey && active?.tagName !== "INPUT") {
      // Letters on the user list are its type-ahead; it stops them itself.
      if (opts.canType && !opts.canType()) return
      // A field that is off (a lockout) takes nothing: the key goes
      // nowhere, as natively.
      const f = field()
      if (!f || f.tabIndex < 0 || f.getAttribute("aria-disabled") === "true") return
      f.focus()
      opts.typeIntoField?.(1)
      e.preventDefault()
    }
    e.stopPropagation()
  }
  return { onKeydown, focusField: () => field()?.focus() }
}
