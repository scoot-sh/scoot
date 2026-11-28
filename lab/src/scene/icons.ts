// scootbar's built-in SVG paths (24x24, fill only), copied from
// crates/scootbar/src/modules/volume/icons.rs and media/mod.rs:136-137,
// plus the Nerd Font codepoints the shipped example bars name.

export const BUILTIN_PATHS: Record<string, string> = {
  "volume:muted":
    "M4 9v6h4l5 4V5L8 9H4zM16.3 9.3L17.9 9.3 19.6 11 21.3 9.3 22.9 9.3 21.2 12 22.9 14.7 21.3 14.7 19.6 13 17.9 14.7 16.3 14.7 18 12z",
  "volume:low": "M4 9v6h4l5 4V5L8 9H4z",
  "volume:medium": "M4 9v6h4l5 4V5L8 9H4zM16 8.5C18.5 10 18.5 14 16 15.5L14.2 13.9C15.5 13 15.5 11 14.2 10.1z",
  "volume:high":
    "M4 9v6h4l5 4V5L8 9H4zM16 8.5C18.5 10 18.5 14 16 15.5L14.2 13.9C15.5 13 15.5 11 14.2 10.1zM18.5 6C21.5 9 21.5 15 18.5 18L16.7 16.2C18.5 14.5 18.5 9.5 16.7 7.8z",
  "media:play": "M8 5v14l11-7z",
  "media:pause": "M6 5h4v14H6zM14 5h4v14h-4z",
}

/** volume/icons.rs `index`: muted, <34 low, <67 medium, else high. */
export function volumeIcon(muted: boolean, percent: number): string {
  if (muted) return "volume:muted"
  return percent < 34 ? "volume:low" : percent < 67 ? "volume:medium" : "volume:high"
}

const cp = (hex: string) => String.fromCodePoint(parseInt(hex, 16))

/** Glyphs used when a module has no icon configured (the "all modules" bar). */
export const DEFAULT_GLYPHS = {
  title: cp("F08C6"),
  clock: cp("F0150"),
  load: cp("F061A"),
  cpu: cp("F0EE0"),
  wifi: [cp("F091F"), cp("F0922"), cp("F0925"), cp("F0928")],
  battery: [cp("F008E"), cp("F007B"), cp("F007E"), cp("F0081"), cp("F0079")],
  brightness: [cp("F00DD"), cp("F00DE"), cp("F00DF"), cp("F00E0")],
  bluetoothOn: cp("F00AF"),
  bluetoothConnected: cp("F00B1"),
  terminal: cp("F018D"),
  browser: cp("F02AF"),
  power: cp("F0425"),
  mic: cp("F036C"),
  bell: cp("F009C"),
  looks: cp("F0E0C"),
  lock: cp("F0341"),
  logout: cp("F0343"),
  suspend: cp("F0904"),
  reboot: cp("F0709"),
}
