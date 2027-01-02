// Emoji for the launcher, as in src/scootlaunch/emoji.blood: once a colon is
// typed nothing else is listed, and each further word is in the name or in the
// other words.
export interface EmojiRow {
  emoji: string
  name: string
  words: string
}

export const EMOJI: EmojiRow[] = [
  { emoji: "😀", name: "Grinning face", words: "cheerful grin happy laugh smile" },
  { emoji: "😂", name: "Face with tears of joy", words: "crying funny haha happy laugh lol" },
  { emoji: "🥰", name: "Smiling face with hearts", words: "adore love smile" },
  { emoji: "😎", name: "Smiling face with sunglasses", words: "cool smile" },
  { emoji: "🤔", name: "Thinking face", words: "consider hmm think" },
  { emoji: "🥳", name: "Partying face", words: "birthday celebrate party" },
  { emoji: "😢", name: "Crying face", words: "cry sad tear" },
  { emoji: "❤️", name: "Red heart", words: "love" },
  { emoji: "👋", name: "Waving hand", words: "bye hello hi wave" },
  { emoji: "👍", name: "Thumbs up", words: "+1 good like yes" },
  { emoji: "👏", name: "Clapping hands", words: "bravo clap" },
  { emoji: "🙏", name: "Folded hands", words: "please pray thanks" },
  { emoji: "👀", name: "Eyes", words: "look see" },
  { emoji: "🐱", name: "Cat face", words: "kitten pet" },
  { emoji: "🐶", name: "Dog face", words: "pet puppy" },
  { emoji: "☕", name: "Hot beverage", words: "coffee drink tea" },
  { emoji: "🎂", name: "Birthday cake", words: "celebration party sweet" },
  { emoji: "🚀", name: "Rocket", words: "launch space" },
  { emoji: "☀️", name: "Sun", words: "bright weather" },
  { emoji: "🔥", name: "Fire", words: "flame hot lit" },
  { emoji: "✨", name: "Sparkles", words: "magic star" },
  { emoji: "🎈", name: "Balloon", words: "birthday party" },
  { emoji: "🎉", name: "Party popper", words: "celebrate tada" },
  { emoji: "✅", name: "Check mark button", words: "done ok" },
]

export const isEmojiText = (text: string) => text.startsWith(":")

export function emojiFor(text: string): EmojiRow[] {
  if (!isEmojiText(text)) return []
  const words = text.slice(1).toLowerCase().split(" ").filter(Boolean)
  return EMOJI.filter((e) => words.every((w) => `${e.name} ${e.words}`.toLowerCase().includes(w)))
}
