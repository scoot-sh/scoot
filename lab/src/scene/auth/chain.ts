// Keyboard-only navigation for an auth screen (brief §1.7): Tab and
// Shift+Tab walk the screen's focus chain (every `[data-chain]` control in
// order, wrapping both ways, as scootui's FocusChain does), Escape from a
// control backs out to the password field, and a printable key while focus
// is off the field moves focus to the field and types it, so nothing the
// user types is lost; in the user picker's open menu (`[data-user-picker]`,
// expanded) every printable key is the menu's (letters its type-ahead,
// anything else nothing), as natively, and on its closed row a key types
// into the field as on any control. Up/Down, Enter and Space belong to the focused
// control (the user list, the session chip, the buttons).
//
// Native twin: scootui's entry::AuthChain, which also names the stops'
// kinds (a button activates on Enter and Space, a picker takes Up and
// Down) that the DOM gives the lab for free.
//
// Keys are stopped at the screen, so the lab's own shortcuts (Escape
// closes the lock mock) do not fire while an auth screen has focus.
//
// When the focused control goes off (a button disabled, the field in a
// lockout), focus parks on it as natively: every key but Tab is ignored
// until it comes back, a Tab walks on from it, or the pointer picks
// another control. The field goes off by aria-disabled and keeps DOM
// focus; a disabled button loses it (the browser blurs it to the body,
// where keys skip the screen and Tab can leave it), so the screen itself
// takes focus and remembers the button, and gives focus back if the
// button comes back first. While it holds focus for the button the screen
// is a group named for it ("Restart, unavailable"), so a screen reader says
// where focus is. Focus leaving the screen for the rest of the page (a
// click outside) unparks it and puts the screen back as it was: natively
// the lock holds the keyboard, so a park never outlives the screen's focus.
// The browser window losing focus (another app, DevTools) is not focus
// leaving the screen: the page keeps it there, so the park stays.

import { getCurrentScope, onScopeDispose, watch, type Ref } from "vue"

