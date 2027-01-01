# The shipped-looks agreement check: each `looks/<name>/look.toml`
# agrees with its example desktop (`docs/examples/<name>/`): the example
# configs carry the desktop around the look (gaps, bar geometry and
# modules) and none of the look's own keys, so the look layer shows
# through, and the example's foot hues are the look's. The look
# directories are the single source of truth -- the Nix side reads the
# same manifests at evaluation (see `nix/lib/look-shipped.nix`) -- so
# there is no registry counterpart left to compare against.
#
# Pure evaluation (file reads, `fromTOML`): no derivation output is
# read, so this runs on every platform, including the FlakeHub
# `--all-systems` eval gate. The cursor and icon theme come from the
# same helper the theme itself uses (`look-shipped.nix`), never a
# pasted copy; `tests.nix` forces the returned pins at eval, beside
# `_themePins`.

{ lib }:

let
  lookShipped = import ./lib/look-shipped.nix { inherit lib; };

  toml = name: builtins.fromTOML (builtins.readFile ../looks/${name}/look.toml);
  exampleScoot = name: builtins.fromTOML (builtins.readFile ../docs/examples/${name}/scoot.toml);
  exampleBar = name: builtins.fromTOML (builtins.readFile ../docs/examples/${name}/bar.toml);

  # The `[appearance]` keys a look owns (its rendered `scoot.toml`): an
  # example that set one would shadow the look.
  lookAppearance = [
    "background_color"
    "focus_ring_width"
    "focus_ring_inactive_width"
    "focus_ring_active_color"
    "focus_ring_inactive_color"
    "agent_color"
    "corner_radius"
    "cursor_theme"
    "cursor_size"
    "cursor_color"
  ];

  # One foot hue out of the example's `foot.ini` (bare `key=rrggbb`
  # lines, always lowercase hex): the `[terminal]` table's source.
  footHue =
    name: key:
    let
      lines = lib.splitString "\n" (builtins.readFile ../docs/examples/${name}/foot.ini);
      pattern = "${key}=([0-9a-f]{6})";
      hits = lib.filter (line: builtins.match pattern line != null) lines;
    in
    assert builtins.length hits == 1;
    "#${builtins.head (builtins.match pattern (builtins.head hits))}";

  terminalKeys = [
    "regular0"
    "regular1"
    "regular2"
    "regular3"
    "regular4"
    "regular5"
    "regular6"
    "regular7"
    "bright0"
    "bright1"
    "bright2"
    "bright3"
    "bright4"
    "bright5"
    "bright6"
    "bright7"
  ];

  pinsFor =
    name:
    let
      t = toml name;
      wall = t.wallpaper or { };
      image = wall.image or null;
      exScoot = exampleScoot name;
      exBar = exampleBar name;
      hues = builtins.genList (i: footHue name (builtins.elemAt terminalKeys i)) 16;
    in
    [
      (
        assert t.schema == 1;
        true
      )
      (
        assert t.name == name;
        true
      )
      # The cursor and icon theme the theme helper gives every look.
      (
        assert t.cursor.theme == lookShipped.cursor.name;
        true
      )
      (
        assert t.cursor.size == lookShipped.cursor.size;
        true
      )
      (
        assert (if (t.icons or null) == null then "Adwaita" else t.icons.theme) == lookShipped.iconTheme;
        true
      )
    ]
    ++ (
      if image == null then
        [
          # A color-only look shows the flat background (no shipped
          # look is color-only; the branch stays for custom looks).
          (
            assert (wall.mode or null) == null;
            true
          )
          (
            assert (wall.color or null) == t.palette.background;
            true
          )
        ]
      else
        [
          # The image lives in the look directory, beside its manifest.
          (
            assert image == "wallpaper.webp";
            true
          )
          (
            assert builtins.pathExists (../looks/${name} + "/${image}");
            true
          )
        ]
    )
    ++ [
      # The example desktop leaves the look's keys to the look.
      (
        assert !(exScoot ? wallpaper);
        true
      )
      (
        assert builtins.all (key: !((exScoot.appearance or { }) ? ${key})) lookAppearance;
        true
      )
      (
        assert !(exBar ? colors);
        true
      )
      (
        assert builtins.all (key: !((exBar.bar or { }) ? ${key})) [
          "opacity"
          "font"
          "font-size"
        ];
        true
      )
      # foot's 16 hues, in ANSI order, lowercase as the files spell them.
      (
        assert t.terminal.colors == hues;
        true
      )
    ];

in
lib.concatMap pinsFor lookShipped.shippedNames
