// Edge-case look.toml texts shared by the parity check (against the real
// scoot-look binary) and the lab's own validation tests.

export const MINIMAL = `schema = 1
name = "tiny"
title = "Tiny"
description = "Smallest valid look."
polarity = "dark"
license = "MIT"

[palette]
background = "#101010"
foreground = "#f0f0f0"
dim = "#909090"
accent = "#ff8800"
urgent = "#ff3344"

[fonts]
ui = "Inter"
sans = "Inter"
mono = "JetBrains Mono"
size = 10

[shape]
ring-width = 2

[cursor]
theme = "Mocu"
`

const SHA = "a".repeat(64)
const withTop = (line: string) => MINIMAL.replace('polarity = "dark"\n', `polarity = "dark"\n${line}\n`)
const replace = (from: string, to: string) => {
  if (!MINIMAL.includes(from)) throw new Error(`fixture: ${from} not in MINIMAL`)
  return MINIMAL.replace(from, to)
}
const plus = (tail: string) => `${MINIMAL}\n${tail}\n`
const url = (u: string) => plus(`[wallpaper]\nimage = "${u}"\nsha256 = "${SHA}"`)

/** Refused by scoot-look under both origins. */
export const MUST_REFUSE: Record<string, string> = {
  "title with =": replace('title = "Tiny"', 'title = "a = b"'),
  "title with [": replace('title = "Tiny"', 'title = "a [b"'),
  'description with "': replace('description = "Smallest valid look."', 'description = "say \\"hi\\""'),
  "license with backslash": replace('license = "MIT"', 'license = "MIT \\\\ or"'),
  "credit with ]": withTop('credits = ["me ]"]'),
  "title with a control char": replace('title = "Tiny"', 'title = "a\\u0007b"'),
  "title over 64 bytes": replace('title = "Tiny"', `title = "${"é".repeat(33)}"`),
  "credits not a list": withTop('credits = "me"'),
  "credits with a number": withTop("credits = [3]"),
  "wallpaper image a number": plus("[wallpaper]\nimage = 3"),
  "wallpaper duration without a transition": plus('[wallpaper]\ncolor = "#101014"\nduration-ms = 800'),
  "wallpaper glow beside none": plus('[wallpaper]\ncolor = "#101014"\ntransition = "none"\nglow = "#ffffff"'),
  "wallpaper duration past 60000": plus('[wallpaper]\ncolor = "#101014"\ntransition = "bloom"\nduration-ms = 60001'),
  "wallpaper negative feather": plus('[wallpaper]\ncolor = "#101014"\ntransition = "wipe"\nfeather = -1'),
  "wallpaper feather past 8192": plus('[wallpaper]\ncolor = "#101014"\ntransition = "wipe"\nfeather = 8193'),
  "wallpaper position with a space": plus('[wallpaper]\ncolor = "#101014"\ntransition = "bloom"\nposition = "0.5, 0.5"'),
  "wallpaper position past 1": plus('[wallpaper]\ncolor = "#101014"\ntransition = "bloom"\nposition = "1.2,0.5"'),
  "wallpaper glow not hex": plus('[wallpaper]\ncolor = "#101014"\ntransition = "bloom"\nglow = "orange"'),
  "wallpaper transition focus": plus('[wallpaper]\ncolor = "#101014"\ntransition = "focus"'),
  "wallpaper variant with no condition": plus('[wallpaper]\nimage = "wp.webp"\n\n[wallpaper.variant.night]\nimage = "wp.night.webp"'),
  "wallpaper variant time noon": plus('[wallpaper]\nimage = "wp.webp"\n\n[wallpaper.variant.night]\nimage = "wp.night.webp"\ntime = "noon"'),
  "wallpaper variant season": plus('[wallpaper]\nimage = "wp.webp"\n\n[wallpaper.variant.winter]\nimage = "wp.winter.webp"\nseason = "winter"'),
  "wallpaper variant without an image": plus('[wallpaper]\nimage = "wp.webp"\n\n[wallpaper.variant.night]\ntime = "night"'),
  "wallpaper variant in a directory": plus('[wallpaper]\nimage = "wp.webp"\n\n[wallpaper.variant.night]\nimage = "night/wp.webp"\ntime = "night"'),
  "wallpaper variant not an image": plus('[wallpaper]\nimage = "wp.webp"\n\n[wallpaper.variant.night]\nimage = "wp.night.svg"\ntime = "night"'),
  "wallpaper variant name upper case": plus('[wallpaper]\nimage = "wp.webp"\n\n[wallpaper.variant.Night]\nimage = "wp.night.webp"\ntime = "night"'),
  "wallpaper variants alike": plus('[wallpaper]\nimage = "wp.webp"\n\n[wallpaper.variant.night]\nimage = "a.webp"\ntime = "night"\n\n[wallpaper.variant.late]\nimage = "b.webp"\ntime = "night"'),
  "wallpaper variant on a color": plus('[wallpaper]\ncolor = "#101014"\n\n[wallpaper.variant.night]\nimage = "wp.night.webp"\ntime = "night"'),
  "wallpaper variant on a URL": plus(`[wallpaper]\nimage = "https://example.com/wp.webp"\nsha256 = "${SHA}"\n\n[wallpaper.variant.night]\nimage = "wp.night.webp"\ntime = "night"`),
  "wallpaper aspects one only": plus('[wallpaper]\nimage = "wp.webp"\naspects = "16:9"'),
  "wallpaper aspects not W:H": plus('[wallpaper]\nimage = "wp.webp"\naspects = "16:9,21x9"'),
  "wallpaper aspects same shape": plus('[wallpaper]\nimage = "wp.webp"\naspects = "16:9,32:18"'),
  "wallpaper aspects a side past 100": plus('[wallpaper]\nimage = "wp.webp"\naspects = "16:9,101:1"'),
  "wallpaper aspects on a color": plus('[wallpaper]\ncolor = "#101014"\naspects = "16:9,21:9"'),
  "wallpaper aspects an array": plus('[wallpaper]\nimage = "wp.webp"\naspects = ["16:9", "21:9"]'),
  "apps scoot aspects": plus('[apps.scoot]\n"wallpaper.aspects" = "16:9,21:9"'),
  "wallpaper times in a look": plus('[wallpaper]\nimage = "wp.webp"\n\n[wallpaper.times]\nnight = "21:00"'),
  "wallpaper scheme in a look": plus('[wallpaper]\nimage = "wp.webp"\nscheme = "dark"'),
  "apps scoot variant": plus('[apps.scoot]\n"wallpaper.variant.night.image" = "wp.night.webp"'),
  "apps scoot feather not digits": plus('[apps.scoot]\n"wallpaper.feather" = "wide"'),
  "apps scootlock text-side top": plus('[apps.scootlock]\ntext-side = "top"'),
  "apps scootlock radius": plus("[apps.scootlock]\nradius = 3"),
  "apps scootgreet text-side": plus('[apps.scootgreet]\ntext-side = "left"'),
  "fonts display a path": replace("[fonts]", '[fonts]\ndisplay = "../x"'),
  "apps scoot feather past 8192 behind zeros": plus('[apps.scoot]\n"wallpaper.transition" = "wipe"\n"wallpaper.feather" = "00008193"'),
  "apps scoot duration past u64": plus('[apps.scoot]\n"wallpaper.transition" = "wipe"\n"wallpaper.duration-ms" = "99999999999999999999999"'),
  "apps scoot glow per output": plus('[apps.scoot]\n"wallpaper.output.DP-1.glow" = "#ffffff"'),
  "glyph empty": plus('[apps.scootbar]\n"clock.icon" = ""'),
  "glyph too long": plus('[apps.scootbar]\n"clock.icon" = "123456789"'),
  "glyph with punctuation": plus('[apps.scootbar]\n"clock.icon" = "a!"'),
  "glyph with a zero-width space": plus('[apps.scootbar]\n"clock.icon" = "a\\u200bb"'),
  "path ./": plus('[wallpaper]\nimage = "./wp.png"'),
  "path //": plus('[wallpaper]\nimage = "a//wp.png"'),
  "path /./": plus('[wallpaper]\nimage = "a/./wp.png"'),
  "path ..": plus('[wallpaper]\nimage = "../wp.png"'),
  "path absolute": plus('[wallpaper]\nimage = "/wp.png"'),
  "path backslash": plus('[wallpaper]\nimage = "a\\\\wp.png"'),
  "path not an image": plus('[wallpaper]\nimage = "wp.svg"'),
  "url http": plus('[wallpaper]\nimage = "http://example.com/wp.png"'),
  "url localhost": url("https://localhost/wp.png"),
  "url .local": url("https://nas.local/wp.png"),
  "url .internal": url("https://cdn.corp.internal/wp.png"),
  "url ipv4": url("https://127.0.0.1/wp.png"),
  "url short ipv4": url("https://127.1/wp.png"),
  "url hex ipv4": url("https://0x7f.0.0.1/wp.png"),
  "url ipv6": url("https://[::1]/wp.png"),
  "url port": url("https://example.com:8443/wp.png"),
  "url userinfo": url("https://me@example.com/wp.png"),
  "url no dot": url("https://example/wp.png"),
  "url query": url("https://example.com/wp.png?x=1"),
  "url without sha256": plus('[wallpaper]\nimage = "https://example.com/wp.png"'),
  "sha256 on a file wallpaper": plus(`[wallpaper]\nimage = "wp.png"\nsha256 = "${SHA}"`),
  "image and color": plus('[wallpaper]\nimage = "wp.png"\ncolor = "#000000"'),
  "wallpaper with neither": plus('[wallpaper]\nmode = "fit"'),
  "apps url wallpaper": plus('[apps.scoot]\n"wallpaper.image" = "https://example.com/wp.png"'),
  "apps image override per output": plus('[apps.scoot]\n"wallpaper.output.DP-1.image" = "wp.png"'),
  "apps override two workspace layers": plus('[apps.scoot]\n"wallpaper.workspace.a.workspace.b.color" = "#000000"'),
  "apps override bad output name": plus('[apps.scoot]\n"wallpaper.output.a=b.color" = "#000000"'),
  "targets output key": plus('[targets.kitty]\noutput = "kitty/x.conf"'),
  "targets color not hex": plus('[targets.kitty]\n"palette.accent" = "red"'),
  "targets size too small": plus('[targets.kitty]\n"fonts.size" = 2'),
  "targets bad name": plus('[targets.Kitty]\n"palette.accent" = "#ff0000"'),
  "targets bool value": plus('[targets.kitty]\n"fonts.size" = true'),
  "targets terminal.color16": plus('[targets.kitty]\n"terminal.color16" = "#000000"'),
  "fonts.nix not an attr path": plus('[fonts.nix]\nui = "pkgs.(evil)"'),
  "fonts.nix starts with a digit": plus('[fonts.nix]\nui = "1abc"'),
  "fonts.nix unknown slot": plus('[fonts.nix]\nemoji = "noto-fonts-emoji"'),
  "fonts.files not a font or look file": plus('[fonts.files]\nui = "fonts/x.woff"'),
  "apps a number": withTop("apps = 3"),
  "apps.scootbar a number": withTop("apps = { scootbar = 3 }"),
  "nested apps table": plus("[apps.scootbar.bar]\npadding = 10"),
  "unquoted dotted apps key": plus("[apps.scootbar]\nbar.padding = 10"),
  "bar.radius over 512": plus('[apps.scootbar]\n"bar.radius" = 600'),
  "bar.padding a float": plus('[apps.scootbar]\n"bar.padding" = 10.0'),
  "bar.opacity 2": plus('[apps.scootbar]\n"bar.opacity" = 2'),
  "bar.shape not a shape": plus('[apps.scootbar]\n"bar.shape" = "round"'),
  "bar.shape a number": plus('[apps.scootbar]\n"bar.shape" = 1'),
  "bar.chrome not a chrome": plus('[apps.scootbar]\n"bar.chrome" = "chip"'),
  "workspaces.pill-shape underlined": plus('[apps.scootbar]\n"workspaces.pill-shape" = "underlined"'),
  "workspaces.item-gap over 1024": plus('[apps.scootbar]\n"workspaces.item-gap" = 2000'),
  "shape.radius a float": replace("ring-width = 2", "ring-width = 2\nradius = 3.0"),
  "app key not allowlisted": plus('[apps.scootbar]\n"bar.height" = 40'),
  "app key on an unknown app": plus("[apps.nope]\nx = 1"),
  "app name not a name": plus('[apps.Scootbar]\n"bar.padding" = 1'),
  "apps __proto__": plus("[apps.__proto__]\nx = 1"),
  "apps key __proto__": plus('[apps.scootbar]\n"__proto__" = 1'),
  "schema 2": replace("schema = 1", "schema = 2"),
  "schema a string": replace("schema = 1", 'schema = "1"'),
  "schema negative": replace("schema = 1", "schema = -1"),
  "no name": replace('name = "tiny"\n', ""),
  "unknown top field": withTop("glow = 1"),
  "unknown palette key": replace('urgent = "#ff3344"', 'urgent = "#ff3344"\nglow = "#ffffff"'),
  "preview not preview.png": withTop('preview = "shot.png"'),
  "icons without theme": plus("[icons]"),
  "night too cold": plus("[night]\ntemperature = 500"),
  "night temperature a float": plus("[night]\ntemperature = 4000.0"),
  "cursor accent a name": replace('theme = "Mocu"', 'theme = "Mocu"\naccent = "red"'),
  "cursor theme ..": replace('theme = "Mocu"', 'theme = ".."'),
  "fonts.size a string": replace("size = 10", 'size = "10"'),
  "fonts.size over 192": replace("size = 10", "size = 200"),
  "polarity dim": replace('polarity = "dark"', 'polarity = "dim"'),
  "extends itself": withTop('extends = "tiny"'),
  "a date": withTop("title2 = 1979-05-27"),
  "terminal 15 colors": plus(`[terminal]\ncolors = [${Array(15).fill('"#000000"').join(", ")}]`),
  "TOML syntax": MINIMAL + "\n[palette\n",
  "duplicate key": replace("size = 10", "size = 10\nsize = 11"),
}

