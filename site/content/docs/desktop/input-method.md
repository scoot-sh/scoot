---
title: Input method
description: "fcitx5 for CJK and compose input (opt-in)."
url: /desktop/input-method/
sidebar_label: "Input method"
order: 17
---

Type CJK or composed text. The input method is off by default; turn
it on if you type Chinese, Japanese or Korean, or rely on compose.

```nix title="configuration.nix and home.nix"
programs.scoot.desktop = {
  enable = true;
  # An engine for CJK and compose (nothing runs until you set this):
  inputMethod.enable = true;
  # Pinyin beside the built-in keyboard layouts:
  # inputMethod.addons = with pkgs.qt6Packages; [ fcitx5-chinese-addons ];
};
```

fcitx5 runs as `scoot-input-method.service`, only in a scoot session,
and serves the [text-input
clients](../scoot/protocols.md#input-methods-text-input-v3-input-method-v2)
that apps speak. It wakes only on input. fcitx5 is the only engine:
ibus, kime and uim do not speak the Wayland input-method protocol
scoot offers.

The default package is plain fcitx5: keyboard layouts, compose, and
XIM for X11 apps, with no CJK data. Add a CJK engine through
`inputMethod.addons` (pinyin adds about 1.5 GiB). GTK 3/4 and Qt 6.8+
need no toolkit plugin.

The profile sets these toolkit variables in the user session and
login shells; a value you set wins:

| Variable | Value | Who needs it |
|---|---|---|
| `XMODIFIERS` | `@im=fcitx` | X11 apps (XIM) |
| `QT_IM_MODULE` | `fcitx` | Qt5, and Qt6 before 6.7 |
| `QT_IM_MODULES` | `wayland;fcitx` | Qt 6.7 and later: the native path first, the fcitx module as fallback |
| `GTK_IM_MODULE` | unset on purpose | GTK 3/4 use the native path, so the compositor places the popup |

`SDL_IM_MODULE` stays unset too.

The candidate window follows the look: text in the look's foreground,
the selected row in its accent, in the look's sans.
`theme.targets.inputMethod.enable = false` keeps fcitx5's own style.

To add a language, open the config GUI (`fcitx5-config-qt` from
`qt6Packages.fcitx5-configtool`) or add the engine to
`~/.config/fcitx5/profile`, for example pinyin beside `keyboard-us`:

```ini
[Groups/0/Items/1]
Name=pinyin
Layout=
```

Then switch engines (`Ctrl+Space` by default) and type. The candidate
list opens at the cursor.

Changes apply on rebuild/switch, without logging out:

| Option | Type | Default | Meaning |
|---|---|---|---|
| `desktop.inputMethod.enable` | bool | `false` (opt-in, even with the profile) | run the engine as a user unit |
| `desktop.inputMethod.daemon` | enum (`"fcitx5"`) | `"fcitx5"` | the engine |
| `desktop.inputMethod.addons` | list of packages | `[ ]` | CJK engines and toolkit plugins beside the core (pinyin, mozc, hangul, the Qt5 input-panel plugin) |
| `desktop.inputMethod.package` | package or null | fcitx5 (null off Linux) | your own engine build (it must speak `input-method-v2`); null with the switch on fails evaluation |
| `desktop.theme.targets.inputMethod.enable` | bool | `true` | theme the candidate window from the look; `false` keeps fcitx5's own style |

```nix title="configuration.nix and home.nix"
programs.scoot.desktop = {
  enable = true;
  inputMethod.enable = true;
  # Japanese and Korean beside pinyin:
  # inputMethod.addons = [ pkgs.fcitx5-mozc pkgs.fcitx5-hangul ];
  # The candidate window keeps fcitx5's own theme:
  # theme.targets.inputMethod.enable = false;
};
```

## Check it works

1. Enable it with pinyin: `inputMethod.enable = true` and
   `inputMethod.addons = with pkgs.qt6Packages; [ fcitx5-chinese-addons ];`,
   then rebuild/switch.
2. `systemctl --user status scoot-input-method` is active, and
   `echo $XMODIFIERS` prints `@im=fcitx`.
3. Open foot, press `Ctrl+Space`, type `nihao`: the candidate list
   opens at the cursor in the look's colors, and `1` commits 你好.
4. Repeat in a GTK app and a Qt app; an X11 app such as `xterm`
   commits through XIM.

## Troubleshooting

- *Only US English types, `Ctrl+Space` does nothing.* The default
  package has keyboard layouts only. Add an engine to `addons` and to
  the fcitx5 group (above). Check the unit, and that a hand-started
  session reaches `scoot-session.target` with `WAYLAND_DISPLAY`
  imported ([on the desktop
  page](./index.md#which-sessions-start-the-units)).
- *The candidate list never opens (commits land as plain ASCII).* An
  X11 app needs `XMODIFIERS` in its environment; a Qt5 app needs
  `QT_IM_MODULE` and the Qt5 plugin from `addons`.
- *Candidates open at the wrong place, or blink.* Something set
  `GTK_IM_MODULE=fcitx`; unset it.
- *Two engines fight.* Only one can serve the seat. Turn off the other
  (IBus, a second fcitx5).
- *A Qt6 app uses the fcitx module instead of the native path.* It
  still works. To force the native path, unset `QT_IM_MODULE` for that
  app.