export interface ChainOptions {
  /** A printable key arrived while focus was off the field: type it there. */
  typeIntoField?: (count: number) => void
  /** Whether typing off the field may move focus to it (the greeter: only once a user is chosen). */
  canType?: () => boolean
  /** Shift+Tab left the field for the control before it: the greeter goes back to who signs in (its login cancelled, the name kept), as scootgreet's Shift+Tab after the username does. */
  backFromField?: () => void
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

/** What the screen does with a key (`routeKey`). */
export type KeyRoute =
  /** Tab or Shift+Tab: walk the chain by `delta`. */
  | { kind: "step"; delta: 1 | -1 }
  /** Escape off the field: back out to it. */
  | { kind: "field" }
  /** A printable key off the field: move to the field and type it there. */
  | { kind: "type" }
  /** Nothing happens, and nothing else sees the key (focus parked, Escape or typing with the field off, typing before the greeter can type). */
  | { kind: "ignore" }
  /** The focused control had it; stop it at the screen. */
  | { kind: "control" }

/** The key and where focus is, as `routeKey` reads them. */
export interface KeyState {
  key: string
  shift: boolean
  ctrl: boolean
  alt: boolean
  meta: boolean
  /** Focus is on (or in) the password field. */
  onField: boolean
  /** Focus is in a text input (a typed username), which takes its own letters. */
  inInput: boolean
  /** Focus is on the user picker with its menu open, which takes every printable key. */
  onPicker: boolean
  /** Focus is parked on a control that went off. */
  parked: boolean
  /** The field takes focus and typing (not off, not in a lockout). */
  fieldLive: boolean
  /** Typing off the field may move to it (the greeter: once a user is chosen). */
  canType: boolean
}

/** Where a key goes: the twin of scootui's AuthChain::key for what the DOM does not already do. */
export function routeKey(k: KeyState): KeyRoute {
  if (k.key === "Tab" && !k.alt && !k.ctrl && !k.meta) return { kind: "step", delta: k.shift ? -1 : 1 }
  if (k.parked) return { kind: "ignore" }
  if (k.onField) return { kind: "control" }
  // A field that is off (a lockout) takes nothing: the key goes nowhere.
  // Natively a key that would type, pressed on the power row, still takes
  // focus back to the closed field and closes an open confirm; the lab's
  // off field cannot hold focus (gap:auth-power-actions).
  if (k.key === "Escape") return k.fieldLive ? { kind: "field" } : { kind: "ignore" }
  const printable = [...k.key].length === 1 && k.key !== " " && !k.ctrl && !k.meta && !k.alt && !k.inInput
  if (!printable) return { kind: "control" }
  // Every printable key in the open user menu is the menu's, as natively:
  // letters are its type-ahead (it stops them itself), and a digit or
  // punctuation does nothing there rather than jump to the field. On the
  // closed row a key types, so a password typed there is never taken for
  // a person.
  if (k.onPicker) return { kind: "control" }
  // Otherwise a key the field cannot take goes nowhere, as natively: it
  // never reaches the lab's own shortcuts.
  if (!k.canType || !k.fieldLive) return { kind: "ignore" }
  return { kind: "type" }
}

/** The parked screen's accessible name: the control focus is held on, said to be unavailable unless its name already says so. */
export function parkedLabel(name: string | null | undefined): string {
  const n = name?.trim()
  if (!n) return "Unavailable control"
  return /\b(not available|unavailable)\b/i.test(n) ? n : `${n}, unavailable`
}

/**
 * Whether focus leaving `target` for `related` parks it: a chain control
 * that went off (it is no longer a member) lost focus to nothing.
 */
export function parksOn(target: Element | null, related: Element | null, members: readonly Element[]): boolean {
  return !!target && related === null && !!target.hasAttribute?.("data-chain") && !members.includes(target as HTMLElement)
}

export function useFocusChain(root: Ref<HTMLElement | null>, opts: ChainOptions = {}) {
  /** The control focus is parked on, while the screen holds DOM focus for it. */
  let parked: HTMLElement | null = null
  let back: MutationObserver | null = null
  /** The screen while parked, and what parking changed on it. */
  let held: { el: HTMLElement; tabindex: string | null; outline: string; role: string | null; label: string | null } | null = null

  function field(): HTMLElement | null {
    return root.value?.querySelector<HTMLElement>("[data-field]") ?? null
  }
  function fieldLive(f: HTMLElement | null): boolean {
    return !!f && f.tabIndex >= 0 && f.getAttribute("aria-disabled") !== "true"
  }
  function restore(name: string, v: string | null, el: HTMLElement) {
    if (v === null) el.removeAttribute(name)
    else el.setAttribute(name, v)
  }
  function unpark() {
    parked = null
    back?.disconnect()
    back = null
    const h = held
    held = null
    if (!h) return
    restore("role", h.role, h.el)
    restore("aria-label", h.label, h.el)
    h.el.style.outline = h.outline
    // Last: a screen that was not focusable before parking stops being so.
    restore("tabindex", h.tabindex, h.el)
  }
  function park(el: HTMLElement, on: HTMLElement) {
    unpark()
    parked = on
    held = { el, tabindex: el.getAttribute("tabindex"), outline: el.style.outline, role: el.getAttribute("role"), label: el.getAttribute("aria-label") }
    if (!el.hasAttribute("tabindex")) el.tabIndex = -1
    el.style.outline = "none"
    el.setAttribute("role", "group")
    el.setAttribute("aria-label", parkedLabel(on.getAttribute("aria-label") ?? on.textContent))
    el.focus({ preventScroll: true })
    // The control comes back before a key: focus returns to it, as natively.
    back?.disconnect()
    back = new MutationObserver(() => {
      if (parked && document.activeElement === el && chainOf(el).includes(parked)) {
        // Focus first, then unpark: the screen's own tabindex goes last, so
        // it is never left focused and unfocusable.
        const p = parked
        p.focus({ preventScroll: true })
        unpark()
      }
    })
    back.observe(el, { subtree: true, attributes: true, attributeFilter: ["disabled", "aria-disabled", "tabindex", "hidden", "style", "class"] })
  }
  function onFocusout(e: FocusEvent) {
    const el = root.value
    const target = e.target as HTMLElement | null
    // The parked screen lost focus to the rest of the page: forget the park.
    // The window losing focus (document.hasFocus() is already false in its
    // focusout) leaves focus on the screen, so the park stays.
    if (parked && el && target === el) {
      const to = e.relatedTarget as Node | null
      if (to ? !el.contains(to) : document.hasFocus()) unpark()
      return
    }
    if (!el || !parksOn(target, e.relatedTarget as Element | null, chainOf(el))) return
    // Focus is mid-move here; park once the browser has put it on the body.
    queueMicrotask(() => {
      const active = document.activeElement
      if (target && (!active || active === document.body)) park(el, target)
    })
  }
  function onFocusin(e: FocusEvent) {
    if (parked && e.target !== root.value) unpark()
  }

  function onKeydown(e: KeyboardEvent) {
    const el = root.value
    if (!el) return
    const active = document.activeElement
    const f = field()
    const route = routeKey({
      key: e.key,
      shift: e.shiftKey,
      ctrl: e.ctrlKey,
      alt: e.altKey,
      meta: e.metaKey,
      onField: !!active && !!f?.contains(active),
      inInput: active?.tagName === "INPUT",
      onPicker: active?.closest?.("[data-user-picker]")?.getAttribute("aria-expanded") === "true",
      parked: !!parked && active === el,
      fieldLive: fieldLive(f),
      canType: opts.canType ? opts.canType() : true,
    })
    switch (route.kind) {
      case "step": {
        if (route.delta < 0 && !!active && !!f?.contains(active)) opts.backFromField?.()
        const from = parked && active === el ? parked : active
        stepFrom(chainOf(el), from, route.delta)?.focus({ focusVisible: true } as FocusOptions)
        e.preventDefault()
        break
      }
      case "field":
        f?.focus()
        e.preventDefault()
        break
      case "type":
        f?.focus()
        opts.typeIntoField?.(1)
        e.preventDefault()
        break
      case "ignore":
        e.preventDefault()
        break
      case "control":
        break
    }
    e.stopPropagation()
  }

  watch(
    root,
    (el, old) => {
      old?.removeEventListener("focusout", onFocusout)
      old?.removeEventListener("focusin", onFocusin)
      el?.addEventListener("focusout", onFocusout)
      el?.addEventListener("focusin", onFocusin)
    },
    { immediate: true, flush: "post" },
  )
  if (getCurrentScope())
    onScopeDispose(() => {
      root.value?.removeEventListener("focusout", onFocusout)
      root.value?.removeEventListener("focusin", onFocusin)
      unpark()
    })

  return { onKeydown, focusField: () => field()?.focus() }
}
