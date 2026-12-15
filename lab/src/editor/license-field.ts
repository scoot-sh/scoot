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
