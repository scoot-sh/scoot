// What scootlaunch answers when a sum is typed (src/scootlaunch/sum.blood),
// in little: + - * / ^, brackets, and percentages. Units, functions and the
// other spellings are scootlaunch's alone
// (fidelity/approximations/launcher-answers.ts).

/** The answer to `text`, or null where it is no sum. */
export function sum(text: string): string | null {
  if (/[\d.]\s+[\d.]/.test(text)) return null
  const src = text.replace(/\s+/g, "").replace(/^=|=$/g, "")
  if (!/\d/.test(src) || !/[-+*/^%]/.test(src.slice(1))) return null
  let at = 0
  const eat = (c: string) => src[at] === c && ++at > 0
  // A percentage after + or - is of what stands before it.
  const expression = (): number => {
    let x = product()
    while (src[at] === "+" || src[at] === "-") {
      const sign = src[at++] === "+" ? 1 : -1
      const from = at
      const y = product()
      const by = sign * (/^[\d.]+%$/.test(src.slice(from, at)) ? x * y : y)
      // 0.3 - 0.2 - 0.1 is nothing, not what rounding left of it.
      x = Math.abs(x + by) < 4e-16 * Math.max(Math.abs(x), Math.abs(by)) ? 0 : x + by
    }
    return x
  }
  const product = (): number => {
    let x = power()
    while (src[at] === "*" || src[at] === "/") x = src[at++] === "*" ? x * power() : x / power()
    return x
  }
  const power = (): number => {
    if (eat("-")) return -power()
    const x = single()
    return eat("^") ? x ** power() : x
  }
  const single = (): number => {
    let x: number
    if (eat("(")) {
      x = expression()
      if (!eat(")")) return NaN
    } else {
      const digits = /^(\d+\.?\d*|\.\d+)/.exec(src.slice(at))
      if (!digits) return NaN
      at += digits[0].length
      x = Number(digits[0])
    }
    return eat("%") ? x / 100 : x
  }
  const x = expression()
  return at === src.length && Number.isFinite(x) ? number(x) : null
}

const trimmed = (s: string) => (s.includes(".") ? s.replace(/\.?0+$/, "") : s)

/** `x` as sum.blood's `number` writes it: 14 digits, 10 after the point. */
function number(x: number): string {
  const size = Math.abs(x)
  if (size === 0) return "0"
  if (size >= 1e15 || size < 1e-6) {
    if (size >= 1e15 && size < 2 ** 53 && Number.isInteger(x)) return String(x)
    const [digits, power] = x.toExponential(12).split("e")
    return `${trimmed(digits!)}e${power!.replace("+", "")}`
  }
  const whole = Math.floor(Math.log10(size)) + 1
  return trimmed(x.toFixed(Math.min(18, Math.max(0, Math.min(14 - whole, whole > 0 ? 10 : 10 - whole)))))
}
