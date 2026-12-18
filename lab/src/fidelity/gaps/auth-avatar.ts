import type { GapEffect } from "../types"

export default {
  id: "auth-avatar",
  title: "Auth: the avatar's edges",
  description:
    "The avatar is native on the lock screen: scootlock reads the user's AccountsService picture (/var/lib/AccountsService/icons/LOGIN, once, after asking for the lock) and draws it with scootui's AvatarPainter, a circle-cropped picture (scaled and masked once per size by AvatarPicture), else the initials tile in the login's own color (scoot_look::avatar_color: the name hash over ten curated OKLCH hues, none in the yellow-olive band, its lightness searched so the look's background reads 4.5:1 on it), with the contact shadow and hairline. Left: initials take each word's first grapheme by a small rule set (marks, ZWJ sequences, flags, variation selectors, skin tones and tags stay together), not the full UAX #29 segmentation the browser's Intl.Segmenter does; natively the picture is read as PNG or JPEG only (the lab's <img> takes any format the browser does), a JPEG's EXIF orientation is not applied (the browser applies it), and a file over 4 MiB, 4 megapixels (2048 by 2048) or 8192 px a side draws the tile; with no font at all, native draws the tile without initials and without the picture; past 4x scale (scootlock scales to 8x, scootui's avatar painter to 4x) the circle still fills its box, but its contact shadow, hairline and picture detail stay at 4x (a hairline of half a logical px, a 1 px shadow offset, the picture upscaled from a 256 px source). The greeter draws the same avatar wherever its user picker lists users, in every direction: the menu's row and rows (scootui's UserPickerPainter paints them with AvatarPainter) in the editorial and column directions, the avatar row in the hero and card ones; with a typed name (the default) it draws none, so the greeter's badge names this gap only while a list shows. Natively scootgreet draws the picked user's avatar on its card with the lock's painter and the same loader (scootui::auth_screen::account_picture, the same limits), with the same edges.",
  cost: "free",
  cheaperPath: "The picture is decoded once at start-up, then scaled and masked once per size; the tile is one fill and two cached glyphs.",
  tokens: [],
  surfaces: ["lock", "greeter"],
  rendered: true,
} satisfies GapEffect
