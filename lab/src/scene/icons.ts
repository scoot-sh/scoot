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
  // scootbar's bell module (modules/bell/icons.rs): the bell, and the
  // crescent it turns into while do-not-disturb holds notifications.
  bell: "M12 3C8.9 3 6.5 5.4 6.5 8.6L6.5 13.5 4.6 16.4C4.3 16.9 4.6 17.5 5.2 17.5L18.8 17.5C19.4 17.5 19.7 16.9 19.4 16.4L17.5 13.5 17.5 8.6C17.5 5.4 15.1 3 12 3ZM9.8 18.8L14.2 18.8C14 20 13.1 20.9 12 20.9 10.9 20.9 10 20 9.8 18.8Z",
  // The power module's own symbol (power/mod.rs ICON_PATH): what it shows
  // with no icon set, as the default bar's [power] (which names none) does.
  power: "M17.5 5.9C20.6 8.3 21.8 12.3 20.5 15.9C19.3 19.6 15.8 22 12 22C8.2 22 4.7 19.6 3.5 15.9C2.2 12.3 3.4 8.3 6.5 5.9L7.7 7.5C5.3 9.3 4.4 12.5 5.4 15.3C6.4 18.1 9 20 12 20C15 20 17.6 18.1 18.6 15.3C19.6 12.5 18.7 9.3 16.3 7.5zM12 2C12.6 2 13 2.4 13 3L13 11C13 11.6 12.6 12 12 12C11.4 12 11 11.6 11 11L11 3C11 2.4 11.4 2 12 2z",
  "bell:quiet": "M13.5 2.6C8.4 2.9 4.5 7 4.5 12C4.5 17.2 8.8 21.5 14 21.5C16.9 21.5 19.5 20.1 21.2 18C15.9 18.4 11.5 14.4 11.5 9C11.5 6.5 12.2 4.3 13.5 2.6Z",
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
