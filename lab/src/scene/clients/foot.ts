// Shared foot (terminal) metrics: the look's terminal-size, unless the
// user's foot.ini names a size (it wins, as every user file does). foot
// reads points at 96 dpi: px = pt · 4/3.
import { computed } from "vue"
import { useTheme } from "../theme"

export function useFoot() {
  const t = useTheme()
  return computed(() => {
    const th = t.value
    const pt = th.desktop.terminalFontPt ?? th.r.fonts.terminalPt
    const [px, py] = th.desktop.terminalPad
    return {
      style: {
        background: "var(--term-bg)",
        color: "var(--fg)",
        fontFamily: "var(--font-mono)",
        fontSize: `${(pt * 4) / 3}px`,
        lineHeight: 1.3,
        padding: `${py}px ${px}px`,
      },
      fontPx: (pt * 4) / 3,
    }
  })
}
