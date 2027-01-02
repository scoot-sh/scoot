// What scootlaunch answers when a sum is typed (src/scootlaunch/sum.blood),
// in little: + - * / ^, brackets, and percentages. Units, functions and the
// other spellings are scootlaunch's alone
// (fidelity/approximations/launcher-answers.ts).

/** The answer to `text`, or null where it is no sum. */
export function sum(text: string): string | null {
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
      x += sign * (/^[\d.]+%$/.test(src.slice(from, at)) ? x * y : y)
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
  return at === src.length && Number.isFinite(x) ? String(Number(x.toPrecision(12))) : null
}