/** Accepted by scoot-look under the user origin (the lab used to refuse some). */
export const MUST_ACCEPT_USER: Record<string, string> = {
  minimal: MINIMAL,
  "workspaces.item-gap 0 and big pill keys": plus(
    '[apps.scootbar]\n"workspaces.item-gap" = 0\n"workspaces.pill-radius" = 200\n"workspaces.pill-inset" = 100',
  ),
  "workspaces.item-gap 100": plus('[apps.scootbar]\n"workspaces.item-gap" = 100'),
  "bar.radius 512": plus('[apps.scootbar]\n"bar.radius" = 512'),
  "wallpaper aspects shipped": plus('[wallpaper]\nimage = "wp.webp"\naspects = "16:9,16:10,21:9,9:16"'),
  "wallpaper aspects spaced": plus('[wallpaper]\nimage = "wp.webp"\naspects = " 16:9 , 21:9 "'),
  "wallpaper variants night and light": plus('[wallpaper]\nimage = "wp.webp"\n\n[wallpaper.variant.night]\nimage = "wp.night.webp"\ntime = "night"\n\n[wallpaper.variant.light]\nimage = "wp.light.webp"\nscheme = "light"\n\n[wallpaper.variant.light-night]\nimage = "wp.light-night.webp"\nscheme = "light"\ntime = "night"'),
  "apps scootlock text-side right": plus('[apps.scootlock]\ntext-side = "right"'),
  "apps scootlock text-side center": plus('[apps.scootlock]\ntext-side = "center"'),
  "fonts display": replace("[fonts]", '[fonts]\ndisplay = "Inter Display"'),
  "wallpaper overrides": plus(
    '[apps.scoot]\n"wallpaper.output.DP-1.color" = "#112233"\n"wallpaper.workspace.2.mode" = "fit"\n"wallpaper.output.HDMI-A-1.workspace.web.transition" = "fade"\n"wallpaper.output.eDP 1.fill" = "#000000"',
  ),
  "apps scoot image file": plus('[apps.scoot]\n"wallpaper.image" = "walls/wp.png"'),
  "wallpaper bloom with its tunables": plus('[wallpaper]\ncolor = "#101014"\ntransition = "bloom"\nduration-ms = 1100\nposition = "0.83,0.47"\nglow = "#fd8c60"'),
  "wallpaper hard wipe": plus('[wallpaper]\ncolor = "#101014"\ntransition = "wipe"\nfeather = 0'),
  "apps scoot digits with leading zeros": plus('[apps.scoot]\n"wallpaper.transition" = "wipe"\n"wallpaper.feather" = "000048"\n"wallpaper.duration-ms" = "0000000000000700"'),
  "apps scoot transition tunables": plus('[apps.scoot]\n"wallpaper.transition" = "curtain"\n"wallpaper.duration-ms" = "700"\n"wallpaper.feather" = "48"\n"wallpaper.position" = "0,1"\n"wallpaper.glow" = "#123456"'),
  "an empty unknown app": plus("[apps.nope]"),
  targets: plus('[targets.kitty]\n"palette.accent" = "#ff0000"\n"fonts.size" = 11\n"fonts.mono" = "Iosevka"\n"terminal.color15" = "#000000"'),
  "targets named constructor": plus('[targets.constructor]\n"palette.accent" = "#ff0000"'),
  "url wallpaper": url("https://images.example.com/walls/wp.png"),
  "url with a trailing-dot host": url("https://images.example.com./wp.png"),
  "fonts.nix": plus('[fonts.nix]\nui = "nerd-fonts.jetbrains-mono"\nmono = "_x.y\'z-1"'),
  "fonts.files": plus('[fonts.files]\nui = "fonts/Inter.ttf"'),
  "a Nerd Font glyph": plus('[apps.scootbar]\n"clock.icon" = "\\U000F0150"\n"power.icon" = "⏻ x"'),
  "fonts.size an integer, opacity 1": replace("size = 10", "size = 10\npopup-size = 11.5") + '\n[apps.scootbar]\n"bar.opacity" = 1\n"bar.motion-bounce" = 0\n',
  "sha256 with a color wallpaper": plus(`[wallpaper]\ncolor = "#000000"\nsha256 = "${SHA}"`),
  "unicode title": replace('title = "Tiny"', 'title = "Tiny ✦ 小"'),
  "credits empty": withTop("credits = []"),
  "an unknown lab comment": MINIMAL + "\n# lab.foo = 3\n# lab.hairline = nope\n",
  "bar shapes, chrome and the underline": plus('[apps.scootbar]\n"bar.shape" = "islands"\n"bar.chrome" = "chips"\n"workspaces.pill-shape" = "underline"'),
  "one island with separators": plus('[apps.scootbar]\n"bar.shape" = "island"\n"bar.chrome" = "separators"'),
  "lab tokens": MINIMAL + '\n# lab.hairline = 0.08\n# lab.workspace-style = "underline"\n',
  "no license": replace('license = "MIT"\n', ""),
  "low contrast": replace('foreground = "#f0f0f0"', 'foreground = "#303030"'),
  "extends another look": 'schema = 1\nname = "child"\nextends = "tiny"\n\n[palette]\naccent = "#00ffff"\n',
  "every table": plus(
    `[terminal]\ncolors = [${Array(16).fill('"#000000"').join(", ")}]\n\n[wallpaper]\nimage = "wp.png"\nmode = "fit"\nfill = "#000000"\ntransition = "fade"\n\n[icons]\ntheme = "Papirus-Dark"\n\n[night]\ntemperature = 4500\n\n[opacity]\nbar = 0.85\n\n[effects]\nshadow = "soft"\nfill = "gradient"\nmotion = "spring"\nmotion-duration-ms = 300\nmotion-bounce = 0.4`,
  ),
}

/** Refused for the shipped origin only. */
export const SHIPPED_ONLY_REFUSE = ["no license", "low contrast"]
