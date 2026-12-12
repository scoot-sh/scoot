// The page the browser window shows: a studio-craft article, chosen so
// nothing on it (words or picture) repeats a wallpaper's motif. Every look's
// wallpaper is a landscape, a sky or a graphic field; an article about
// mountains or a sunset beside one competes with it.

export const ARTICLE = {
  site: "Workbench",
  sections: ["Studios", "Tools", "Letters"],
  title: "A shelf of imperfect cups",
  url: "workbench.example/a-shelf-of-imperfect-cups",
  eyebrow: "Craft · Ceramics",
  dek: "A potter on glazes that never come out the same twice, and why the third cup of the morning is always the best one.",
  author: "Ines Varga",
  minutes: 6,
  caption: "Three test pieces in a matte ash glaze, the morning after the firing.",
  paragraphs: [
    "The studio smells of wet clay and coffee. Every morning starts the same way: wedge the clay, centre it, and throw three cups before reading a single message.",
    "The first cup is for warming up. The second is careful and a little stiff. By the third, the hands have stopped asking for permission.",
  ],
  quote: "You can plan a glaze. You cannot plan the kiln.",
} as const

/** The browser window's title, as the tab and the bar show it. */
export const ARTICLE_WINDOW_TITLE = `${ARTICLE.title} — ${ARTICLE.site}`
