# Changelog

User-visible changes only — things you would have to do something about, or
would notice while using scoot. The full engineering history, milestone by
milestone, is in [scoot roadmap](https://linear.app/yackey-labs/document/scoot-roadmap-53e727f0deb7) and
[scoot milestone write-ups](https://linear.app/yackey-labs/document/scoot-milestone-write-ups-9bf77fdee318).

One version covers every binary (scoot, `scoot msg`, scootbg, scootbar),
and one `vX.Y.Z` tag releases them all ([versioning](docs/versioning.md)).
Write a note for the next release as a level-3 entry under the
Unreleased heading below, and keep the word "Unreleased" out of every
other heading: the release tooling looks for that one. The release PR
inserts the version's heading and a list generated from the commits,
grouped by component, directly under it, so every note written since the
previous version becomes part of the new one. Before the first numbered
release, entries were dated.

## Unreleased

## [0.12.0](https://github.com/scoot-sh/scoot/compare/v0.11.0...v0.12.0) - 2027-01-02

### blood,nix,ci,docs

- fixed: build with Blood 0.0.28, from blood-nix and not our own packaging ([#1523](https://github.com/scoot-sh/scoot/pull/1523))
- fixed: take the compiler that needs no user namespace ([#1527](https://github.com/scoot-sh/scoot/pull/1527))
- fixed: move to Blood 0.0.30, and bloodtest with it ([#1535](https://github.com/scoot-sh/scoot/pull/1535))

### scoot,docs

- fixed: keep one client from holding everybody up ([#1534](https://github.com/scoot-sh/scoot/pull/1534))
- fixed: share drawing time between all programs ([#1540](https://github.com/scoot-sh/scoot/pull/1540))

### scoot,scoot-ipc,scootctl

- added: send input to one window without moving the focus ([#1528](https://github.com/scoot-sh/scoot/pull/1528))
- added: switch between the windows of one app ([#1531](https://github.com/scoot-sh/scoot/pull/1531))

### scoot,scoot-ipc,scootctl,docs

- added: add touchpad, mouse and keyboard settings ([#1545](https://github.com/scoot-sh/scoot/pull/1545))

### scoot,scoot-ipc,scootctl,nix

- added: change settings while scoot runs, and keep them in a file ([#1551](https://github.com/scoot-sh/scoot/pull/1551))

### scoot,scoot-ipc,scootctl,scootbar,scoot-look,lab

- added: [**breaking**] show what an agent is doing on the desktop ([#1525](https://github.com/scoot-sh/scoot/pull/1525))

### scoot,scoot-ipc,scootkit,scootbar,scootbg,scootnotify,scootlaunch,scootlock,lab,docs

- added: add a reduce-motion setting ([#1524](https://github.com/scoot-sh/scoot/pull/1524))

### scoot,scoot-xwm,scootctl

- added: give agent input to X11 windows, and keep the focus from windows it opens ([#1541](https://github.com/scoot-sh/scoot/pull/1541))

### scoot,scootctl,lab

- added: [**breaking**] ask before the quit keys end the session ([#1544](https://github.com/scoot-sh/scoot/pull/1544))

### scoot,scootlock,scootui

- fixed: keep the password field on the screen you are at ([#1522](https://github.com/scoot-sh/scoot/pull/1522))

### scoot,scootui,scootlaunch,scootlock,scoot-greet,lab

- added: show the windows on the switcher's cards ([#1532](https://github.com/scoot-sh/scoot/pull/1532))

### scoot-greet,scootkit,docs,lab

- fixed: keep what is typed, and the session picked, for whom it was meant ([#1511](https://github.com/scoot-sh/scoot/pull/1511))

### scoot-greet,scootlock,scoot-dbus,scootctl,scoot,docs

- fixed: mend what kept the nightly run red ([#1533](https://github.com/scoot-sh/scoot/pull/1533))

### scoot-mac,scoot-tiler,docs

- added: tile a Mac's windows, a trial ([#1552](https://github.com/scoot-sh/scoot/pull/1552))

### scootbar,scootnotify,scootkit,lab,nix,docs

- added: [**breaking**] show work in progress as rings in the bar ([#1543](https://github.com/scoot-sh/scoot/pull/1543))

### scootkit,scootbar,scootctl,scoot-xwm,scoot,lab,docs

- fixed: mend four small faults ([#1526](https://github.com/scoot-sh/scoot/pull/1526))

### scootlaunch

- fixed: repaint the row that the sliding highlight leaves as a letter is typed ([#1514](https://github.com/scoot-sh/scoot/pull/1514))

### scootlaunch,lab,docs

- added: find files by name in the launcher ([#1548](https://github.com/scoot-sh/scoot/pull/1548))

### scootlaunch,scootkit,scootui,scoot-dbus,lab,docs

- added: find open windows and session commands in the launcher ([#1547](https://github.com/scoot-sh/scoot/pull/1547))

### scootlaunch,scootui,lab,docs

- added: answer typed sums, percentages and units ([#1546](https://github.com/scoot-sh/scoot/pull/1546))
- added: find and copy emoji in the launcher ([#1550](https://github.com/scoot-sh/scoot/pull/1550))

### scootlaunch,scootui,scoot

- fixed: keep a card's picture, and mend five nightly jobs ([#1536](https://github.com/scoot-sh/scoot/pull/1536))

### scootnotify

- fixed: give up the notification center's height when its rows are at rest ([#1505](https://github.com/scoot-sh/scoot/pull/1505))

### scootnotify,scootui,docs

- added: hold notifications while something is fullscreen ([#1542](https://github.com/scoot-sh/scoot/pull/1542))

### scootui

- fixed: draw a letter right when one of its lines ends just at its edge ([#1513](https://github.com/scoot-sh/scoot/pull/1513))

### scootui,scootkit,scootbar,scootnotify,lab,nix,docs

- added: draw emoji in color ([#1549](https://github.com/scoot-sh/scoot/pull/1549))

## [0.11.0](https://github.com/scoot-sh/scoot/compare/v0.10.0...v0.11.0) - 2026-12-30

### blood,ci,lab,docs

- fixed: run every test a third faster, make them catch more, and fix what they hid ([#1489](https://github.com/scoot-sh/scoot/pull/1489))

### blood,nix,ci,docs,lab

- added: [**breaking**] remove the programs in Rust ([#1471](https://github.com/scoot-sh/scoot/pull/1471))

### nix,ci,docs,site

- fixed: build the programs in Blood without a user namespace ([#1467](https://github.com/scoot-sh/scoot/pull/1467))

### scoot

- fixed: blame no viewport for the source an earlier one asked for ([#1457](https://github.com/scoot-sh/scoot/pull/1457))
- fixed: let nobody hear a button go up that they never heard go down ([#1464](https://github.com/scoot-sh/scoot/pull/1464))
- fixed: paste what an X11 app copied after X was quiet for half a minute ([#1503](https://github.com/scoot-sh/scoot/pull/1503))
- fixed: leave a new window alone when what is left of an old lock goes ([#1506](https://github.com/scoot-sh/scoot/pull/1506))
- fixed: go by commits, not by GPU speed, when a surface gets a role, and keep a locker that begins again ([#1498](https://github.com/scoot-sh/scoot/pull/1498))

### scoot,docs

- fixed: show a new panel's first picture without waiting for an empty frame ([#1482](https://github.com/scoot-sh/scoot/pull/1482))

### scoot,scoot-core,scootbg,docs

- fixed: give each monitor its windows back when several go one after another ([#1462](https://github.com/scoot-sh/scoot/pull/1462))

### scoot-core,docs

- fixed: keep the view of a screen in use that is recognised late as another ([#1465](https://github.com/scoot-sh/scoot/pull/1465))

### scootbar,docs

- fixed: scroll to every row of a menu on a low screen, and keep the lit row when a list changes ([#1461](https://github.com/scoot-sh/scoot/pull/1461))

### scootbg

- fixed: refuse in words a picture there is no room for, before any is taken ([#1458](https://github.com/scoot-sh/scoot/pull/1458))

### scootbg,docs

- performance: give the pages of a wallpaper's file back as it is read ([#1477](https://github.com/scoot-sh/scoot/pull/1477))

### scootlock,scoot,docs

- fixed: refuse a lock whose PAM rules let nobody in, and mend tests that outwait their stand-ins ([#1496](https://github.com/scoot-sh/scoot/pull/1496))

### scootui,blood,lab,ci

- fixed: count the glow's dither where words must be read ([#1472](https://github.com/scoot-sh/scoot/pull/1472))

### scootui,scoot-greet,lab

- fixed: keep what the login screen says readable over every part of a picture ([#1480](https://github.com/scoot-sh/scoot/pull/1480))

### scootui,scoot-greet,lab,docs

- fixed: keep the lock and login screens readable over any wallpaper ([#1469](https://github.com/scoot-sh/scoot/pull/1469))

### The programs in Rust are gone

- `packages.<system>.scoot`, `scootbar` and the other plain names of the flake,
  the overlay's too, gave the programs in Rust and now give those in Blood. The
  `-blood` names still work.
- `.override` on these packages is an error that says why: they have no features
  to choose. Take it out.
- `programs.scoot.blood.enable = false` is an error: take the line out. To keep
  the programs in Rust, leave it and pin the flake to `v0.10.0`.
- The `features` lists of the modules do nothing and warn: every module is
  built in.
- A release no longer has a file of vendored sources.

## [0.10.0](https://github.com/scoot-sh/scoot/compare/v0.9.0...v0.10.0) - 2026-12-28

### ci,nix,docs

- added: ship releases with the programs written in Blood ([#1433](https://github.com/scoot-sh/scoot/pull/1433))

### ci,nix,docs,scootbar,scootgreet,lab

- changed: keep what Blood reads outside the Rust tree ([#1437](https://github.com/scoot-sh/scoot/pull/1437))

### nix,ci,docs,claude

- added: run scoot and its apps as written in Blood by default ([#1431](https://github.com/scoot-sh/scoot/pull/1431))

### scoot

- fixed: give back the memory of frame pictures that are no longer so large ([#1446](https://github.com/scoot-sh/scoot/pull/1446))
- performance: trace the order of functions anew ([#1449](https://github.com/scoot-sh/scoot/pull/1449))
- fixed: lock before sleep with a locker that was put right while it was being tried ([#1454](https://github.com/scoot-sh/scoot/pull/1454))

### scoot,scoot-greet,scoot-look,scootbar,scootbg,scootctl,scootkit,scootlaunch,scootlock,scootnotify,scootpam,docs

- fixed: mend four faults that the tests of the Rust programs found ([#1438](https://github.com/scoot-sh/scoot/pull/1438))

### scoot,scoot-greet,scootnotify,scootbg,scootbar,scootlock,scootkit,scootui,scoot-look,lab,ci,docs

- fixed: give windows back to the monitor they were on, and close the other differences from Rust ([#1442](https://github.com/scoot-sh/scoot/pull/1442))

### scoot,scootctl,nix,ci,docs

- added: build the macOS client in Blood ([#1434](https://github.com/scoot-sh/scoot/pull/1434))

### scoot,site,docs

- fixed: keep the keyboard with the panel that has it when the pointer goes to another monitor ([#1448](https://github.com/scoot-sh/scoot/pull/1448))

### scootbar,scootui

- fixed: keep a menu's rows inside its card ([#1444](https://github.com/scoot-sh/scoot/pull/1444))

### scootbg

- performance: lay what runs late at rest beside what runs at the start ([#1452](https://github.com/scoot-sh/scoot/pull/1452))

### scootbg,scoot,scootctl,scootkit,scootui,docs

- performance: read every wallpaper by its rows, up to 16384x16384 and faster than Rust ([#1443](https://github.com/scoot-sh/scoot/pull/1443))

### scootbg,site,docs

- fixed: count the room of very large wallpapers, and refuse in words what has none ([#1445](https://github.com/scoot-sh/scoot/pull/1445))

### scootlaunch,lab

- fixed: keep the look picker's words clear on the column in focus ([#1451](https://github.com/scoot-sh/scoot/pull/1451))

### scootlock,scoot-greet,scootbg,scootbar,scootnotify,scoot-zone,scoot-secret,scootctl,scootui,scootkit,docs

- fixed: mend the other four faults that the tests of the Rust programs found ([#1439](https://github.com/scoot-sh/scoot/pull/1439))

### scootlock,scootlaunch,scoot,scootkit,docs

- fixed: lock even when the account lookup hangs ([#1432](https://github.com/scoot-sh/scoot/pull/1432))

### scootnotify

- performance: lay the time zone's functions beside what runs at the start ([#1453](https://github.com/scoot-sh/scoot/pull/1453))

### scootnotify,scootbar,scootbg,scootlaunch,scootlock,scootgreet,scootkit,scoot-zone,nix,ci

- performance: lay the programs out by new lists, and refuse lists that are too old ([#1447](https://github.com/scoot-sh/scoot/pull/1447))

### The release downloads are the programs written in Blood

scoot, scootbg, scootbar, scootlaunch, scootnotify and
scoot-globalshortcuts-portal in a release are now the ones written in
[Blood](https://github.com/anomalyco/blood), for x86_64 and aarch64, under
the same file names. The install script updates to them in place.

- Settings, commands and key bindings are unchanged. With a bad config file
  the bar and the launcher now start with their built-in settings and say what
  is wrong, where they refused to start before.
- A second scoot on a control socket that is in use is refused. Before, it took
  the socket away from the first.
- `launch.toml` must be a file: a pipe, also as `--config <(…)`, is refused.
- A list where `config.toml` has a table, such as `scroll = [60]`, is noted in the
  log and ignored. Before, it could fill in the settings by their order.
- Input methods such as fcitx5 no longer reach a lock screen's password field,
  whichever locker you use. Layouts, dead keys and Compose work there.
- With a Russian, Greek or other non-Latin layout the built-in key bindings
  now work.
- Any 64-bit x86 or ARM processor will do.
- The bar and the notification daemon now need `libxkbcommon`; scoot no
  longer needs pixman. The install script names what is missing.
- New in a release: `scoot-<version>-licenses.txt`, the licenses of what is
  compiled into the binaries.

### The macOS client needs macOS 15

On Apple silicon the flake's default package is now the client written in
Blood, and it needs macOS 15. On macOS 14, or to go back, use the package
`scoot`, or set `programs.scoot.blood.enable = false` in the module: both
give the client in Rust.

## [0.9.0](https://github.com/scoot-sh/scoot/compare/v0.8.1...v0.9.0) - 2026-12-21

### lab,scootbg,scoot,scoot-look,scootctl,scoot-rt,scootnotify

- added: wallpaper variants by time of day, and a night Afterglow ([#1173](https://github.com/scoot-sh/scoot/pull/1173))

### nix,scootbar,docs

- added: show Lock in the desktop profile's power menu ([#1312](https://github.com/scoot-sh/scoot/pull/1312))

### nix,scripts,ci

- added: shoot the promo set in a NixOS VM ([#1314](https://github.com/scoot-sh/scoot/pull/1314))

### scoot

- fixed: name a left-out [wallpaper] problem by the key it is about ([#1177](https://github.com/scoot-sh/scoot/pull/1177))
- fixed: give the lock's keyboard to a lit output, never a dark one ([#1190](https://github.com/scoot-sh/scoot/pull/1190))
- fixed: keep one EGL display per device and skip the loader probe's fork for a loaded library ([#1203](https://github.com/scoot-sh/scoot/pull/1203))
- fixed: blend no-alpha windows at a partial alpha under pixman ([#1222](https://github.com/scoot-sh/scoot/pull/1222))
- fixed: keep the CSD backdrop out from under a window while it fades in ([#1229](https://github.com/scoot-sh/scoot/pull/1229))
- fixed: judge a frame's animations at the moment it drew them ([#1243](https://github.com/scoot-sh/scoot/pull/1243))
- added: 60 fps headless capture: an exact frame grid and scoot record ([#1249](https://github.com/scoot-sh/scoot/pull/1249))
- fixed: cancel the window switcher when a virtual keyboard holding its modifier goes away ([#1251](https://github.com/scoot-sh/scoot/pull/1251))
- fixed: with virtual binds off, a virtual key never commits the switcher ([#1255](https://github.com/scoot-sh/scoot/pull/1255))
- fixed: close the record stop race, name a refused buffer's real reason, count whole frames ([#1256](https://github.com/scoot-sh/scoot/pull/1256))
- fixed: send a slow client its held events as soon as its socket drains ([#1323](https://github.com/scoot-sh/scoot/pull/1323))

### scoot,docs

- fixed: anti-alias the corners of windows under a translucent ring ([#1208](https://github.com/scoot-sh/scoot/pull/1208))

### scoot,nix

- fixed: keep a client that never stops writing from holding the desktop ([#1324](https://github.com/scoot-sh/scoot/pull/1324))

### scoot,scoot-core

- performance: draw the cursors with fewer samples and cut repeated test work ([#1338](https://github.com/scoot-sh/scoot/pull/1338))

### scoot,scoot-core,docs

- fixed: stop a replug panicking after a width reload or taking the screen and focus from the window in use ([#1363](https://github.com/scoot-sh/scoot/pull/1363))

### scoot,scoot-ipc,scootctl,scootnotify,nix,lab,docs

- added: toasts for scoot's own actions ([#1138](https://github.com/scoot-sh/scoot/pull/1138))

### scoot,scoot-look,scootui,lab

- added: window shadows from the look's shared shadow preset ([#1245](https://github.com/scoot-sh/scoot/pull/1245))

### scoot,scootctl,scoot-ipc

- added: lock action, scoot msg lock --wait and [lock] idle_timeout ([#1123](https://github.com/scoot-sh/scoot/pull/1123))

### scoot-core

- performance: water-fill layout + formal verification trials and skill ([#1132](https://github.com/scoot-sh/scoot/pull/1132))

### scoot-core,docs

- fixed: keep the focused floating window visible over floating fullscreen and maximized windows, and pin focus after a close or an unplug ([#1360](https://github.com/scoot-sh/scoot/pull/1360))
- fixed: give a fullscreen or maximized dialog that covers its parent the parent's focus ([#1369](https://github.com/scoot-sh/scoot/pull/1369))

### scoot-core,scoot-ipc,scoot,docs

- fixed: bring each monitor's windows home in any replug order ([#1398](https://github.com/scoot-sh/scoot/pull/1398))

### scoot-dbus,scootgreet,scootlock,scootui,nix,site,lab

- added: echo each typed key to a screen reader, a password's only as a mask ([#1393](https://github.com/scoot-sh/scoot/pull/1393))

### scoot-look

- fixed: refuse a look whose own wallpaper image is not a file in its directory ([#1253](https://github.com/scoot-sh/scoot/pull/1253))
- fixed: refuse a look whose variant, aspect or app wallpaper file is not a file in its directory ([#1257](https://github.com/scoot-sh/scoot/pull/1257))

### scoot-look,lab,docs

- added: raise afterglow's inactive window edge to about 2:1 ([#1207](https://github.com/scoot-sh/scoot/pull/1207))

### scoot-look,lab,nix,docs

- added: real art for afterglow (ESO, CC BY) and linen (Purple sky, CC0), palettes drawn from it ([#1194](https://github.com/scoot-sh/scoot/pull/1194))

### scoot-look,nix,lab,docs

- added: evergreen, an opt-in add-on look on an Unsplash photo ([#1196](https://github.com/scoot-sh/scoot/pull/1196))

### scoot-look,scoot,lab

- added: a faint edge on inactive windows and a calmer focus ring ([#1191](https://github.com/scoot-sh/scoot/pull/1191))

### scoot-look,scootctl,nix,lab,docs

- added: [**breaking**] remove frostline, graphite, hearth, matte-ink, nocturne and sumi ([#1200](https://github.com/scoot-sh/scoot/pull/1200))

### scoot-look,scootlock,scootui,scootctl

- added: put the lock text opposite the look's subject ([#1171](https://github.com/scoot-sh/scoot/pull/1171))

### scoot-look,scootnotify

- added: carry a look's [state] ladder into notify.toml ([#1129](https://github.com/scoot-sh/scoot/pull/1129))

### scootbar

- added: toasts emerge from the bar module they belong to ([#1130](https://github.com/scoot-sh/scoot/pull/1130))
- fixed: say why a tooltip did not open, instead of showing nothing silently ([#1395](https://github.com/scoot-sh/scoot/pull/1395))

### scootbar,ci

- fixed: close the bar's popups before a look change remakes it ([#1318](https://github.com/scoot-sh/scoot/pull/1318))

### scootbar,lab,docs

- fixed: an empty workspace's minimap draws no viewport outline ([#1198](https://github.com/scoot-sh/scoot/pull/1198))

### scootbar,scootnotify,lab

- added: bar minimap marks a notification source column ([#1139](https://github.com/scoot-sh/scoot/pull/1139))

### scootbar,scootui,nix,lab,docs

- added: show the power button by default, styled like scootnotify's cards ([#1297](https://github.com/scoot-sh/scoot/pull/1297))

### scootbar,site

- fixed: give each kind of failure line its own budget, and say why a tooltip closed ([#1399](https://github.com/scoot-sh/scoot/pull/1399))

### scootbg

- fixed: draw the old wallpaper again when a transition is cut short back to it ([#1372](https://github.com/scoot-sh/scoot/pull/1372))

### scootbg,scoot,scoot-look,scootctl,lab

- added: a wallpaper file per output shape (aspects), Afterglow baked at 16:10, 21:9 and 9:16 ([#1178](https://github.com/scoot-sh/scoot/pull/1178))

### scootbg,scootbg-mem

- fixed: wait longer at stop while several profiles are still saving ([#1315](https://github.com/scoot-sh/scoot/pull/1315))

### scootbg,scootbg-mem,scootlock

- fixed: save the last wallpaper when stopped by a signal ([#1309](https://github.com/scoot-sh/scoot/pull/1309))

### scootctl

- fixed: note the [apps.scoot] image as set aside under a worn wallpaper ([#1266](https://github.com/scoot-sh/scoot/pull/1266))
- fixed: report a failed look preview revert ([#1271](https://github.com/scoot-sh/scoot/pull/1271))
- fixed: keep ring colors in look save; show the unfocused ring in look goldens ([#1267](https://github.com/scoot-sh/scoot/pull/1267))

### scootctl,docs

- fixed: say that no font was found when a look is refused for want of one ([#1321](https://github.com/scoot-sh/scoot/pull/1321))

### scootctl,scoot-look

- fixed: check look wallpaper files on validate and install, render the [apps.scoot] image from its look ([#1260](https://github.com/scoot-sh/scoot/pull/1260))

### scootgreet

- fixed: catch faillock and tally2 lockout text in any language Linux-PAM ships ([#1164](https://github.com/scoot-sh/scoot/pull/1164))
- fixed: count unsafe with the compiler, drop the remaining invisible characters ([#1248](https://github.com/scoot-sh/scoot/pull/1248))
- added: supervise the login screen and fall back to a text login ([#1311](https://github.com/scoot-sh/scoot/pull/1311))

### scootgreet,scoot-dbus,scootui,lab,docs,ci

- added: add Suspend, Restart and Shut down to the login screen ([#1325](https://github.com/scoot-sh/scoot/pull/1325))

### scootgreet,scoot-dbus,scootui,scootlock,nix,site,lab

- added: a screen reader reads the login screen, and Super+Alt+S starts Orca there ([#1364](https://github.com/scoot-sh/scoot/pull/1364))

### scootgreet,scoot-xdg,scootui,scootlaunch,scootlock,lab,docs,ci

- added: offer the machine's people and sessions on the login screen ([#1326](https://github.com/scoot-sh/scoot/pull/1326))

### scootgreet,scootlock,scootui

- added: add the login screen ([#1317](https://github.com/scoot-sh/scoot/pull/1317))

### scootgreet,scootui,lab,ci,docs

- fixed: Tab in drawn order and the same power row on either text side, say a back waits for PAM, keep state-file edits ([#1352](https://github.com/scoot-sh/scoot/pull/1352))

### scootgreet,scootui,lab,docs

- added: pick who logs in and which session starts on the login screen ([#1328](https://github.com/scoot-sh/scoot/pull/1328))

### scootlaunch

- added: wait for the look picker's thumbnails before the default desktop shot ([#1220](https://github.com/scoot-sh/scoot/pull/1220))
- fixed: thumbs_drawn waits for a focus move's frame, and keep the picker log on a dead picker ([#1225](https://github.com/scoot-sh/scoot/pull/1225))

### scootlaunch,docs

- fixed: draw a tab in dmenu input as spacing ([#1202](https://github.com/scoot-sh/scoot/pull/1202))

### scootlock

- performance: keep one full-frame buffer per output ([#1169](https://github.com/scoot-sh/scoot/pull/1169))
- added: start the field on the output --output names ([#1172](https://github.com/scoot-sh/scoot/pull/1172))
- fixed: [**breaking**] show the field on the --output NAME output, over the keyboard's ([#1189](https://github.com/scoot-sh/scoot/pull/1189))

### scootlock,lab

- added: adopt the shared auth kit for the lock screen's secret, field and message row ([#1159](https://github.com/scoot-sh/scoot/pull/1159))
- added: draw the user's avatar with AvatarPainter, picture from AccountsService ([#1168](https://github.com/scoot-sh/scoot/pull/1168))

### scootlock,nix

- added: [**breaking**] signal readiness on --ready-fd, split the failure exits, and wait on it in the locker ([#1158](https://github.com/scoot-sh/scoot/pull/1158))

### scootlock,scoot-dbus,scootgreet,nix,ci,site,lab

- added: the session's screen reader reads the lock screen ([#1377](https://github.com/scoot-sh/scoot/pull/1377))

### scootlock,scoot-dbus,scootlaunch,nix,ci,site

- added: Super+Alt+S starts or stops the screen reader on the lock screen when one is installed ([#1396](https://github.com/scoot-sh/scoot/pull/1396))

### scootlock,scoot-look,scootctl,lab

- added: move the lock's password field: spinner, failure shake, reduced motion ([#1175](https://github.com/scoot-sh/scoot/pull/1175))

### scootlock,site

- fixed: stop the screen reader's own children with it, and end every stand-in the tests start ([#1405](https://github.com/scoot-sh/scoot/pull/1405))

### scootnotify

- fixed: push the owed count on a keyboard open after a bar restart ([#1127](https://github.com/scoot-sh/scoot/pull/1127))
- added: stack hit rectangles, touch and slide-to-dismiss ([#1136](https://github.com/scoot-sh/scoot/pull/1136))
- added: draw a source column map under a hovered card ([#1140](https://github.com/scoot-sh/scoot/pull/1140))
- added: show a card when the config is refused at start ([#1143](https://github.com/scoot-sh/scoot/pull/1143))
- fixed: refuse a msg wait --timeout past one year ([#1148](https://github.com/scoot-sh/scoot/pull/1148))
- fixed: keep the check command on the refused-config card and drop its go label ([#1151](https://github.com/scoot-sh/scoot/pull/1151))
- added: draw the app's icon on the notification center's group tiles ([#1152](https://github.com/scoot-sh/scoot/pull/1152))
- performance: decode only the toast feed's two messages, and re-ratify the size and Rss budgets ([#1154](https://github.com/scoot-sh/scoot/pull/1154))
- performance: lay the stack out only when a turn changed it ([#1155](https://github.com/scoot-sh/scoot/pull/1155))
- performance: leave the zone file unread when the stack is empty ([#1157](https://github.com/scoot-sh/scoot/pull/1157))

### scootnotify,lab

- fixed: break notification bodies at their newlines ([#1147](https://github.com/scoot-sh/scoot/pull/1147))
- fixed: draw a body that starts with spaces, break at CR, VT, FF and NEL ([#1150](https://github.com/scoot-sh/scoot/pull/1150))

### scootnotify,lab,docs

- added: notification capsules for progress updates ([#1141](https://github.com/scoot-sh/scoot/pull/1141))

### scootnotify,scoot-look,ci

- fixed: list every msg command in its error, and close gaps in the docs and CI checks ([#1310](https://github.com/scoot-sh/scoot/pull/1310))

### scootnotify,scootbar

- added: cards enter from and land in the bar's bell ([#1131](https://github.com/scoot-sh/scoot/pull/1131))

### scootnotify,scootbg-mem

- performance: hold no font while the card stack is empty ([#1215](https://github.com/scoot-sh/scoot/pull/1215))

### scootnotify,scootui

- performance: bring the center full repaint and layout back under main ([#1126](https://github.com/scoot-sh/scoot/pull/1126))
- performance: read the icon themes off the daemon's loop ([#1149](https://github.com/scoot-sh/scoot/pull/1149))
- performance: 9 fds and 1 thread at idle, down from 18 and 3 ([#1156](https://github.com/scoot-sh/scoot/pull/1156))

### scootnotify,scootui,scootlaunch

- added: draw theme and desktop-entry icons on cards ([#1146](https://github.com/scoot-sh/scoot/pull/1146))

### scootui,scoot-look,lab

- added: draw the avatar, user picker and session picker natively ([#1166](https://github.com/scoot-sh/scoot/pull/1166))

### scootui,scootbar,lab

- added: native power row with an inline confirm, and "Restart" in the bar ([#1165](https://github.com/scoot-sh/scoot/pull/1165))

### scootui,scootgreet,nix,docs

- fixed: find fonts the NixOS way and send the login screen's warnings to the journal ([#1327](https://github.com/scoot-sh/scoot/pull/1327))

### scootui,scootgreet,scootlock

- fixed: arm the clock for the minute it shows ([#1381](https://github.com/scoot-sh/scoot/pull/1381))

### scootui,scootgreet,scripts,docs

- fixed: match fontconfig's config lookup and require a vendored directory source in the packaging example ([#1350](https://github.com/scoot-sh/scoot/pull/1350))

### scootui,scootlock

- added: bake the auth kit's scrim and clock glow, draw the clock's display face ([#1160](https://github.com/scoot-sh/scoot/pull/1160))

### scootui,scootlock,lab

- added: native auth clock, message line and attempt timing ([#1124](https://github.com/scoot-sh/scoot/pull/1124))

### NixOS: scootgreet is the only login screen (breaking)

ReGreet is gone from scoot's NixOS module: `programs.scoot.greeter.enable`
now runs scootgreet, and the module no longer imports nixpkgs' ReGreet
module. What to change:

- `programs.scoot.greeter.daemon = "regreet"` fails evaluation: delete
  the line. `daemon = "scootgreet"` still works and changes nothing.
- `programs.scoot.greeter.softwareRendering` fails evaluation: delete it.
  scootgreet draws without a GPU.
- `services.displayManager.regreet.*` settings no longer do anything
  through scoot: remove them. A look's `apps/regreet.css` is no longer
  used, and the published looks ship no `regreet.css`.
- For a screen reader at the login screen, set `services.orca.enable =
  true`; nothing else is needed. Without it, no screen reader is added.

## [0.8.0](https://github.com/scoot-sh/scoot/compare/v0.7.24...v0.8.0) - 2026-12-03

### deps

- fixed: bump rustix to 1.1.6 and xattr to 1.7.0 (RUSTSEC-2026-0486) ([#999](https://github.com/scoot-sh/scoot/pull/999))

### scoot

- added: anti-aliased window corners and ring arcs, corner_profile ([#998](https://github.com/scoot-sh/scoot/pull/998))

### scoot,scoot-core,scoot-ipc,scootctl,scootlaunch,lab

- added: Alt/Super+Tab window switcher ([#1033](https://github.com/scoot-sh/scoot/pull/1033))

### scoot,scoot-look,lab,looks

- added: lit focus ring (focus_ring_glow, shape.ring-glow) ([#1055](https://github.com/scoot-sh/scoot/pull/1055))

### scoot,scootbar,scoot-look,lab,looks

- fixed: uniform continuous ring, clear ring is no ring, roomier workspace pill ([#1021](https://github.com/scoot-sh/scoot/pull/1021))

### scoot,scootbar,scootctl,scoot-ipc,scoot-look,scoot-rt,scootui,scootbg

- added: chrome cross-fades with the wallpaper on look apply ([#1053](https://github.com/scoot-sh/scoot/pull/1053))

### scoot,scootbar,scootnotify,scootui,scoot-ipc,scoot-look,lab,looks

- added: windows on the shared surface language, one gap ([#1016](https://github.com/scoot-sh/scoot/pull/1016))

### scoot,scootlaunch

- fixed: switcher review follow-ups ([#1078](https://github.com/scoot-sh/scoot/pull/1078))

### scoot-look,scootctl,lab,looks

- added: photo wallpaper test set, measured contrast, --from-image fixes ([#1014](https://github.com/scoot-sh/scoot/pull/1014))

### scoot-look,scootctl,scoot,scootlaunch,scootnotify,scootui,lab,nix

- added: [**breaking**] ship the eight lab looks, retire the old five, make afterglow the default and the dark --from-image base ([#1001](https://github.com/scoot-sh/scoot/pull/1001))

### scoot-look,scootctl,scootbg,lab

- added: scoot look new --from-image builds a look from a wallpaper ([#1000](https://github.com/scoot-sh/scoot/pull/1000))

### scoot-look,scootui,scootbar,scootnotify

- added: state ladder, alpha hairlines and a lit top edge ([#996](https://github.com/scoot-sh/scoot/pull/996))

### scoot-look,scootui,scootnotify,scootlaunch,scootbar,scoot,lab

- added: one app color and one surface language ([#1011](https://github.com/scoot-sh/scoot/pull/1011))

### scootbar,scoot-ipc,scoot,scoot-core,lab

- added: column minimap module ([#1002](https://github.com/scoot-sh/scoot/pull/1002))

### scootbar,scootnotify,scoot,scoot-ipc,scootctl,scoot-look,scootui,lab

- added: unify the bar and notifications ([#1012](https://github.com/scoot-sh/scoot/pull/1012))

### scootbar,scootui,scoot-look,lab

- added: bar shapes and module chrome ([#1039](https://github.com/scoot-sh/scoot/pull/1039))

### scootbg

- fixed: path dev-dependency on scootui so the deb build's cargo accepts it ([#1085](https://github.com/scoot-sh/scoot/pull/1085))

### scootbg,scoot,scoot-look,scootctl,lab,looks

- added: signature wallpaper transitions and feathered wipe and grow ([#1032](https://github.com/scoot-sh/scoot/pull/1032))

### scootbg,scootui,scootnotify,scoot,scoot-ipc,scoot-look,scootctl

- added: frosted backdrops for notification cards and center, reduce-transparency ([#1063](https://github.com/scoot-sh/scoot/pull/1063))

### scootbg-mem,scootui,scootlaunch

- added: locked secret buffer for the password field ([#1040](https://github.com/scoot-sh/scoot/pull/1040))

### scootctl,scoot,scoot-core,ci,deps

- fixed: dash-safe look-install watchdog, plus test and tooling follow-ups ([#1019](https://github.com/scoot-sh/scoot/pull/1019))

### scootgreet

- added: the greetd client and a headless scootgreet login ([#1043](https://github.com/scoot-sh/scoot/pull/1043))

### scootgreet,nix

- fixed: wait out EAGAIN on a non-blocking answer source ([#1077](https://github.com/scoot-sh/scoot/pull/1077))

### scootlaunch,scootctl,scoot-look,scootbg,scootui,scoot,lab

- added: look and wallpaper picker ([#1050](https://github.com/scoot-sh/scoot/pull/1050))

### scootlock

- added: ext-session-lock-v1 lock screen with PAM ([#1049](https://github.com/scoot-sh/scoot/pull/1049))

### scootnotify,scoot-rt,scootbar,lab

- added: header-first notification card ([#1006](https://github.com/scoot-sh/scoot/pull/1006))

### scootnotify,scootbar,scootctl,scoot,lab

- added: [**breaking**] notification center ([#1007](https://github.com/scoot-sh/scoot/pull/1007))

### scootnotify,scootbar,scootui,lab

- added: notification center on the Wash language, opened at the bell ([#1024](https://github.com/scoot-sh/scoot/pull/1024))

### scootnotify,scootui,scoot,scoot-ipc,lab

- added: notification thesis and the Wash card ([#1010](https://github.com/scoot-sh/scoot/pull/1010))

### scootui,scootbar

- added: tabular digits for the bar's numeric modules ([#995](https://github.com/scoot-sh/scoot/pull/995))

### scootui,scootbar,scootlaunch,scootnotify,scoot-look,lab,looks

- added: font weights and italic ([#1045](https://github.com/scoot-sh/scoot/pull/1045))

## [0.7.24](https://github.com/scoot-sh/scoot/compare/v0.7.23...v0.7.24) - 2026-11-08

### scootui,scootlaunch

- added: round the search ring and the match chip like the selection pill ([#991](https://github.com/scoot-sh/scoot/pull/991))

## [0.7.22](https://github.com/scoot-sh/scoot/compare/v0.7.21...v0.7.22) - 2026-11-07

### scootctl,scoot-look

- added: look auto --sun switches looks at sunrise and sunset ([#984](https://github.com/scoot-sh/scoot/pull/984))

## [0.7.21](https://github.com/scoot-sh/scoot/compare/v0.7.20...v0.7.21) - 2026-11-07

### scootctl,scoot-look

- added: look auto --follow-portal swaps when the desktop's light/dark setting flips ([#981](https://github.com/scoot-sh/scoot/pull/981))

## [0.7.20](https://github.com/scoot-sh/scoot/compare/v0.7.19...v0.7.20) - 2026-11-07

### scoot

- added: log what each --tty connector offers towards HDR, and what is missing ([#978](https://github.com/scoot-sh/scoot/pull/978))

## [0.7.19](https://github.com/scoot-sh/scoot/compare/v0.7.18...v0.7.19) - 2026-11-07

### scootbar

- fixed: tray help describes the item menus that shipped ([#975](https://github.com/scoot-sh/scoot/pull/975))

## [0.7.18](https://github.com/scoot-sh/scoot/compare/v0.7.17...v0.7.18) - 2026-11-07

### scoot

- added: route a --nested host's pointer gestures to the gesture entry points ([#962](https://github.com/scoot-sh/scoot/pull/962))

## [0.7.17](https://github.com/scoot-sh/scoot/compare/v0.7.16...v0.7.17) - 2026-11-06

### scootctl

- added: scoot look auto --schedule, light/dark switching by a systemd user timer ([#959](https://github.com/scoot-sh/scoot/pull/959))

## [0.7.16](https://github.com/scoot-sh/scoot/compare/v0.7.15...v0.7.16) - 2026-11-06

### scoot-look,scootctl

- added: font family and size overrides in [targets.<name>] ([#957](https://github.com/scoot-sh/scoot/pull/957))

## [0.7.15](https://github.com/scoot-sh/scoot/compare/v0.7.14...v0.7.15) - 2026-11-06

### scootctl

- added: scoot look install GIT-URL ([#952](https://github.com/scoot-sh/scoot/pull/952))

## [0.7.14](https://github.com/scoot-sh/scoot/compare/v0.7.13...v0.7.14) - 2026-11-06

### scoot-look,scootctl

- added: looks may override colors for the user's own look targets ([#950](https://github.com/scoot-sh/scoot/pull/950))

## [0.7.13](https://github.com/scoot-sh/scoot/compare/v0.7.12...v0.7.13) - 2026-11-06

### scootbg,nix

- added: lock screen shows the live per-output wallpaper ([#948](https://github.com/scoot-sh/scoot/pull/948))

## [0.7.12](https://github.com/scoot-sh/scoot/compare/v0.7.11...v0.7.12) - 2026-11-06

### scoot

- added: offer zwp_pointer_gestures_v1 behind [gestures] client_gestures ([#946](https://github.com/scoot-sh/scoot/pull/946))

## [0.7.11](https://github.com/scoot-sh/scoot/compare/v0.7.10...v0.7.11) - 2026-11-06

### scootlaunch

- added: windows mode over wlr-foreign-toplevel-management ([#941](https://github.com/scoot-sh/scoot/pull/941))

## [0.7.10](https://github.com/scoot-sh/scoot/compare/v0.7.9...v0.7.10) - 2026-11-05

### scoot

- fixed: withhold a top layer's frame callbacks under any covering fullscreen window ([#939](https://github.com/scoot-sh/scoot/pull/939))

## [0.7.6](https://github.com/scoot-sh/scoot/compare/v0.7.5...v0.7.6) - 2026-11-05

### scootbar

- fixed: opt the bar out of transparent huge pages, and not what it launches ([#927](https://github.com/scoot-sh/scoot/pull/927))

## [0.7.5](https://github.com/scoot-sh/scoot/compare/v0.7.4...v0.7.5) - 2026-11-05

### scootlaunch

- added: size the apps panel to its matches ([#925](https://github.com/scoot-sh/scoot/pull/925))

## [0.7.3](https://github.com/scoot-sh/scoot/compare/v0.7.2...v0.7.3) - 2026-11-05

### scoot

- fixed: create /tmp/.X11-unix before spawning XWayland ([#920](https://github.com/scoot-sh/scoot/pull/920))

## [0.7.2](https://github.com/scoot-sh/scoot/compare/v0.7.1...v0.7.2) - 2026-11-04

### scootlaunch

- fixed: even the fitted padding, no hit on a hidden row, no key allocation per icon hit ([#918](https://github.com/scoot-sh/scoot/pull/918))

### scootnotify

- fixed: queue clicks, keep a replace paused under hover, arm idle on a late seat ([#917](https://github.com/scoot-sh/scoot/pull/917))

## [0.7.0](https://github.com/scoot-sh/scoot/compare/v0.6.43...v0.7.0) - 2026-11-04

### scootlaunch

- fixed: [**breaking**] password mode never filters on the secret; dmenu docs and color pin ([#911](https://github.com/scoot-sh/scoot/pull/911))

## [0.6.43](https://github.com/scoot-sh/scoot/compare/v0.6.42...v0.6.43) - 2026-11-04

### scootbar

- fixed: read the pulse cookie without blocking or allocating ([#908](https://github.com/scoot-sh/scoot/pull/908))

## [0.6.42](https://github.com/scoot-sh/scoot/compare/v0.6.41...v0.6.42) - 2026-11-04

### scootbar,scootui,scootbg-mem

- fixed: allocation-failure audit, fallible file- and bus-sized blocks ([#894](https://github.com/scoot-sh/scoot/pull/894))

## [0.6.40](https://github.com/scoot-sh/scoot/compare/v0.6.39...v0.6.40) - 2026-11-03

### scoot

- fixed: cap capture and pointer cursor sessions per client ([#889](https://github.com/scoot-sh/scoot/pull/889))

## [0.6.39](https://github.com/scoot-sh/scoot/compare/v0.6.38...v0.6.39) - 2026-11-03

### scootctl

- added: look target add, a reviewed and trust-gated target pack (slice 3) ([#887](https://github.com/scoot-sh/scoot/pull/887))

## [0.6.38](https://github.com/scoot-sh/scoot/compare/v0.6.37...v0.6.38) - 2026-11-03

### scoot

- fixed: hold the whole CSD backdrop square in the ring strips, and pin the annulus gaps ([#885](https://github.com/scoot-sh/scoot/pull/885))

## [0.6.37](https://github.com/scoot-sh/scoot/compare/v0.6.36...v0.6.37) - 2026-11-03

### scoot

- fixed: paint CSD backdrop inside the ring strips, clipped to the outer arc ([#882](https://github.com/scoot-sh/scoot/pull/882))

## [0.6.36](https://github.com/scoot-sh/scoot/compare/v0.6.35...v0.6.36) - 2026-11-03

### scootbar

- fixed: grow a floating bar's shadow into its margins ([#878](https://github.com/scoot-sh/scoot/pull/878))

## [0.6.35](https://github.com/scoot-sh/scoot/compare/v0.6.34...v0.6.35) - 2026-11-02

### nix,scootctl,docs

- added: Nix-declared look targets plus six-app starter pack ([#876](https://github.com/scoot-sh/scoot/pull/876))

## [0.6.34](https://github.com/scoot-sh/scoot/compare/v0.6.33...v0.6.34) - 2026-11-02

### scoot-look,scootctl

- fixed: bound reload runs; ASCII-only outputs; join-site guard ([#874](https://github.com/scoot-sh/scoot/pull/874))

## [0.6.33](https://github.com/scoot-sh/scoot/compare/v0.6.32...v0.6.33) - 2026-11-02

### scoot-look,scootctl

- added: user-owned look targets (slice 1) ([#871](https://github.com/scoot-sh/scoot/pull/871))

## [0.6.32](https://github.com/scoot-sh/scoot/compare/v0.6.31...v0.6.32) - 2026-11-02

### scoot

- fixed: repaint the whole output on a corner_radius reload ([#868](https://github.com/scoot-sh/scoot/pull/868))

## [0.6.30](https://github.com/scoot-sh/scoot/compare/v0.6.29...v0.6.30) - 2026-11-01

### scoot-look,scootbar

- added: popups open with the notification-card entrance ([#863](https://github.com/scoot-sh/scoot/pull/863))

## [0.6.29](https://github.com/scoot-sh/scoot/compare/v0.6.28...v0.6.29) - 2026-11-01

### scoot-look,scootbar,scootui

- added: shadow and gradient depth tokens for the bar and its popups ([#861](https://github.com/scoot-sh/scoot/pull/861))

## [0.6.28](https://github.com/scoot-sh/scoot/compare/v0.6.27...v0.6.28) - 2026-11-01

### scoot-core,scoot,scoot-ipc,scootctl

- added: scroll the view to a column so a swipe settles on it ([#859](https://github.com/scoot-sh/scoot/pull/859))

### scoot-look,scootui,scootnotify

- fixed: truncate contrast ratios, correct layer comment, harden refused-socket test ([#858](https://github.com/scoot-sh/scoot/pull/858))

## [0.6.27](https://github.com/scoot-sh/scoot/compare/v0.6.26...v0.6.27) - 2026-11-01

### scootui

- performance: blend scaled composites row-first through a pooled scratch row ([#853](https://github.com/scoot-sh/scoot/pull/853))

## [0.6.26](https://github.com/scoot-sh/scoot/compare/v0.6.25...v0.6.26) - 2026-11-01

### scoot-look,scootctl

- fixed: compare and print contrast at full precision ([#852](https://github.com/scoot-sh/scoot/pull/852))

## [0.6.25](https://github.com/scoot-sh/scoot/compare/v0.6.24...v0.6.25) - 2026-11-01

### scootbar,looks

- added: pass the bar-opacity benchmark, lift the five pins ([#850](https://github.com/scoot-sh/scoot/pull/850))

### scootlaunch

- fixed: hold the fit remainder in the padding and round lengths one way ([#849](https://github.com/scoot-sh/scoot/pull/849))

## [0.6.23](https://github.com/scoot-sh/scoot/compare/v0.6.22...v0.6.23) - 2026-11-01

### scoot-look,scootui,scootnotify,scootlaunch,scootctl,docs

- added: resolve the look's UI font to a file at apply ([#842](https://github.com/scoot-sh/scoot/pull/842))

### nix

- fixed: the packaged `scoot` can reach libgbm, so the GPU scanout tier is
  available to a `--tty` session on a Nix host at all. Until now it never was:
  the tier calls libgbm through the in-tree stub's
  `dlopen("libgbm.so.1")` and links nothing — a `DT_NEEDED libgbm` is what
  GPU-free operation forbids — so `fixupPhase`'s `patchelf --shrink-rpath`
  was dropping mesa-libgbm's lib dir straight back out of the RUNPATH the cc
  wrapper had built from `buildInputs`. With no ld.so cache and no libgbm
  under `/run/opengl-driver/lib` (which carries the gbm *backend*,
  `gbm/dri_gbm.so`, not the library), that `dlopen` found nothing: every
  session logged `renderer chosen ... tier=cpu reason=no-gbm`, and a forced
  `--renderer gpu` failed `GbmDevice::new` with `Function not implemented` —
  the stub's own fail-closed `ENOSYS`. `postFixup` now adds the one entry
  back, after the shrink. Found on an Asahi M2 running the published flake,
  where `--nested --renderer gpu` had been reaching `GL Renderer: "Apple M2
  (G14G B0)"` all along: EGL was never the broken half. The packaging audit
  in `nix-build.yml` gains a third check — that some RUNPATH entry really
  holds `libgbm.so.1` — so this cannot regress silently again.

  What is measured so far is the loader half: the RUNPATH resolves
  `libgbm.so.1`, and `gbm_create_device` succeeds on that host's render node
  and KMS node. A `--tty` session logging `tier=gpu` from this package has
  not been captured yet.

  One behaviour note for GPU hosts whose Mesa is broken or absent rather than
  missing: `auto` used to stop at the `no-gbm` branch before loading
  anything, and now proceeds to probe EGL and the device, so such a box falls
  back later in the sequence and reports a different `reason=` than before.
  The short-circuit for virtual and display-only devices is unchanged, so
  VM, container and webtop sessions still resolve to the CPU renderer without
  loading a thing. Not breaking: no CLI, config schema or protocol changed.

## [0.6.22](https://github.com/scoot-sh/scoot/compare/v0.6.21...v0.6.22) - 2026-10-31

### scootlaunch,scootui

- fixed: draw at the compositor's scale instead of a 1x buffer ([#839](https://github.com/scoot-sh/scoot/pull/839))

### scootnotify,scootui,scootlaunch

- fixed: draw at the compositor's preferred scale ([#841](https://github.com/scoot-sh/scoot/pull/841))

## [0.6.21](https://github.com/scoot-sh/scoot/compare/v0.6.20...v0.6.21) - 2026-10-31

### scootlaunch

- added: --dmenu takes the look's shadow, fill and entrance ([#838](https://github.com/scoot-sh/scoot/pull/838))

### scootui,scootnotify,scootlaunch

- added: resolve the look's font family to a file and draw a real bold face ([#836](https://github.com/scoot-sh/scoot/pull/836))

## [0.6.20](https://github.com/scoot-sh/scoot/compare/v0.6.19...v0.6.20) - 2026-10-31

### scootnotify

- fixed: cards draw the look's radius; the file's radius wins when set ([#833](https://github.com/scoot-sh/scoot/pull/833))

### scootnotify,scootui

- added: a card's input region follows its rounded or pill outline ([#835](https://github.com/scoot-sh/scoot/pull/835))

## [0.6.19](https://github.com/scoot-sh/scoot/compare/v0.6.18...v0.6.19) - 2026-10-31

### scoot

- added: scroll binds, "super+scroll-down" = "focus-window down" ([#830](https://github.com/scoot-sh/scoot/pull/830))
- added: touchpad swipe gestures, three fingers scroll the strip ([#832](https://github.com/scoot-sh/scoot/pull/832))

## [0.6.18](https://github.com/scoot-sh/scoot/compare/v0.6.17...v0.6.18) - 2026-10-31

### scoot

- fixed: clip a window's surface tree to its geometry under corner_radius ([#825](https://github.com/scoot-sh/scoot/pull/825))

### scoot-look,nix

- fixed: leave named font families to fontconfig; ship metric-compatible fonts ([#827](https://github.com/scoot-sh/scoot/pull/827))

### scootnotify,scootlaunch,scoot-look,nix

- added: user effect overrides over any look ([#829](https://github.com/scoot-sh/scoot/pull/829))

## [0.6.17](https://github.com/scoot-sh/scoot/compare/v0.6.16...v0.6.17) - 2026-10-30

### scoot-look

- fixed: check dim on surface and the inactive ring; lift three looks' dim ([#824](https://github.com/scoot-sh/scoot/pull/824))

## [0.6.16](https://github.com/scoot-sh/scoot/compare/v0.6.15...v0.6.16) - 2026-10-30

### scootlaunch,scootui,scoot-look,scootnotify

- added: panel shadow, fill and motion ([#814](https://github.com/scoot-sh/scoot/pull/814))

### scootui,scootnotify,scoot-look

- added: card marks, pill outline, per-app accent and title style ([#812](https://github.com/scoot-sh/scoot/pull/812))

## [0.6.15](https://github.com/scoot-sh/scoot/compare/v0.6.14...v0.6.15) - 2026-10-30

### scootui,scootnotify,scoot-look,scoot-rt,scootctl

- added: card motion for notifications ([#811](https://github.com/scoot-sh/scoot/pull/811))

### scootui,scootnotify,scoot-look,scootctl

- added: shadow and gradient depth for notification cards ([#810](https://github.com/scoot-sh/scoot/pull/810))

## [0.6.14](https://github.com/scoot-sh/scoot/compare/v0.6.13...v0.6.14) - 2026-10-29

### scoot,scootlaunch

- added: a click outside the launcher panel dismisses it ([#803](https://github.com/scoot-sh/scoot/pull/803))

### scootbg

- fixed: rotation tests draw on a small output; a silent daemon is named ([#802](https://github.com/scoot-sh/scoot/pull/802))

### scootlaunch,scootui

- fixed: even panel spacing, full-width rounded selection, icons inside it ([#805](https://github.com/scoot-sh/scoot/pull/805))

## [0.6.13](https://github.com/scoot-sh/scoot/compare/v0.6.12...v0.6.13) - 2026-10-29

### scoot-look

- fixed: one look reached from two catalog dirs is not a shadow ([#799](https://github.com/scoot-sh/scoot/pull/799))

## [0.6.12](https://github.com/scoot-sh/scoot/compare/v0.6.11...v0.6.12) - 2026-10-29

### scoot

- fixed: the config help lists [virtual_input] and [animation], from one table ([#793](https://github.com/scoot-sh/scoot/pull/793))

### scootbar

- fixed: a refused spawn names the running commands to stop by hand ([#791](https://github.com/scoot-sh/scoot/pull/791))

## [0.6.11](https://github.com/scoot-sh/scoot/compare/v0.6.10...v0.6.11) - 2026-10-28

### scoot

- fixed: place a client cursor at a constant rounded hotspot; pin a live scale change ([#781](https://github.com/scoot-sh/scoot/pull/781))
- fixed: the CPU seat-reconnect swap keeps unbound heads and reports live:false when nothing presents ([#785](https://github.com/scoot-sh/scoot/pull/785))

### scootbg,scootlaunch

- fixed: two dev-VM-red tests: huge-page arena in the scootbg daemon, fd limit in a scootlaunch test ([#788](https://github.com/scoot-sh/scoot/pull/788))

## [0.6.10](https://github.com/scoot-sh/scoot/compare/v0.6.9...v0.6.10) - 2026-10-28

### scootnotify,nix

- added: theme.targets.notifications.enable = false turns the look layer off beside scootnotify ([#779](https://github.com/scoot-sh/scoot/pull/779))

### scootui,scootbg

- fixed: publish the control socket 0600 with no chmod-after-bind window ([#776](https://github.com/scoot-sh/scoot/pull/776))

## [0.6.9](https://github.com/scoot-sh/scoot/compare/v0.6.8...v0.6.9) - 2026-10-27

### scoot

- fixed: serve pointer cursor sessions so a VNC viewer shows the pointer ([#774](https://github.com/scoot-sh/scoot/pull/774))

### scootlaunch

- fixed: socket claim follow-ups F1-F9 ([#772](https://github.com/scoot-sh/scoot/pull/772))

## [0.6.8](https://github.com/scoot-sh/scoot/compare/v0.6.7...v0.6.8) - 2026-10-27

### scoot

- fixed: put an output-less layer surface on the pointer's output ([#768](https://github.com/scoot-sh/scoot/pull/768))
- fixed: deferred reply for reload --wait-wallpaper ([#769](https://github.com/scoot-sh/scoot/pull/769))

### scootlaunch

- fixed: atomic toggle claim and owner-only socket ([#766](https://github.com/scoot-sh/scoot/pull/766))

## [0.6.7](https://github.com/scoot-sh/scoot/compare/v0.6.6...v0.6.7) - 2026-10-27

### scoot

- fixed: hand each wl_keyboard.keymap send its own file description ([#764](https://github.com/scoot-sh/scoot/pull/764))

### scootctl,scoot-look

- fixed: downgrade the foot fragment for foots before 1.26 ([#762](https://github.com/scoot-sh/scoot/pull/762))

## [0.6.6](https://github.com/scoot-sh/scoot/compare/v0.6.5...v0.6.6) - 2026-10-27

### scoot

- added: slide windows vertically as well as horizontally ([#749](https://github.com/scoot-sh/scoot/pull/749))
- added: optional spring easing for the window slide ([#751](https://github.com/scoot-sh/scoot/pull/751))
- added: slide the incoming strip on workspace switches ([#752](https://github.com/scoot-sh/scoot/pull/752))
- fixed: continue viewport slide from the visual on mid-flight retarget ([#754](https://github.com/scoot-sh/scoot/pull/754))
- added: fade new tiled windows in on open ([#753](https://github.com/scoot-sh/scoot/pull/753))
- fixed: make the open fade new-only and drop the dead close fade ([#755](https://github.com/scoot-sh/scoot/pull/755))

### scoot

- added: a `"spring"` easing for the optional `[animation]` slide (niri-style: overshoots ~9% past the target, then settles; still lands exactly on time and goes idle). Same retarget-from-visual and damage discipline, still no client re-commit; a baked table keeps it to a lookup and a lerp per window per frame. Not breaking: new spelling only, default still `"ease-out"`, no CLI or protocol changed.
- added: the optional `[animation]` slide now moves vertically as well as horizontally, so stacked windows in one column slide to their new y instead of jumping. Same interpolation, retarget-from-visual and damage discipline, still no client re-commit. Not breaking: no new option, no CLI or protocol changed.
- added: the optional `[animation]` slide now carries workspace switches: the incoming strip slides in from the output edge as one viewport offset (right for a higher workspace, left for a lower one), empty workspaces snap, each output animates independently. Same zero-cost-when-off bar, damage limited to the incoming rects, no client re-commit, lock and reload-disable snap. Not breaking: no new option, no CLI or protocol changed.
- added: the optional `[animation]` gate now also fades new tiled windows in on open (`0 → 1`) over the same `duration_ms`/`easing` as the slide. A window that scrolls back into view after a sibling closes snaps instead of fading, and a close snaps (a real client destroys its surface on close, so there is nothing left to fade out). Same zero-cost-when-off bar, frames only while in flight, damage limited to the fading rects, no client re-commit, lock and reload-disable snap. Not breaking: no new option, no CLI or protocol changed.

## [0.6.5](https://github.com/scoot-sh/scoot/compare/v0.6.4...v0.6.5) - 2026-10-25

### scoot

- added: optional horizontal slide animation for windows, off by default ([#744](https://github.com/scoot-sh/scoot/pull/744))

### ci

- changed: edits to `docs/examples/*/{scoot.toml,bar.toml,foot.ini}` now run the scoot jobs (the shipped-looks agreement check reads them during `nix flake check`; before, such an edit ran nothing and could break main), and `vm/compositor-deps.nix` no longer runs the macOS job (its shell is Linux-gated). Not breaking: no CLI, config schema or protocol changed.

### ci

- changed: cut the CI critical path without losing coverage: the serial `linux-features` job is split into parallel `linux-xwayland` and `linux-minimal` jobs, and the Linux flake evaluation (`nix fmt`, `nix flake check`, the FlakeHub all-systems gate) moves out of the serial `linux` job into a parallel `nix-check` job (macOS keeps its own `nix flake check` for the Darwin systems). PR cancel-in-progress no longer applies to main. Not breaking: no test, check or matrix entry removed or loosened.
- changed: cut the scootbar CI critical path without losing coverage: the serial `scootbar` job (~21.5m) is split into four parallel jobs on the same gate (`scootbar-modules`, `scootbar-lint`, `scootbar-test`, `scootbar-fuzz`), sharing one read-only `scootbar-cargo-` cache line, so a full run costs the slowest quarter instead of the sum. Also fixed the classify filters that skipped dependent jobs (scoot-core, scootbg-mem, scoot-rt, scoot-dbus fan-out, the scootui manifest's launch leg, and the catch-all's missing portal leg), with `scripts/check-ci-filters.py` plus a table-driven test run in the classify job so the filters cannot rot. Not breaking: no test, matrix entry, fuzz run or check removed or loosened.

### scoot

- added: an optional `[animation]` table that slides tiled windows horizontally to their new place instead of jumping (`enabled = false` by default, `duration_ms = 150`, `easing = "ease-out"` or `"linear"`; re-applies live with `scoot msg reload`). Off by default and free when off; when on, only the moving windows are redrawn per frame and screenshots show the slide while `scoot msg windows` keeps reporting the final geometry. Not breaking: new option default off, no CLI or protocol changed.

### ci,docs

- changed: the scoot-side `bump-downstreams.yml` workflow and release.yml's `dispatch-downstreams` job are removed, along with the `DOWNSTREAM_BUMP_TOKEN` secret they needed. try-scoot and scoot-iso each have a manual `bump-scoot.yml` that opens the bump PR with its own `GITHUB_TOKEN` and dispatches its CI; the steps are on the cut-a-release page. Not breaking: no CLI, config schema or protocol changed.

## [0.6.4](https://github.com/scoot-sh/scoot/compare/v0.6.3...v0.6.4) - 2026-10-25

### ci,docs

- added: the ISO install path is documented, and a published release opens scoot-pin bump PRs in try-scoot and scoot-iso (needs the `DOWNSTREAM_BUMP_TOKEN` secret) ([#733](https://github.com/scoot-sh/scoot/pull/733)). Fixed the bump workflow's bad pinned action SHA ([#737](https://github.com/scoot-sh/scoot/pull/737)). Not breaking: no CLI, config schema or protocol changed.

### nix

- added: the default lock screen shows the look's wallpaper blurred instead of a flat color, keeps the password indicator always visible, and shows an unlock message over every output (`Locked. Type your password and press Enter to unlock.`), with a wrong password saying so. The locker behind it is now `swaylock-effects` (stock swaylock plus image effects, same MIT license): set `desktop.idle.lock.daemon = "swaylock"` for the same blurred screen with the hidden-until-you-type indicator and no message. The blur is baked in at build time (this compositor publishes no `wlr-screencopy`, so a live screenshot has nothing to capture against it): the blur is built from the Nix-configured look's wallpaper, so a wallpaper set at runtime is not picked up, even by a rebuild. Without a wallpaper the lock falls back to a navy screen with the indicator and message still on; with no look it falls back to a navy screen with a white ring, so a session never locks to the locker's white default again. Not breaking for the defaults: no option renamed or removed, and a value set in `desktop.idle.lock.settings` still wins per key. If you set `desktop.idle.lock.package` to stock `swaylock` while leaving `daemon` at its new default, the locker stops reading the config at the first effects-only key and locks to a flat color with no message: set `daemon = "swaylock"` beside it.

## [0.6.3](https://github.com/scoot-sh/scoot/compare/v0.6.2...v0.6.3) - 2026-10-24

### nix

- fixed: the desktop automounter default now runs udiskie with every kernel-keyring test off (`test_keyutils` and the whole of `test_cache`, including `TestPasswordCache`), which need a working kernel keyring and failed the build under Docker's default seccomp profile (`keyctl(2)` refused with EPERM). The rest of the suite still runs. Point `desktop.automount.package` at your own build to run them. Not breaking: no CLI, config schema or protocol changed.

## [0.6.2](https://github.com/scoot-sh/scoot/compare/v0.6.1...v0.6.2) - 2026-10-24

### nix

- fixed: the desktop default editor sets `EDITOR` and `VISUAL` at `mkOverride 900`, so it beats nixpkgs' `nano` default instead of conflicting with it, and merges with `programs.neovim.defaultEditor` when both name `nvim`. A value you set still wins outright. Not breaking: no CLI, config schema or protocol changed.
- fixed: the desktop automounter default runs udiskie with its flaky kernel-keyring tests off (`test_keyutils`, `test_cache::test_is_valid`), which need a working kernel keyring and failed the build without one. The rest of the suite still runs. Point `desktop.automount.package` at your own build to run them. Not breaking: no CLI, config schema or protocol changed.

## [0.6.1](https://github.com/scoot-sh/scoot/compare/v0.6.0...v0.6.1) - 2026-10-24

### scootctl,looks,nix

- added: nvim look leaf and a desktop default-editor option ([#726](https://github.com/scoot-sh/scoot/pull/726))

### looks,scoot-look,scootctl,nix

- added: a Neovim colorscheme leaf (`apps/nvim.lua`) in every shipped look that ships a Helix theme, wired everywhere the Helix leaf is: copied into the render, dropped from untrusted installs (`--trust` keeps and prints it), checked by `scoot look wiring` (link `~/.config/nvim/colors/scoot-look.lua` at the state leaf, select with `:colorscheme scoot-look`), and linked from the flake by `desktop.theme.targets.editor` (loaded, never selected; `targets.editor.nvim.enable` selects it, skipped while home-manager's `programs.neovim` owns the config). Running nvim recolors live with no signal: the colorscheme watches itself and re-sources on change. Not breaking: the new leaf and the new `--json` wiring item are additive, and the render-version bump only retires cached renders.
- added: a desktop default editor (`programs.scoot.desktop.apps.editor.default`, null, `"nvim"` or `"helix"`). Set: the editor installs, `EDITOR` and `VISUAL` name its binary (home.sessionVariables, NixOS `environment.variables`), and `text/plain` (and `text/*`) open through a terminal entry running it (`foot -e`, following the terminal option). Each value is a default, so a value you set wins outright.

## [0.6.0](https://github.com/scoot-sh/scoot/compare/v0.5.0...v0.6.0) - 2026-10-23

### scoot,scoot-ipc,scootctl

- added: [**breaking**] global shortcuts stage 1 (compositor side) ([#717](https://github.com/scoot-sh/scoot/pull/717))

### scoot-globalshortcuts-portal

- added: GlobalShortcuts portal backend (stage 2) ([#718](https://github.com/scoot-sh/scoot/pull/718))

### scoot-look,looks

- added: fade the wallpaper on shipped-look swaps ([#721](https://github.com/scoot-sh/scoot/pull/721))

### scootctl,nix

- fixed: fall back past missing look fonts instead of refusing ([#719](https://github.com/scoot-sh/scoot/pull/719))

### scoot,scoot-ipc,scootctl

- **Breaking: the IPC protocol is now 13.** The `shortcuts` reply and the `shortcut_activated`, `shortcut_deactivated` and `shortcuts_changed` tags are new `Response` variants: a client built for protocol 12 handed one fails its decode, so anything that reads the `shortcuts` reply or subscribes to `global-shortcut` must run from the same build as the session (same-build `scoot msg` always is). The request halves are additive: `shortcut-register`, `shortcut-unregister`, `shortcuts` or `shortcut-bind` sent to an older compositor answers an ordinary `error`, never a misapplied request.
- added: portal global shortcuts, stage 1 (compositor side) — apps register `(app_id, shortcut_id)` chords over IPC (`shortcut-register`, `shortcut-bind`, `shortcuts`, `shortcut-unregister`), users assign chords in the new `[global_shortcuts]` table, and presses/releases stream to `global-shortcut` subscribers as `shortcut_activated`/`shortcut_deactivated` (plus `shortcuts_changed`). Compositor binds always win, nothing fires while locked, registrations die with their connection. The portal backend itself (stage 2) is still to come.

### scoot-globalshortcuts-portal

- added: the GlobalShortcuts portal backend (stage 2) — `scoot-globalshortcuts-portal daemon` owns `org.freedesktop.impl.portal.desktop.scoot`, serves `org.freedesktop.impl.portal.GlobalShortcuts` v2, registers each portal session's shortcuts with the compositor and turns presses/releases into `Activated`/`Deactivated`/`ShortcutsChanged` signals. Ships with deb, rpm and Arch packages, NixOS/home-manager modules and the `scoot.portal` selection. Additive: no IPC change, so the protocol stays 13. Any same-user IPC client keeps the stage-1 primitives (register, bind, subscribe) — the backend is the same user, not a sandbox boundary.

### scootctl,nix

- fixed: a look whose named font family is not installed applies instead of refusing. `scoot look apply` (and `validate`) falls back through the look's other families, then fontconfig's generic sans-serif/monospace answer, with a note naming the substitution, and refuses only when no usable font file exists at all. Not breaking: the CLI, the `--json` shapes and the config schema are unchanged — a swap that used to exit 1 now exits 0 carrying a note.
- fixed: `scoot look next`/`prev` skip past looks that still refuse and land on the next look that applies, reporting each skip; a catalog where every other look refuses no longer wedges the keypress.
- added: a degraded or failed look swap posts one short desktop notification through the user's own notification daemon (`notify-send` to `org.freedesktop.Notifications`), so the `Super+Shift+T` keypress — whose output goes nowhere — is visible in the UI. Clean swaps stay silent; nothing new runs, and a missing service never fails the swap.
- fixed: the Nix modules install the families the enabled looks name. Home-manager turns `fonts.fontconfig.enable` on with the fonts target so `fc-match` sees the installed Nerd faces; the NixOS module puts the bar, sans and terminal faces on the system fontconfig path (it previously carried only the greeter's sans, so `apply` refused the other two on NixOS systems without the home-manager theme). Opt out per target as before (`desktop.theme.targets.fonts.enable = false` installs nothing).

### looks,scoot-look

- changed: the five shipped looks fade the wallpaper on every swap (`transition = "fade"`, animating at scootbg's defaults: 500 ms, `ease-out`). Not breaking ([versioning](docs/versioning.md)): no CLI, config schema or protocol changed, and the schema default stays `none` — custom looks without a `transition` render exactly what they did, and setups without scootbg ignore the key.
- fixed: a color wallpaper renders `color` and `transition` only. The renderer used to emit `mode` and `fill` beside a color, which scootbg refuses (`` `mode` applies to an `image`, and there is none``), so a color look's swap reported applied while the old wallpaper stayed. Image wallpapers render exactly what they did.

## [0.5.0](https://github.com/scoot-sh/scoot/compare/v0.4.1...v0.5.0) - 2026-10-21

Breaking changes: the Nix defaults for the launcher and the notification daemon changed (see the two Breaking sections below); each has a one-line escape hatch.

### scootctl

- added: look apply reloads a running scootnotify ([#711](https://github.com/scoot-sh/scoot/pull/711))

### scootlaunch

- fixed: readable match highlight on the selected row; per-label tiles for icon-less rows ([#709](https://github.com/scoot-sh/scoot/pull/709))

### Breaking: notifications default to scootnotify

`programs.scoot.desktop.notifications.daemon` now defaults to `scootnotify`:
the keymap's three binds and the bar's click sit on `scootnotify msg`, and
there is no mako package, config or feed script unless asked for. The
profile runs the daemon with no extra import (its unit plus the
`org.freedesktop.Notifications` activation file); an explicit
`scoot.homeModules.scootnotify` / `scoot.nixosModules.scootnotify`
beside it merges harmlessly, and enabling both daemons at once is
refused at eval. Set `notifications.daemon = "mako"` to keep mako.
Upgrading from a mako default swaps the unit, config and feed for
scootnotify's; with home-manager's default (`startServices = true`, sd-switch) the
switch stops the removed mako unit. If notifications go silent anyway
(`startServices` set to `suggest`, no user systemd at switch time, or mako
reactivated over D-Bus), `systemctl --user stop mako` (or log out/in) clears the leftover owner
(the new daemon exits 3 while the name is taken). mako's flat
`notifications.settings` do not carry over (an eval warning names
`programs.scootnotify.settings` instead), and a taken bus name stops the
unit with exit 3. A look swap re-renders `notify.toml` and `scoot look
apply` reloads the running daemon live (cards, history and DND survive). Direct module users on stock nixpkgs need the scootnotify
package from this flake (`overlays.default`) or the escape hatch.
Measurements and the migration notes: [Migrating from mako](https://www.scoot.sh/desktop/#migrating-from-mako).

### Breaking: the launcher defaults to scootlaunch

`programs.scoot.desktop.launcher.daemon` now defaults to `scootlaunch`, and the
clipboard, network, bluetooth and capture menus follow it. Set
`launcher.daemon = "fuzzel"` to keep fuzzel. Dismissing a dmenu pick exits 1
(fuzzel: 2), and `--run` lists PATH executables only (fuzzel adds them to the app
list). Direct module users on stock nixpkgs need the scootlaunch package from
this flake (`overlays.default`) or the escape hatch. Measurements and the
migration notes: [Migrating from fuzzel](https://www.scoot.sh/desktop/#launcher).

## [0.4.1](https://github.com/scoot-sh/scoot/compare/v0.4.0...v0.4.1) - 2026-10-20

### scootnotify

- added: native DND and unread feed to the bar ([#689](https://github.com/scoot-sh/scoot/pull/689))
- added: scootnotify ships as a release binary and as deb, rpm and Arch packages (user unit and D-Bus activation file included); `install.sh --notify` installs it and refuses while another notification daemon owns the name ([#699](https://github.com/scoot-sh/scoot/pull/699))
- added: Nix modules for scootnotify and an opt-in `desktop.notifications.daemon = "scootnotify"` switch (default stays mako), themed from the active look ([#698](https://github.com/scoot-sh/scoot/pull/698))

## [0.4.0](https://github.com/scoot-sh/scoot/compare/v0.3.1...v0.4.0) - 2026-10-20

### scoot-dbus,scootbar

- changed: extract the hand-rolled D-Bus client ([#665](https://github.com/scoot-sh/scoot/pull/665))

### scootlaunch

- added: desktop entry index, Exec expansion and --list --json ([#663](https://github.com/scoot-sh/scoot/pull/663))
- added: fuzzy matching and frecency, --query --json ([#664](https://github.com/scoot-sh/scoot/pull/664))
- added: launch picks with token, scope, fallback and DBusActivatable ([#676](https://github.com/scoot-sh/scoot/pull/676))
- added: dmenu and run modes ([#678](https://github.com/scoot-sh/scoot/pull/678))
- added: --run-id headless launch with agent JSON schema ([#680](https://github.com/scoot-sh/scoot/pull/680))
- added: icon-theme lookup with PNG first, SVG via resvg ([#679](https://github.com/scoot-sh/scoot/pull/679))
- added: overlay exclusive-keyboard panel with entry, list, toggle and look layer ([#674](https://github.com/scoot-sh/scoot/pull/674))

### scootnotify

- added: the control socket, msg, JSON, subscribe and wait, scoped reload ([#684](https://github.com/scoot-sh/scoot/pull/684))
- added: [**breaking**] do not disturb, the history ring and restore, [[rule]] with exec ([#685](https://github.com/scoot-sh/scoot/pull/685))
- added: cards, the stack, lock and idle rules, outputs, the look layer ([#683](https://github.com/scoot-sh/scoot/pull/683))

### scootnotify,scoot-dbus

- added: the notification server and its model, headless ([#668](https://github.com/scoot-sh/scoot/pull/668))

### scootui

- fixed: inset entry, list and selector text half an em from the edge ([#677](https://github.com/scoot-sh/scoot/pull/677))

### scootui,scoot-rt,scootbar

- changed: extract drawing half ([#662](https://github.com/scoot-sh/scoot/pull/662))

### scootui,scootbar

- changed: extract Wayland scaffolding (move only) ([#666](https://github.com/scoot-sh/scoot/pull/666))
- changed: extract control socket server half (move only) ([#669](https://github.com/scoot-sh/scoot/pull/669))

### scootui,scootbg-mem

- added: on-demand surfaces for popups, panels and the greeter ([#671](https://github.com/scoot-sh/scoot/pull/671))

## [0.3.1](https://github.com/scoot-sh/scoot/compare/v0.3.0...v0.3.1) - 2026-10-18

### looks

- added: bundle the maintainer's vinyl-sunset image and retheme ([#647](https://github.com/scoot-sh/scoot/pull/647))

### scoot

- fixed: never bind the host's own wayland socket ([#655](https://github.com/scoot-sh/scoot/pull/655))

### scootctl

- added: looks help covers every flag, errors name the fix ([#649](https://github.com/scoot-sh/scoot/pull/649))

## [0.3.0](https://github.com/scoot-sh/scoot/compare/v0.2.1...v0.3.0) - 2026-10-17

### looks

- added: the five shipped looks as look.toml, validated in CI ([#610](https://github.com/scoot-sh/scoot/pull/610))

### nix

- added: [**breaking**] the programs.scoot.looks catalog, look as the declared default, the switch rule ([#634](https://github.com/scoot-sh/scoot/pull/634))

### nix,scootctl

- added: [**breaking**] Stylix becomes a synthesized stylix look ([#642](https://github.com/scoot-sh/scoot/pull/642))

### scoot,scoot-ipc,scootctl

- added: look-scoped reload in the compositor ([#617](https://github.com/scoot-sh/scoot/pull/617))
- added: compositor IPC for looks (look-apply and looks) ([#635](https://github.com/scoot-sh/scoot/pull/635))

### scoot,scoot-ipc,scootctl,looks

- added: [**breaking**] the compositor reads a look layer under the user config ([#613](https://github.com/scoot-sh/scoot/pull/613))

### scoot,scootbar,scoot-look

- added: per-session look state for headless and --private-look sessions ([#616](https://github.com/scoot-sh/scoot/pull/616))

### scoot,scootctl,scoot-look

- added: look next, prev, random and timed previews ([#636](https://github.com/scoot-sh/scoot/pull/636))

### scoot-look

- added: finish look-format: CI job, site reference, non-Nix test, panic-safe contrast ([#608](https://github.com/scoot-sh/scoot/pull/608))
- added: import-base16 maps any scheme to a source look ([#611](https://github.com/scoot-sh/scoot/pull/611))

### scoot-look,scootctl

- added: Helix, btop and starship look leaves ([#639](https://github.com/scoot-sh/scoot/pull/639))

### scoot-look,scootctl,nix

- added: look leaves for mako, wob, fcitx5 and the night light ([#632](https://github.com/scoot-sh/scoot/pull/632))
- added: the greeter's look follows the declared look, resolved at build time ([#638](https://github.com/scoot-sh/scoot/pull/638))

### scoot-look,scootctl,scoot

- added: foot follows a swap via a rendered foot.ini ([#633](https://github.com/scoot-sh/scoot/pull/633))

### scoot-look,scootctl,scoot,nix

- added: look leaves for swaylock, fuzzel and the pickers ([#631](https://github.com/scoot-sh/scoot/pull/631))

### scootbar

- added: keep modules running on a style-only reload ([#609](https://github.com/scoot-sh/scoot/pull/609))
- added: looks picker bar module and launcher list ([#637](https://github.com/scoot-sh/scoot/pull/637))

### scootbar,scoot-look

- added: read a look layer under bar.toml, with a look-scoped reload ([#612](https://github.com/scoot-sh/scoot/pull/612))

### scootctl,scoot,docs

- added: look new, watch and preview capture ([#640](https://github.com/scoot-sh/scoot/pull/640))

### scootctl,scoot,scootbg

- added: scoot look apply and the atomic swap ([#628](https://github.com/scoot-sh/scoot/pull/628))

### scootctl,scoot-look

- added: toolkit keys and files follow a swap ([#630](https://github.com/scoot-sh/scoot/pull/630))
- added: look install, export and save behind the trust boundary ([#644](https://github.com/scoot-sh/scoot/pull/644))

### `install.sh --look` installs the look catalog (breaking)

- **`install.sh --look NAME` no longer writes `config.toml`,
  `bar.toml`, helper scripts or wallpapers into `~/.config/scoot`.**
  It installs the five shipped looks as plain files under
  `<prefix>/share/scoot/looks` and runs `scoot look apply NAME`, so
  switching looks later is `scoot look apply`. A `config.toml` or
  `bar.toml` that is still byte-identical to an earlier `--look`
  run's output has its look keys removed so the look layer shows
  through; any other file is left alone, and the apply names the
  keys it shadows. `--uninstall` removes the catalog files.

### Stylix becomes a synthesized `stylix` look (breaking)

- **With Stylix in use, the desktop themes from a look named
  `stylix`, synthesized from the Stylix palette at build time, and
  the declared default follows it.** No app module reads Stylix
  anymore; the per-setting Stylix defaults in `settings` are gone.
  **Breaking:** `programs.scoot.stylix.enable` keeps its name and
  changes meaning ("synthesize the look and make it the default",
  still default true), `programs.scoot.stylix.extends` is new
  (`"ginger-night"` with the desktop profile on, null otherwise),
  and `programs.scootbar.stylix.enable` is now the bar-only path
  (below). `programs.scoot.stylix.wallpaper.enable` keeps its
  meaning: whether the look carries `stylix.image` (set it to
  `false` for a solid color). Migration: nothing to edit unless you
  set these options for their old meaning; to pin a look under
  Stylix, set `programs.scoot.look`.
- **Profile users with Stylix and no explicit `look` see one
  palette now.** GTK and Qt colors, mako, fuzzel and the pickers,
  swaylock, wob and fcitx5 move from ginger-night's palette to
  Stylix's. Compositor and bar colors and fonts, the wallpaper, the
  night temperature, and the terminal, shell, editor and monitor
  files are unchanged. The `stylix` look inherits shape and opacity
  from its base like every look: rounded windows arrive, the bar
  stays opaque (`bar = 1.0` in every shipped look).
- **Stylix with an explicit `look`: the look now wins in the
  compositor and bar where Stylix used to.** Paths a Stylix
  home-manager target writes stay Stylix's — scoot never writes a
  path an upstream module owns — so turn those targets off for one
  look everywhere (`stylix.targets.<app>.enable = false`; `scoot
  look apply` names the owned apps). Stylix without the profile is
  unchanged.
  See [Theming](site/src/content/docs/scoot/theming.md#stylix).
- **Standalone scootbar under Stylix renders a fixed layer.**
  `programs.scootbar.stylix.enable` (default true) now renders the
  `stylix` look's bar fragment at build time and pins it as `[look]
  layer`, instead of baking Stylix values into `settings`. Your file
  and flags still win per key over the layer. With a scoot catalog
  present the option does nothing and warns; set it to `false` to
  silence the warning.
  See [scootbar theming](site/src/content/docs/scootbar/theming.md#from-stylix).

## [0.2.1](https://github.com/scoot-sh/scoot/compare/v0.2.0...v0.2.1) - 2026-10-14

### scoot

- fixed: the xwayland reload refusal names the Xwayland binary, not a build ([#593](https://github.com/scoot-sh/scoot/pull/593))

## [0.2.0] - 2026-10-14

### One `scoot` build: GPU and CPU renderers in a single binary (breaking)

- **There is one build now: `scoot`.** The GPU scanout tier is compiled
  in by default and reaches libgbm at run time instead of linking it,
  so the same binary scans out from the GPU on real hardware and runs
  with no GPU stack installed — and `auto` (the default renderer
  request) picks the tier per session. XWayland is compiled in by
  default too (`default = ["gpu-scanout", "xwayland"]`). **Breaking:**
  the `scoot-gpu`, `scoot-gpu-xwayland` and `scoot-xwayland` packages
  are gone (no aliases), and the `runtime-gbm` Cargo feature is gone
  (folded into `gpu-scanout`, which is now a default feature).
  Migration: install `scoot` where you installed any of those, and drop
  `--features runtime-gbm` (it is already on). If you pass `--features`
  explicitly, add `gpu-scanout` / `xwayland` or use
  `--no-default-features` for the CPU-only minimal build (cargo only:
  `cargo build --no-default-features` — no GBM code, no libgbm, no X11
  code; there is no published minimal Nix package).
  See [Builds and renderers](site/src/content/docs/reference/builds/).

### XWayland is compiled in by default (not breaking)

- **Every default `scoot` build now carries XWayland support; there is no
  separate X11 binary to pick.** XWayland still starts only when asked, by
  `--xwayland` or `[xwayland] enabled` — default sessions are byte-identical
  and start no X server, open no X socket, and need no Xwayland binary on
  `PATH`. To run X11 apps: install the `Xwayland` binary beside scoot and
  turn the knob on. Without the binary (or on the CPU-only minimal build,
  `cargo build --no-default-features`, which carries no X11 code) the knob
  logs loudly and the session runs Wayland-only. Not breaking: no flag,
  config key, or IPC shape changes (the separate `-xwayland` packages are
  collapsed by the one-build follow-up above).
  See [XWayland](site/src/content/docs/scoot/xwayland.md).

### the nightly binaries are retired; the installer takes tagged releases and can update (breaking)

- **Breaking: the portable `nightly` build is gone and `install.sh`
  installs tagged releases only.** `--nightly` is rejected with a
  one-line error pointing at the Nix flake for `main`, and with no
  tagged release yet the script fails instead of installing `main`.
  The moving `nightly` prerelease is deleted after merge. Migration:
  drop `--nightly` (tagged releases) or take the Nix flake's rolling
  release to run `main`. See [Install](site/src/content/docs/start/install.md)
  and [Releases](site/src/content/docs/reference/releases.md).
- **The same script now updates.** A re-run installs the newest tagged
  release, or prints `already up to date (<version>)` and changes
  nothing (`--force` reinstalls anyway). `--check` compares the
  installed version with the newest tag without installing anything
  (exit 0 if current, 10 if an update exists, 1 on error). What was
  installed is recorded beside the install manifest
  (`channel=release`, version, tag, date), and `--uninstall` removes
  the record too.

### One version for every binary, and builds that say where they came from

- **scoot, `scoot msg`, scootbg and scootbar now share one version, and
  one tag (`vX.Y.Z`) releases them all.** The first release is v0.2.0.
  Install and upgrade them together; compatibility between them is
  carried by protocol numbers, which `--version` still prints
  ([versions](site/src/content/docs/reference/versions.md)).
- **A build that is not a release labels its version** with the last
  release and the commit: `scoot 0.2.0+14.g615608c (ipc protocol 10)`.
  The line keeps its shape, and the IPC `version` reply carries the same
  string. Release builds, and Nix builds, print the plain version.
- **FlakeHub's rolling releases of `main` are now numbered one minor
  ahead of the last release** (`0.3.<commits>` while releases are
  0.2.x). A flake input pinned to `0.1.*` stops following `main`:
  use `https://flakehub.com/f/scoot-sh/scoot/*.tar.gz`.

### The built-in cursors are Mocu (behavior change)

- **Where no cursor theme is installed, scoot now draws
  [Mocu](https://github.com/sevmeyer/mocu-xcursor)** (Severin Meyer's
  CC0 cursor theme, built in with its license and credited in `NOTICE`)
  instead of its own plain arrow and handful of shapes. Every CSS cursor
  name gets Mocu's cursor of that name (`move` draws Mocu's `grabbing`
  and `all-resize` its `all-scroll`, as Mocu aliases them), rasterised by
  scoot at each output's pixel size and fitted to the pixel grid so the
  16px default stays crisp. `appearance.cursor_color` is Mocu's fill
  (default `#fcfcfc`, Mocu's white; `"#111111"` is its black theme) and
  the outline follows Mocu's pairing, `#222222` or `#f9f9f9`, instead of
  always black.
  See [Appearance](site/src/content/docs/scoot/appearance.md#the-built-in-cursors).
- **Breaking, for configs written against the unreleased cursor branch
  only:** `appearance.cursor_accent` is gone (no release ever had it).
  `[appearance]` rejects unknown keys, so a config that still sets it
  falls back to defaults with an error in the log; delete the line.

### the desktop profile's cursor theme is Mocu (behavior change)

- **The desktop profile now installs
  [Mocu](https://github.com/sevmeyer/mocu-xcursor) as its cursor theme**
  (`Mocu`, white at its native 24 px, with `Mocu-Black` beside it in the
  same package) instead of Vanilla-DMZ. It is built from the same vendored
  SVGs scoot draws as its built-in fallback cursors (see
  `nix/mocu-cursor-theme.nix`), so the compositor, GTK, Qt, XWayland and
  greeter cursors all agree — and the fallback, when it shows, is the same
  family. The busy cursors are static first frames in both (Mocu's
  animation frames are not vendored).
- **Breaking, for desktop-profile users:** the default cursor changes
  shape. To keep another theme, point `desktop.theme.cursor.package` at it
  and name it in `settings.appearance.cursor_theme`.
  See [App theme](site/src/content/docs/desktop/index.md#app-theme).

### sharp cursors on high-DPI outputs (behavior change)

- **The built-in cursor now rasterises per output scale instead of
  stretching one bitmap.** `appearance.cursor_size` is the logical size
  (default 16, unchanged on screen); the bitmap is drawn at
  `round(cursor_size × output scale)` physical pixels, so a 2x output
  shows native 32px art with a matching hotspot rather than a
  bilinear-stretched 16px image. Real cursor themes contribute the image
  nearest the physical size. One bitmap set per output scale is kept
  (bounded, built on output add/scale change and reload, never per
  frame); mixed-DPI sessions draw each output's own set. A theme image
  padded beyond its nominal size draws at that nominal size, like
  everything else.

### Renderer names are `cpu` / `gpu` / `auto` (breaking)

- **`--renderer` now takes `cpu`, `gpu` or `auto` — the old `pixman`
  and `gles` spellings are rejected.** The same three names work in
  `SCOOT_RENDERER` (new: beats the config file when `--renderer` is
  absent) and `[renderer] backend`. `cpu` is the pixman renderer and the
  default; `gpu` is the GLES renderer (scanout on `--tty`); `auto`
  picks the GPU renderer on real hardware and the CPU renderer
  everywhere else (headless, nested, VMs, GPU-less boxes) and never
  fails startup. Every session logs one `renderer chosen` line saying
  what was decided and why. Migration: replace `pixman` with `cpu`
  and `gles` with `gpu` in flags, environment and config files; use
  `auto` where you used to pick per machine. See [Backends and
  rendering](site/src/content/docs/scoot/backends.md#which-renderer-draws-the-frames).

### Per-output position and live mode changes (behavior change)

- **Monitors can be arranged with `position = [x, y]` in `[[outputs]]`**,
  in logical pixels — `[-1920, 0]` puts a 1080p monitor left of the
  primary, `[0, -1080]` stacks one above it. Outputs without a `position`
  pack left to right past the placed ones, so the primary stays at the
  origin. Overlaps and gaps are allowed; a replugged monitor lands back on
  its entry. Positions apply on reload, reported as
  `outputs.<name>.position`.
- **A changed `[[outputs]]` `mode` now applies on reload instead of
  refusing pending a restart.** Under `--headless` the output resizes;
  under `--tty` the connector re-modesets through the hotplug path (an
  output that is off comes back off). A mode no connector offers keeps the
  running size, and the reload reply says so
  (`outputs.DP-1.mode (could not switch to 1920x1080; kept 1600x900)`).
  See [Outputs](site/src/content/docs/scoot/outputs.md).
### `--tty` names the DRM-master loser after a VT switch (bug fix)

- **Switching back to a `--tty` session no longer fails silently.**
  The seat daemon sometimes loses the DRM-master re-acquire race with
  the previous VT's owner (a login greeter holding master through
  logind) and hands the session a master-less device; scoot now probes
  master itself with one explicit `SET_MASTER` (which recovers root-run
  sessions outright) and logs precisely what holds it -- a session, or
  a vacancy only the seat daemon can fill. When master genuinely
  cannot be had, the session stays alive -- keyboard and `scoot msg`
  keep answering -- and `scoot msg outputs` reports `live: false` on
  every output until a later switch back succeeds (screenshots go stale
  while the display is dead, so check `live` before trusting pixels). See [VT
  switching](site/src/content/docs/scoot/backends.md#hotplug-vt-switching-captures).

### `--tty` reconnects the seat after a lost VT-switch master race (bug fix)

- **An unprivileged `--tty` session whose switch back lost the
  seat daemon's master race gets its display back on the spot.**
  On the vacant diagnosis (master held by nobody, only the seat daemon
  able to re-acquire it), each switch back now tries one fresh seat
  client -- a new connection whose open is first-to-open, so the seat
  daemon takes master while handing the fd over -- then rebuilds the
  display on it, re-initialises input, and proves master with a
  synchronous modeset before the outputs report `live: true` again.
  Anything short of a working device falls back to the stayed-alive
  session (`live: false`, keyboard and `scoot msg` answering) with the
  next switch back retrying as before. Both the CPU and the GPU tiers
  rebuild this way -- on the GPU tier each fresh renderer joins its
  output's existing render backend, and a fresh device that comes up on
  the other tier restores the old one instead of mixing tiers.
  Genuinely-held master keeps today's path. See [VT
  switching](site/src/content/docs/scoot/backends.md#hotplug-vt-switching-captures).

### Animated images read as stills, with memory caps (`scootbg`)

- **GIF images now show, and an animated GIF, APNG or animated WebP
  shows its first frame.** Animation checks are on unless
  `--no-animate` is passed: at most 64 frames and 64 MiB of frames,
  past which the `set` is refused (every output keeps what it showed)
  and `--no-animate` shows the first frame as a still instead. Playing
  frame by frame is a follow-up. A `--no-animate` still is live-only:
  after a restart the caps are checked again, so an over-cap animation
  is refused then. Slideshows step through animated files showing each
  first frame (checked per step); `--no-animate` with `--every` is
  refused. A workspace-mapped animated image shows its first frame the
  same way (caps checked at set); `--no-animate` beside `--workspace`
  stills it, and a slideshow cannot be mapped per workspace. With a new daemon and an old client, an over-cap animation
  that used to show its first frame is now refused (upgrade for
  `--no-animate`). See [Images and
  color](site/src/content/docs/scootbg/images.md).


### Ginger-night, the new default desktop look (behavior change)

- **A desktop profile with no `look` choice now renders the new
  `ginger-night` look** (the cat-peeking image: ginger text-glyph art on
  near-black, ginger ring `#FF9A30` on `#0E0E0E`, cream text at 16.2:1).
  Previously the default was `null` (nothing themed). Every piece the
  profile owns follows for a default user: the compositor ring and
  background, the bar colors, the session wallpaper (`fit` on the look's
  black, so the cat at the right edge is never cropped), the greeter
  backdrop and dark setting, the lock screen, mako, the fuzzel pickers,
  the OSD, foot/starship/Helix/btop configs, GTK/Qt and dark mode, the
  cursor and the fonts. To keep the old unthemed desktop, set
  `look = null` explicitly. An explicit older look (e.g.
  `look = "music-desk"`) still resolves to itself.
- **New `ginger-night` example** in `docs/examples/ginger-night/`
  (compositor, bar, foot, starship, Helix, btop, lazygit, ReGreet CSS and
  the wallpaper, a byte-identical copy of the maintainer's own
  `docs/assets/CatPeeking.png`, MIT like the repo). See [Theming](site/src/content/docs/scoot/theming.md).

### 2026-10-08 — a runaway X app's menus no longer take down every X window

- **One X client mapping menus far past its 128-window limit no longer
  spends the XWayland server to its budget.** The first 64 refused menus
  are still merely refused (never drawn); past that scoot kills the
  runaway client's X connection, so its windows go with it and it maps no
  more, while every other X client stays served. See [Protocols](site/src/content/docs/scoot/protocols.md#per-client-limits-on-what-scoot-keeps).

### Input-method engine slot for the desktop profile (opt-in)

- **`programs.scoot.desktop.inputMethod.enable` runs fcitx5 as a
  `scoot-input-method.service` user unit in `scoot-session.target`**
  (opt-in, never with the profile: most sessions type no CJK).
  fcitx5 is the only maintained engine speaking the compositor's
  `input-method-v2` (measured against ibus, kime and uim at the
  pinned rev); the default package is plain fcitx5 (keyboard
  layouts, compose, XIM for XWayland) with CJK engines beside it
  through `inputMethod.addons` (e.g. `qt6Packages.fcitx5-chinese-addons`
  for pinyin). Toolkit variables land only where a toolkit still
  needs them (`XMODIFIERS` for XWayland, `QT_IM_MODULE`/`QT_IM_MODULES`
  for Qt; `GTK_IM_MODULE` stays unset so GTK3/4 keep their native
  text-input path), and the candidate window follows the look through
  a generated `scoot-look` theme (`theme.targets.inputMethod.enable =
  false` keeps fcitx5's own style). Proven live against headless
  scoot (the engine binds `zwp_input_method_manager_v2`); compose a
  CJK string by hand once per the steps in [Input
  method](site/src/content/docs/desktop/index.md#input-method).


### 2026-10-07 — opt-in keybindings for virtual keyboards

- **Virtual keyboards can now run compositor keybindings when you ask:
  `[virtual_input] binds = true`** (default `false`, restart-only like
  `[virtual_input] enabled`). A webtop or try-scoot session the remote
  user owns is drivable over VNC at last: remote chords match by
  translated seat keysym, fire once (never repeat), and never fire while
  locked. Needs `enabled = true` to matter. Keep it off when a person
  sits at the machine — with it on, a client that can bind the virtual
  keyboard can also spawn programs through binds (the same trust boundary
  as `enabled`). See [Remote desktop](site/src/content/docs/scoot/remote-desktop.md).

### 2026-10-07 — a dead seat daemon shuts the session down instead of panicking

- **Killing seatd under a running `--tty` session (or a logind restart)
  no longer panics the compositor.** The seat connection is gone and
  cannot reconnect, so the session stops cleanly: the log names the loss
  (`Lost the seat connection`) and the process exits 1 with the same
  message. Restart the seat, then the session (or let your supervisor do
  both). See [Backends](site/src/content/docs/scoot/backends.md#hotplug-vt-switching-captures).

### 2026-10-06 — display profiles, live per-output scale, and an output-added event (IPC protocol 10, breaking)

- **Display profiles in the NixOS/home-manager desktop profile.**
  `programs.scoot.desktop.displays.profiles` matches the exact set of
  connected monitors and sets each one's scale and power: dock and the
  external panel comes up at its own scale, with the laptop panel off if
  the profile says so; undock and that panel comes back on. Profiles set
  scale and power only (no positions or modes); modes stay in
  `settings.outputs`. The watcher never writes your config file. See
  [Displays](site/src/content/docs/desktop/index.md#displays).
- **`scoot msg output-scale ID|NAME SCALE|reset`** sets one output's scale
  live (0.5–4, the same range as the config file), or `reset` goes back to
  the config's scale. It is runtime state: **a successful `scoot msg
  reload` or a restart goes back to the config's scales**, and the reload
  reply lists each live scale it dropped that differed from the file, as
  `outputs.<name>.scale` in `applied`.
  With display profiles on, run `scoot-displays apply` after a reload.
- **Breaking: the IPC protocol is now 10.** `scoot msg subscribe` (the
  `output` kind) sends a new `output_added` event on every monitor add, on
  every backend, before any `output_restored` for it. A client written for
  protocol 9 that subscribes to `output` sees a message type it does not
  know, and an older `scoot msg subscribe` exits on the first one. Update
  anything that reads the event stream to accept `output_added`.

### 2026-10-06 — a visible pointer no longer keeps a fullscreen video composited on Apple Silicon

- **On a display with no cursor plane but a free overlay plane (Apple
  Silicon's DCP), scoot's pointer now rides the overlay** under the GPU
  scanout tier (`--tty --renderer gles`, `gpu-scanout` build). A
  fullscreen video under a visible, still pointer is scanned out directly
  again, and moving the pointer over the desktop no longer redraws
  anything. On an M2 that is 13–15 jiffies of compositor CPU per 10 s
  against 22–33 for fullscreen mpv, and 11 against 17–19 for pointer
  motion over a desktop. Nothing to configure. `cursor_hide_after_ms`
  still helps where the pointer cannot ride a plane: a screen edge, or a
  client's own shared-memory cursor image.

### 2026-10-06 — a gamma client disconnecting no longer crashes `--tty`

- **Killing or disconnecting a gamma client (for example `wlsunset` exiting
  or being restarted) no longer panics the compositor.** Restoring the
  default linear ramp sliced a single ramp as three and indexed out of
  range, taking every client's unsaved state with it. The disconnect now
  restores the default over that output only and the session keeps running.

### 2026-10-06 — the `homeManagerModules` flake output is gone (breaking)

- **Import `scoot.homeModules.scoot`, not `scoot.homeManagerModules.scoot`.**
  The legacy output was removed clean, with no alias: evaluating
  `scoot.homeManagerModules` now fails. One line to fix
  (`homeManagerModules` → `homeModules` in the importing flake's
  `modules` list); nothing else changes.

### 2026-10-06 — a nested session stops loud instead of wedging on a silent host

- **Starting `--nested` against a host that never answers stops cleanly.**
  If the host accepts the connection but does not answer the startup
  handshake within 10 seconds per step (20 at most in a `gpu-scanout`
  build) (a restart that came back listening without
  dispatching), the log says `could not reach the host compositor during
  startup` and the process exits 1, instead of waiting forever with no
  `scoot is up` and no control socket. A supervisor retries the start;
  unsaved client state does not survive a restart, as with any compositor
  exit. There is no new knob: ten seconds is ~170x a healthy startup.
- **Losing the host mid-session now logs once**, not twice per death.

### 2026-10-06 — a nested session names its dead host instead of dying on calloop jargon

- **Losing the host compositor stops `--nested` cleanly.** If the host
  connection breaks (the host exits or restarts), the log says
  `lost the connection to the host compositor` with the cause, and the
  process exits 1 with the same message, instead of failing the event
  loop on `other error during loop operation` and leaving a stale
  `scoot.sock` that answers `Connection refused`. A supervisor
  restarts the session once the host is back; unsaved client state
  does not survive the restart, as with any compositor exit.

### 2026-10-03 — `Super+comma` / `Super+period` step across every monitor, wrapping

- **The output binds are relative now**: `Super+comma` focuses the output
  left of the focused one and `Super+period` the one right of it, wrapping
  around (left of the leftmost is the rightmost); `Super+Shift+comma` /
  `Super+Shift+period` carry the focused window there and follow it. The
  ring is geometry order (x, then y), so a third, fourth, … monitor is
  reachable with no hand-written binds. With one output the keys do
  nothing; with two, either goes to the other. New actions
  (`focus-output-left`, `focus-output-right`,
  `move-window-to-output-left`, `move-window-to-output-right`; wire tags
  `focus_output_direction` / `move_window_to_output_direction`, no
  protocol bump).
- **Behavior change on two monitors**: `Super+comma` used to mean "go to
  screen 0" and `Super+period` "go to screen 1" (`focus-output-index 0` /
  `1`); now they step left / right, so from the left monitor `Super+comma`
  lands on the right one. The old behavior is one bind away
  (`"super+comma" = "focus-output-index 0"` in `[binds]` overrides the
  default). The `-index N` and id actions stay for fixed screens
  ([docs/configuration.md](docs/configuration.md#moving-across-outputs)).

### 2026-09-29 — a scale and a mode per monitor

- **`[[outputs]]`** in the config file gives one monitor its own scale and
  mode, by the connector name `scootctl outputs` lists: a HiDPI laptop panel
  at 2 beside an ordinary monitor at 1, or a monitor held at 1280x720. An
  entry overrides `[output] scale` and `--mode` (`--width`/`--height` under
  `--headless`) for its own output only; a file without entries behaves as
  before. Windows are told the scale of the monitor they are on, and re-told
  when they move. `scootctl reload` re-applies scales live; a changed `mode`
  takes a restart and the reload says so
  ([docs/configuration.md](docs/configuration.md#outputs)).

### 2026-09-29 — scootbar installs from Nix

- **`nix run github:scoot-sh/scoot#scootbar-demo`** shows the bar with a
  clock on any Linux box with Nix, fonts or not: it is scootbar with DejaVu
  Sans as its default `--font`. **`packages.<system>.scootbar`** (and
  `pkgs.scootbar` through the overlay) is the bar alone, with no font in
  its closure, so it needs `--font` where none of the usual font files
  exists, as on most NixOS systems. Its modules are Cargo features,
  chosen with `.override` ([docs/nix.md](docs/nix.md#the-status-bar-scootbar)).
  Linux only.

### 2026-09-29 — scootbar shows a clock

- **`scootbar daemon` now shows the time**, centered on the bar by
  default, as `3:07 pm`; `--clock-format '%H:%M'` makes it `15:07`, and the
  format takes a small `strftime` subset (names in English, no locale). It
  follows `$TZ` or `/etc/localtime`, a zone change within the minute,
  and clock steps and resumes from suspend at once. Its timer fires once a
  minute (once a second with seconds shown); with the compositor's release
  of each frame, the bar idles at 2 wakeups a minute.
- **It needs a font now**: `--font PATH` (a `.ttf` or `.otf`), or the first
  of a few well-known files (DejaVu Sans, Noto Sans) it finds; with none
  it refuses to start and says how to give one. `--font-size`,
  `--foreground`, `--padding`, `--spacing`, and `--left`, `--center` and
  `--right` for where modules go are new too; `--center ''` gives the old
  solid bar, which needs no font
  ([docs/scootbar/cli.md](docs/scootbar/cli.md)).

### 2026-09-29 — scootbar's first step: a bar on every output

- **`scootbar daemon`** puts a solid bar along the top (or `--edge
  bottom`) of every output, on scoot or another compositor with
  `wlr-layer-shell` (checked on sway), reserving its space so windows are arranged beside
  it, and follows outputs as they are plugged in and out. Height, margins
  and color are flags (`--height`, `--margin`, `--background`); there is
  no config file and no clock yet. It draws at each output's real pixels
  at fractional scales and wakes zero times a minute when idle
  ([docs/scootbar/cli.md](docs/scootbar/cli.md)).

### 2026-09-28 — scootbg says why a wallpaper could not be drawn

- **`scootbg query` gives the reason a draw failed**: each output's new
  `draw_error` is what the daemon's stderr says (`"no such file"`, `"shared
  memory: Cannot allocate memory (os error 12)"`), or `null` while
  `draw_failed` is `false`. A `set` that could not be drawn says to look
  there ([docs/scootbg/cli.md](docs/scootbg/cli.md#query)).
- **An image with a side longer than 65536 pixels no longer ends
  scootbg** when set with `--mode fit` or `stretch` (a 20,000,000×1 PNG
  of 20 KB did, inside the scaler): the `set` fails with a message
  naming the modes that show it (`center`, `tile`, and usually `fill`).
  This is also a change for images with a side from 65,537 to about 16.7
  million pixels, such as a 100,000×1,000 panorama: they drew in `fit`
  and `stretch` before, and are now refused there.

### 2026-09-28 — X apps are sharp on HiDPI screens

- **At `[output] scale = 2`, X apps (with `--xwayland`) are drawn at the
  screen's own resolution instead of blown up from scale 1.** Toolkits
  are told the scale over XSETTINGS: GTK apps draw at the right size
  (measured); Qt 6 and Java document reading those settings but are not
  measured yet, and Qt 5 gets scaled fonts only unless the app turns on
  its own high-DPI scaling. A fractional scale (1.5) draws X apps at 2 and
  scales that down, so they are sharp there too, at 4x the buffer memory
  of drawing them at 1. Changing the scale with `scoot msg reload` re-tells them
  live (GTK apps redraw at the new size on the spot).
- **An X app that reads no toolkit setting draws half-size at scale 2**
  (bare Xlib apps such as `xterm` with its default bitmap font or
  `xclock`, Wine, Steam's own UI): sharp but small. An app that reads only
  the `Xft.dpi` X resource needs `xrdb -merge` with `Xft.dpi: 192`.
- Clicks (`scoot msg pointer click` included), drags into and out of X
  apps, X menus and dialogs that place themselves all land where they are
  drawn at any scale. At the default scale 1 nothing changes
  ([docs/protocols.md](docs/protocols.md#x-windows-in-the-layout)).
- **A very wide multi-monitor layout draws X apps at a lower scale rather
  than out of X's reach.** X coordinates stop at 32767 pixels, so when
  the whole layout at `ceil(scale)` would be wider or taller than that
  (eight 4K screens at 1.25), X apps draw at the largest scale that fits
  -- 1 at worst -- and the log says so at info. It follows monitors
  being plugged in, unplugged or changing mode, and reloads.

### 2026-09-28 — X apps' own titlebars drag

- **Dragging an X app's own titlebar moves the window** when it floats (a
  dialog, or anything `[[window_rule]]` floats): GTK apps over X, Chromium
  and Electron ask the compositor to move or resize them with
  `_NET_WM_MOVERESIZE`, and scoot now does, exactly as it does for a
  Wayland app's titlebar. A border drag resizes; the X app is told its new
  size when you let go. A tiled X window's titlebar drag does nothing
  special, like a Wayland one's.
- Only while you hold a button on that app's own window: an X app cannot
  start a drag with no button held, from a press on a Wayland window or on
  another X app's window, or under the lock. Keyboard moves from a window
  menu are not supported, and an X app cannot cancel a drag early; letting
  go of the button always ends it
  ([docs/protocols.md](docs/protocols.md#xwayland-opt-in)).

### 2026-09-27 — X apps from Nix: `scoot-xwayland`

- **`nix build .#scoot-xwayland`** (and `.#scoot-gpu-xwayland` for the GPU
  tier) builds scoot with XWayland support and puts nixpkgs' `Xwayland` on
  its `PATH`, so `--xwayland` (or `[xwayland] enabled`) runs X11 apps from
  a `--tty` login or the NixOS module's session entry with nothing else
  installed. Set `programs.scoot.package` to it in the NixOS or
  home-manager module. An `Xwayland` already on your `PATH` still wins. The
  default `scoot` package is unchanged: no XWayland, no X server in its
  closure ([docs/nix.md](docs/nix.md#xwayland-from-the-flake)).
- **A missing `Xwayland` now says which file was missing.** The startup
  line read "could not be started ... No such file or directory"; it now
  says `` `Xwayland` must be on PATH `` and logs the `PATH` it searched.
  The session still starts, Wayland-only, as before.
- Screenshots (`scoot msg screenshot`) and screen capture (`grim`) show X
  windows and X menus on the output they are on, and nothing of them under
  the lock. That was already so; it is now tested.

### 2026-09-27 — X apps drawing with the GPU no longer all close together at ~64 windows

- **With `--xwayland` on the `--tty` GPU tier, about 64 X windows drawing
  with the GPU at the same moment no longer disconnect the X server.**
  scoot holds a commit whose GPU work has not finished until it has, and
  allowed any one Wayland client 64 such commits. The X server is one
  client for every X window, and it holds about one per X window drawing
  with the GPU. So 64 of them busy at once disconnected the X server and
  closed every X app's windows. The X server's limit now scales with its
  fd limit: 512 on the usual 65536 fd table, 64 where the hard fd limit is
  1024. This comes from reading the XWayland source. It has not been
  measured on a GPU.

### 2026-09-27 — X apps no longer all close together at ~256 X windows

- **With `--xwayland`, the X server is no longer disconnected once about
  256 X windows are mapped.** That count covers menus, tooltips and
  ordinary windows across every X app together. scoot held the X server,
  which is one Wayland client for every X window, to the fd and buffer
  limits meant for a single app (512). Each X window costs it 2 of each,
  so the 257th window killed the server, and every X app's windows closed
  at once. The server now gets its own limit: a sixteenth of scoot's fd
  table, 4096 on the usual 65536 table (about 2048 X windows; about 1024
  on the `--tty` GPU tier with explicit sync, where each X window drawing
  with the GPU holds about 4 fds). A machine whose hard fd limit is 1024
  keeps 512. Past that limit the X server is
  still disconnected, and the log says why ([protocols.md](docs/protocols.md#per-client-limits-on-what-scoot-keeps)).

### 2026-09-27 — a click just after crossing between two X windows lands

- **With `--xwayland`, a click right after the pointer moves from one X
  window onto another now reaches the window clicked.** Before, the X
  pointer ended up off that window (by as far again as the move went)
  until the next motion, so the press went to another window or to none:
  every `scoot msg pointer click` onto the other of two X apps was lost
  (0/40 live, two `xev` windows), and so was a `pointer move` followed by
  a `pointer button`. With a mouse the next motion corrected it within a
  few milliseconds, so a click there was off by at most one motion event.

### 2026-09-27 — a quick drag between two windows of one X app lands

- **With `--xwayland`, a quick drag between two windows of the same X app
  now lands too** -- text between two `mousepad` windows, a file between
  two windows of one file manager. Most GTK apps run every window in one
  process, and the fix for quick drags between different X apps left
  that case out (GTK `mousepad`: 0/5 landed).

### 2026-09-27 — another X client cannot race an app scoot launched to focus

- **With `--xwayland`, the startup id scoot hands an X app it launched
  now works only for that app's own process while it runs** (or a process
  it starts, so wrapper scripts still work). Before, any X client could
  read the id off the app's first window, copy it onto a window of its
  own, map first and take focus from the window you were typing into.
  Once the process scoot started has exited -- a single-instance app
  handing a second launch to its running instance, an app forking into
  the background (`gvim` without `-f`, by its documentation) -- the
  startup id works for any X window that asks for focus naming it, once,
  as it always did, and the app's window that asked while that process
  was still running takes focus when it exits -- if it asked less than a
  second before and you have not moved focus since. Those launches can
  still be raced by an X client that copies the id and asks first; one
  that only copies it onto a window no longer wins anything. An X app a *Wayland launcher* started keeps the old behavior
  too -- scoot cannot tell which process the launcher started -- see
  [protocols.md](docs/protocols.md#focus-x-windows-ask-scoot-decides).

### 2026-09-27 — a `[wallpaper]` section in the config sets the wallpaper

- **`[wallpaper]` in `config.toml` is all it takes.** Name an `image` (PNG,
  JPEG, WebP; `~/` and relative paths work) or a `color`, per output if you
  like (`[wallpaper.output."DP-2"]`), and scoot starts scootbg, the
  wallpaper daemon, with it; `scootctl reload` re-applies it, and removing
  the section clears it. A `scootbg set` made afterwards keeps showing
  across restarts and reloads until you next change the section. See
  [configuration.md](docs/configuration.md#wallpaper).
- **scootbg is a separate package** and has to be installed; the NixOS and
  home-manager modules do that for you. Without it the session starts as
  usual, with a warning in the log saying how to install it.
- **A mistake inside `[wallpaper]`** (a misspelled key, a number where a
  string belongs) costs only the wallpaper: the rest of your config still
  applies, and the log names the problem. Elsewhere in the file an unknown
  key still means the whole file is ignored.
- **Each backend keeps its own saved wallpaper:** `scoot` under `--tty`,
  `scoot-nested` under `--nested`, `scoot-headless` under `--headless`, so
  a `scootbg set` in a headless session (an agent's, say) never becomes
  what your real login restores.
- **NixOS:** `programs.scoot.enable` now also installs scootbg
  (`programs.scoot.wallpaper.enable`, on by default when the flake's
  module or overlay provides the package; set it to `false` to opt out).
  If you import the module file directly without the overlay, nothing
  changes: it stays off until you set `programs.scoot.wallpaper.package`
  (setting `wallpaper.enable = true` with no package fails evaluation,
  naming the option).
- **Nix:** a new overlay, `overlays.default`, provides `pkgs.scoot`,
  `pkgs.scootctl` and (on Linux) `pkgs.scootbg`.

### 2026-09-27 — a quick drag from one X app onto another lands

- **With `--xwayland`, a quick drag straight from one X app onto another
  now lands**, released on the first motion that reaches it. Before, a
  GTK or Qt drag that got to the other X window in one motion dropped
  nothing, and one that crossed from one X window onto another failed now
  and then (GTK `mousepad` over X: 0/20 and 18/20 landed; both 20/20
  now). A release sent together with that motion, with no pause (an agent
  pipelining `pointer move` and the release), still drops nothing in GTK
  apps: GTK decides it on the window the pointer was over before the
  move. Let the move settle first.

### 2026-09-27 — drag-and-drop with X apps works in every direction

- **With `--xwayland`, drag-and-drop works in every direction**: from a
  Wayland app onto an X window, from one X app onto another, and within
  one X app (moving selected text in an X editor), as well as from an X
  app into a Wayland one as before. Until now drops onto X windows did
  nothing. The X window has to take drops, as toolkit text fields and
  file views do.

### 2026-09-27 — "color" throughout

- **The project now spells it "color" everywhere** (code, docs, script
  output). Nothing scoot itself prints, and no config key, IPC field or
  CLI flag, changed — those were already "color". The only visible
  wording changes are in the helper scripts: `scripts/smoke-test.sh`'s
  `skipped: $LOG is not a regular file, so color may legitimately be on`
  and a hint line in `scripts/asahi-test4.sh`.

### 2026-09-27 — scootbg shows solid colors (early)

- **`scootbg set '#rrggbb'` puts a color on every output**, including
  monitors plugged in later; `--output NAME` sets one output (the name
  `scootbg query` shows), and that choice follows the monitor across
  unplugging it. **`scootbg clear`** (with or without `--output`) goes back
  to the compositor's own background. Quote the color: the shell reads `#`
  as a comment.
- **`set` and `clear` return once the change is on screen**, so a
  screenshot taken straight after shows it. They print nothing on success
  and exit 1 for an unknown output name (changing nothing) and 2 for a
  malformed color. Only `#rrggbb` is accepted for now; a file path is
  refused with "images come in a later version".
- **`scootbg query` now says what each output shows**:
  `"shows":{"color":"#rrggbb"}`, or `null`.
- On scoot, sway and most compositors a color uses no shared memory (a
  single-pixel buffer); a static color costs no CPU and no wakeups.
- Choices are not remembered across a daemon restart yet.

### 2026-09-27 — scootbg tracks outputs and places a surface on each (early)

- **`scootbg daemon` now puts one background-layer surface on every
  output**, following monitors as they are plugged in and out; with no
  outputs it waits. It still draws nothing, so nothing changes on
  screen yet.
- **`scootbg query` lists the outputs**: name, description, mode, scale,
  transform, logical size and the surface's state, one JSON line (see the
  README's scootbg section). It used to answer an empty list.
- **The daemon no longer exits when it cannot accept clients** (out of
  file descriptors, say): it keeps its surfaces, prints one line, and
  retries every second.

### 2026-09-26 — scootbg, the wallpaper daemon, exists (early)

- **A new binary and package, `scootbg`** (`nix build .#scootbg`, Linux).
  `scootbg daemon` connects to any compositor with `wlr-layer-shell` and
  serves a control socket; `scootbg query`, `version` and `kill` talk to
  it. **It draws no wallpaper yet.** Do not add a `[wallpaper]` section to
  scoot's config: scoot does not accept one yet. See the README's scootbg
  section.

### 2026-09-26 — one app can no longer freeze the desktop with menus (PR #253)

- **An app that opens popups without bound is disconnected at 128 live
  `xdg_popup`s.** Until now, thousands of menus open side by side stalled
  the compositor for seconds (about 0.7 s for 2000, over 7 s for 5000 in
  release on the dev machine), freezing every other app with it. The 129th
  popup now disconnects its client with `wl_display.error` `no_memory`
  ("at most 128 live xdg_popups per client"); closing its popups frees the
  count, and one app at its bound never stops another from opening menus.
  Real apps open a handful. Nothing to configure.

### 2026-09-25 — `scootctl` stays reachable while file-descriptor pressure sheds new apps (PR #252)

- **While scoot is under file-descriptor pressure, `scootctl` keeps
  working.** Until now, pressure that made scoot turn new apps away turned
  `scootctl` away with them (the 2026-09-25 file-descriptor entries below
  still say so): enough idle connections holding descriptors where scoot
  cannot see them could keep it there. `scootctl` connections are now
  admitted until fewer than 16 descriptors stand free, while new apps are
  still shed below 128; only a literally full table still leaves a
  `scootctl` dial with nothing (an EOF, not a refusal). Nothing to
  configure.

### 2026-09-25 — copy, paste and drag between X and Wayland apps (PR #246)

- **Copy and paste crosses between X11 and Wayland apps**, both ways, for
  the clipboard and the middle-click primary selection (`xclip`/`xsel` and
  `wl-copy`/`wl-paste` see each other; large selections stream in chunks).
  Clipboard managers see what X apps copy. An X app can read or set the
  selection only while an X window has the keyboard, and never while the
  screen is locked: while you work in a Wayland window, X apps cannot read
  your clipboard or put a new selection on it (`xclip -o` there fails with
  `target STRING not available`). Something an X app copies while a Wayland
  window is focused stays with the X apps. A paste of something you copied
  *in an X app* is harder for another X app to tamper with than before, but
  X11 cannot rule it out -- see
  [protocols.md](docs/protocols.md#clipboard-drag-and-drop-and-input-methods).
  Very many pastes at once are refused (read as empty), not queued.
- **Drag from an X app into a Wayland app** (text measured; files
  untested). A button press you make on a *Wayland* window can no longer
  be turned into a drag by an X app -- before this, any X app could take it
  over. A press on an X window is still open to that (X11 cannot tell who
  started a drag). **Drags that start from touch in an X app are now
  refused**, as touch drags from Wayland apps already were. Dropping *onto*
  an X window still does not work (from a Wayland app, from another X app,
  or within the same X app): the drop does nothing, and nothing is lost.
- **X input methods (XIM) are not supported**; a Wayland input method's
  keyboard grab still takes the keys from an X window, as from any window.

### 2026-09-25 — X11 applications (opt-in XWayland)

- **X11 apps run** with `--xwayland` (or `[xwayland] enabled`) in a build
  with the `xwayland` feature and `Xwayland` on `PATH`. Their windows tile
  like any other, dialogs and transients float centred on their parent,
  fullscreen works (the app's own button, `Super+f`, a taskbar), menus and
  tooltips appear where the app puts them, and every window gets the focus
  ring and rounded corners. They show up in `scootctl windows` and in
  taskbars under their `WM_CLASS` class (`XTerm`, `Gimp`), which is also
  what a `[[window_rule]]` `match_app_id` matches.
- **X apps do not steal focus.** A new X window takes focus only when no
  window has it, when it belongs to the X app you are using (any window of
  the same process), or when scoot itself started the app (a keybinding, `scootctl
  action spawn`, autostart) moments ago; otherwise it opens without focus
  and a click, a keybinding or a taskbar focuses it. An X app asking to be
  activated (`_NET_ACTIVE_WINDOW`, `xdotool windowactivate`) gets the same
  answer.
- **Trust:** running an X app extends full trust to it -- X11 apps can read
  each other's keystrokes and windows by design, and an X app's menus and
  pop-ups can cover anything on screen, Wayland apps included. (Copy,
  paste and drag between X and Wayland apps came later the same day --
  see above.)

### 2026-09-25 — move and resize floating windows

- **Drag floating windows.** Hold Super and drag with the left button to
  move a floating window, or with the right button to resize it from the
  nearest edge or corner. A dialog's own titlebar and borders work too
  (GTK headerbars, client-side decorations). Windows stay where you put
  them, inside the screen's usable area, and a resize respects the window's
  own minimum and maximum size wherever the screen has room for them (it
  never grows a window past the usable area, even to reach its minimum). Dropping one over another output moves it
  there. Under `--nested`, where the host often keeps Super, set
  `[floating] modifier = "alt"` (or `ctrl`, `shift`). Tiled windows are not
  dragged: a titlebar drag or Super+drag on one does nothing special.
- **For agents:** `scootctl action move-floating ID X Y` and
  `resize-floating ID WIDTH HEIGHT` (clamped; `windows` reports where the
  window went).
- **A window's dialogs stay on top of it.** Clicking a floating app (or a
  fullscreen game) no longer hides the dialog it opened underneath it.

### 2026-09-25 — dialogs and chosen apps float above the scrolling strip

- **Dialogs float.** A confirmation dialog, file picker, About box or
  settings window now opens centred above the strip (on the window it
  belongs to, when that is on screen) instead of taking a column and
  scrolling everything sideways. scoot floats a window automatically when
  its toolkit marks it a dialog (`xdg-dialog-v1`, which GTK 4 uses), when it
  names a parent window (GTK 3 dialogs), or when it cannot be resized. The
  strip underneath is left exactly as it was. Turn the automatic part off
  with `[floating] auto = false`.
- **Window rules.** `[[window_rule]]` tables float (`float = true`) or keep
  tiled (`float = false`) windows by app id or title, with glob matching and
  an optional starting `size`; `scootctl reload` applies them to windows
  opened after it. See [configuration.md](docs/configuration.md#window_rule).
- **New keys and actions.** `Super+Shift+Space` (`toggle-floating`) floats
  the focused window or puts it back as a column; `Super+Space`
  (`toggle-floating-focus`) moves focus between floating windows and the
  strip; `scootctl action set-floating ID on|off` sets one window by id.
  `scootctl windows` reports `floating` for each window. If you had bound
  either key yourself, your binding still wins.
- Floating windows are placed by scoot (centred, kept on screen); moving and
  resizing them with the pointer, including a dialog's own titlebar drag, is
  not there yet.

### 2026-09-25 — scoot raises its file-descriptor limit, and an app can no longer make it hold hundreds of descriptors by attaching them to ordinary requests

- **A misbehaving app can no longer make scoot hold hundreds of file
  descriptors by attaching them to ordinary requests.** An app could send
  file descriptors along with requests that never use one, and scoot kept
  every one of them for as long as the app stayed connected. A single idle
  app could take scoot from 18 to 999, and scoot then turned away every
  new app and `scootctl`. scoot now disconnects an app that leaves more
  than 1024 unused: the default limit of libwayland, the library GNOME,
  KDE, sway and weston are built on, so apps those serve are served here,
  including apps that queued many requests while scoot was busy.
- **scoot raises its own file-descriptor limit at startup** (to the
  system's hard limit, capped at 65536, which also lowers a larger one) and
  logs it; **programs scoot starts
  get the normal limit back**, so older programs that use `select()` keep
  working. With the higher limit, one app can no longer come near the point
  where scoot turns new apps and `scootctl` away. On a machine or container
  whose hard limit is 1024, nothing is raised, the startup log says so, the
  unused-descriptor limit is 128, and an app that queued more than about
  128 requests carrying descriptors while scoot was busy can be
  disconnected there; raise the hard limit to avoid that. Nothing to
  configure. Details: [protocols.md](docs/protocols.md#per-client-limits-on-what-scoot-keeps).

### 2026-09-24 — rounded corners and the focus ring now match the window

- **Rounded corners and the focus ring now match the window**, including
  terminals that size themselves to whole character cells. With
  `corner_radius` set, `foot`'s default settings left a sliver of
  background along the right and bottom edges. The ring and the rounded
  corners then curved around empty space instead of the terminal (gh #205).
  scoot now tells every window in the layout that it is tiled, so `foot`
  fills its space exactly (GTK apps also trim their shadows). A window
  that still draws less than its space, such as a fixed-size dialog or a
  video player at its video's size, has its own corners rounded and the
  ring drawn around it. One exception remains: libadwaita dialogs (GNOME
  apps' message boxes) round their own corners more than scoot does. A
  small crescent of background still shows between their corner and the
  ring. It is much closer than before, when the ring circled empty space,
  and it is tracked for a follow-up.
- **The focus ring's outer corners are round all the way round.** They
  used to have square "shoulders" beside the window's top and bottom
  edges.
- **For scripts and agents:** `scootctl windows` / IPC `rect` now reports
  the area a window has actually drawn. That is its layout slot, or less
  if the window draws less. Clicks there land on the window, unless a bar
  or other layer surface covers that spot or the window's own input region
  excludes it. Clicks in the undrawn part of a slot never reached the
  window. Details:
  [ipc.md](docs/ipc.md#what-the-replies-carry).

### 2026-09-24 — one app can no longer make scoot turn everything else away by keeping old buffers on screen

- **An app could still make scoot hold almost all of its file
  descriptors**, a different way from the one fixed earlier today: by
  showing a buffer on a surface and then throwing the buffer away. scoot
  had to keep the buffer's memory (and the file behind it) for as long as
  the surface showed it, but stopped counting it the moment the app threw
  the buffer away. Repeated on enough surfaces, new apps and `scootctl`
  were turned away, and on the GPU tier scoot could run out of file
  descriptors entirely. A GPU buffer made of several pieces (video frames
  are usually two or three) also used to count as one. scoot now counts
  every file an app hands it, for exactly as long as scoot really keeps
  it, including the extra copy some graphics drivers keep; an app that
  goes past a generous limit (512) is disconnected, and everything else
  keeps working. No real app comes near it (a terminal keeps 2). Nothing
  to configure. Details: [protocols.md](docs/protocols.md#per-client-limits-on-what-scoot-keeps).

### 2026-09-24 — screenshots on the GPU renderer no longer grow memory

- **Screenshots on the GPU renderer no longer grow scoot's memory.** With
  `--renderer gles` (including the `--tty` GPU tier), each capture taken
  while nothing on screen was changing kept a whole screen's worth of
  memory: about 6 MB per capture at 1600x1000, 8 MB at 1080p and 33 MB at
  4K. It was only given back once something redrew, so an agent polling
  screenshots of a still screen could run scoot out of memory. Both
  `scootctl screenshot` and screen-capture tools (`grim`, and anything else
  using `ext-image-copy-capture-v1`) could do it. Memory now stays
  flat however many captures are taken, and a screenshot is no slower
  (about 1 ms faster on the dev VM). The default pixman renderer never did
  this. Nothing to configure.

### 2026-09-24 — a misbehaving app can no longer make scoot turn other apps away this way

- **One app could make scoot hold almost all of its file descriptors**, by
  handing over GPU buffer pieces it never finished building, or explicit-sync
  timelines it had already thrown away. scoot then turned *new* apps (and
  `scootctl`) away to protect itself, while the app causing it carried on.
  Both are now counted per app: an app that goes past a generous limit on
  either is disconnected, and everything else keeps working. (Other ways of
  holding descriptors are not all counted yet; see
  `https://linear.app/yackey-labs/issue/YAC-914` and
  `https://linear.app/yackey-labs/issue/YAC-558`, both since
  fixed.) No real app comes near
  the limits (a GPU app normally has one buffer's pieces in flight at a time; a
  Vulkan window uses 16 timelines, and the limit is 128). Nothing to
  configure. Details and the exact numbers: [protocols.md](docs/protocols.md).

### 2026-09-24 — `--nested --renderer gles` hands its frames to the host as GPU buffers

- **In a `gpu-scanout` build (`nix build .#scoot-gpu`), `scoot --nested
  --renderer gles` no longer copies every frame back to the CPU** when the
  compositor it runs inside draws on the same GPU: each frame goes to the
  host as a GPU buffer (a dma-buf) instead. Nothing to configure. When it
  cannot -- the default build, pixman, a host on another GPU or without
  dma-buf support -- it presents the way it always has, and the startup log
  says which it chose and why (`nested: presenting to the host by ...`).
  If the host later refuses one of those buffers, scoot switches back for
  the rest of the session and logs one warning. Screenshots and screen
  capture are unaffected. Seen working on the dev VM, whose GPU is
  software, so no speedup could show there; real GPU hardware is
  [Asahi.md](Asahi.md)'s Test 8.

### 2026-09-23 — explicit sync for GPU apps on the GPU tier

- **GPU apps that use explicit sync now get it on the GPU tier** (`--tty
  --renderer gles`, `gpu-scanout` build), where the GPU device supports it.
  That covers NVIDIA's driver, which relies on it, and Mesa's Vulkan
  drivers, which use it where offered. scoot waits for an app's GPU to
  finish a frame before showing it, without holding up anything else: an
  app whose GPU never finishes freezes only its own window. It also tells
  the app when a buffer is free to reuse only once scoot is really done
  with it. Nothing to configure. It is not offered anywhere else (pixman,
  `--headless`, `--nested`), where it could not be honoured. The startup
  log says whether it was: `explicit sync (wp_linux_drm_syncobj_manager_v1)
  offered`. Seen on the dev VM with a test client; not yet with an NVIDIA
  or Vulkan app or on real GPU hardware ([Asahi.md](Asahi.md), Test 7).
- **A client is disconnected if it has more than 64 frames waiting on its
  GPU at once, or more than 128 sync timelines open.** No real app comes
  near either limit.

### 2026-09-23 — resizing a `--nested` window no longer rebuilds the GPU renderer

- **Under `--renderer gles`, a resize now keeps the renderer** and swaps in a
  new render target at the new size instead of starting a whole new GPU
  context. Dragging the edge of a `--nested --renderer gles` window used to
  pay that rebuild for every size it passed through; now the resize itself
  costs about what it does under pixman, and what is left is drawing the
  frame at the new size. Nothing to change on your side; pixman, the
  default, is unaffected.

### 2026-09-23 — screenshots show the pointer the same way on every backend

- **Screenshots now show the pointer on every backend and renderer**, and
  leave it out only when asked. Before, whether it showed depended on how
  the session ran: `--headless` and `--nested` screenshots never had it,
  `--tty` ones always did, and on the GPU tier (`--tty --renderer gles`)
  it went missing wherever the display carried it on a hardware cursor
  plane. Now `scootctl screenshot` draws it in by default everywhere —
  **so a `--headless` or `--nested` screenshot now has a pointer in it**
  (at the centre of the screen until something moves it) — and
  `scootctl screenshot --no-cursor` (IPC: `"cursor": false`) leaves it out.
- **Screen-capture clients get the pointer exactly when they ask for it.**
  `grim -c` (the `paint_cursors` option) now draws it in on every backend,
  and plain `grim` never shows it — including under `--tty`'s default
  renderer, where it used to be in every capture. A recorder or screen-share
  that asked for the pointer also sees it move when nothing else on screen
  changes — and one that did not is no longer sent a new, identical frame
  every time the pointer moves under `--tty`.

### 2026-09-23 — fullscreen apps are told what the display can show directly (GPU tier)

- **On the opt-in GPU tier (`--tty --renderer gles`, `gpu-scanout` build),
  a fullscreen app is now told which of its buffer layouts the display can
  show straight from the app's memory**, so a GPU app that listens can pick
  one and skip compositing — instead of picking whatever renders fastest and
  being composited without knowing why. It is only a suggestion: every
  layout it names is one the app was already offered, so nothing can break
  for an app that ignores it, or that ends up composited anyway (a
  notification over it, a screen recording). An app is only told when its
  buffer could actually be shown that way: its window is opaque (an
  opaque-format buffer, or marked opaque), or the background is black and
  there is no wallpaper under it other than a plain black one. An app with a transparent window over
  scoot's default background, or over a wallpaper, is not told — the
  display would never be offered its buffer. Nothing to configure. Seen on
  the dev VM with a test client; not yet with a real GPU app or on real GPU
  hardware ([Asahi.md](Asahi.md), Test 6).
- **Presentation timing now says when a frame was shown with zero copy.**
  Apps that ask for `wp_presentation` feedback (video players, games) are
  told `zero_copy` for frames scanned out straight from their buffer.

### 2026-09-23 — GPU apps get their GPU's own buffer formats (GLES renderer)

- **Under `--renderer gles`, GPU-rendering apps are now offered every
  buffer format and layout the GPU driver can take**, where they used to be
  told "plain linear RGB only". On a real GPU that lets GL and Vulkan apps
  render into the layouts the GPU prefers (tiled, compressed), which is
  typically faster than linear, and lets a video player hand over the YUV frames (`NV12`, `P010`, …) a
  hardware decoder produces instead of converting them first. The default
  pixman renderer is unchanged. Checked on the dev VM's software GPU (which
  offers 57 formats, all linear); what real GPU hardware offers has not
  been captured yet ([Asahi.md](Asahi.md), Test 6). One consequence to know
  on the GPU tier: an app that picks a tiled layout the display cannot show
  directly makes its fullscreen window composite rather than go straight to
  the screen, until scoot learns to steer fullscreen apps toward a layout
  the display takes.
- **On a machine with more than one GPU, a `gles` session stays on the GPU
  it started on.** If that GPU cannot rebuild the renderer at a new size,
  scoot keeps its output at the old size (under `--nested` the host window
  has still been resized; scoot's picture inside it has not), instead of
  quietly moving to another GPU that might not accept the apps' buffers.

### 2026-09-23 — fullscreen video without compositing (GPU tier)

- **On the opt-in GPU tier (`--tty --renderer gles`, `gpu-scanout` build),
  a fullscreen window can be shown straight from the app's own buffer**
  when the display accepts that buffer, instead of being composited every
  frame — far less work for the compositor. Nothing to configure;
  anything drawn over the window (a notification on the `overlay` layer, a
  menu), the lock screen, or a program recording the screen makes scoot
  composite as before. Screenshots and screen captures still show the
  current screen; a screenshot of such a frame takes a few milliseconds
  longer. Seen on the dev VM with a test client's dumb buffers; not yet
  with a GPU-rendered app, a real video player, or real GPU hardware.

### 2026-09-23 — nested subsurfaces can no longer crash scoot

- **A program can no longer crash scoot — and every other app with it —
  by nesting subsurfaces thousands deep.** Subsurfaces (the separate
  pieces some apps draw a video, a titlebar or an overlay in) now nest at
  most 64 levels below their window, menu, bar or other top surface; real
  apps use one or two. A program that tries to put a subsurface deeper —
  by nesting them directly, or by attaching a stack of subsurfaces it
  built separately — is disconnected instead. mpv, foot, weston's
  subsurface demo and GTK 4's demo video player were checked and are
  unaffected. If a program you use
  is disconnected this way, the compositor log names it (see
  `docs/protocols.md`) — please report it.

### 2026-09-23 — nested menus can no longer crash scoot

- **A program can no longer crash scoot — and every other app with it —
  by opening menus inside menus thousands deep.** Menus now nest at most
  64 levels (real ones stop at a handful); a program that goes deeper is
  disconnected instead. The same goes for a program that re-parents menus
  it already has open to get around that limit, in ways Wayland's rules
  forbid anyway: asking for a second menu on a surface whose menu is still
  open, closing a menu while its submenu is still open, opening a menu off
  a surface that is not an open window or menu, or handing a bar a menu
  that was already open somewhere else. Ordinary apps close
  submenus first and are unaffected (GTK was checked). If a program you
  use is disconnected when you open or close a menu, the compositor log
  names it and the rule it broke (see `docs/protocols.md`) — please report
  it.

### 2026-09-23 — menus stay on screen

- **A right-click menu or dropdown opened near the edge of a screen now
  opens fully on screen** — flipped to the other side of the pointer or
  slid back inside — instead of being cut off at the edge. That includes
  the edge between two screens, where a menu was cut off since the change
  below: it now moves back onto its own window's screen. A window's menu
  also stays clear of a bar at the top or bottom of the screen rather than
  opening underneath it. Apps choose whether their menus may be moved;
  GTK's menus allow it, and one that does not is still cut at the edge.
- **A menu that is its own parent no longer freezes scoot.** A popup that
  named itself, or a loop of popups, as its parent used to hang the
  compositor and every app in it; that program is now disconnected instead.

### 2026-09-23 — windows stay on their own screen

- **With more than one output, a window no longer draws onto — or takes
  clicks from — the screen next to it.** A column scrolled part-way past the
  edge of its screen, or a fullscreen window whose column you focused away
  from, used to show on the neighbouring screen on top of that screen's own
  windows, and a click there went to it. Now it is cut at the edge of its
  own screen, and the neighbour shows (and clicks) its own windows. A menu
  opened right at the shared edge is cut there too, the same as at the outer
  edge of a screen.
- **The focus ring and rounded corners now draw on the second and later
  outputs.** They were built in the first output's coordinates, so on any
  other output the ring landed off-screen and the corner rounding missed.
- For scripts and agents: in `scootctl windows`, only the part of a
  window's `rect` inside its own output's `rect` is drawn and clickable.

### 2026-09-22 — fullscreen works

- **A video player's or game's fullscreen button now works** — any app
  that asks through the standard Wayland request (`foot --fullscreen` is
  one) — and so does a taskbar's fullscreen entry. Before, scoot ignored
  every fullscreen request. A fullscreen window covers its
  whole screen edge to edge — no gaps, no focus ring, your bar hidden — and
  the lock screen still shows over it. Notifications show over it only if
  your notification daemon draws on the `overlay` layer: mako, for one,
  defaults to `top`, which is hidden under a fullscreen window like a bar —
  set `layer=overlay` in its config to see them. Focus a window in another
  column and the layout scrolls to it as usual; come back and it is
  fullscreen again. Focusing a window stacked in the *same* column ends
  fullscreen instead. Leave fullscreen and everything is exactly where it
  was.
- **New default bind: `Super+f` toggles fullscreen** on the focused window.
  If your config already binds `super+f` (the docs used to suggest
  `"super+f" = "set-column-width 2"`), your bind still wins — nothing to do
  unless you want the new default.
- **New actions for scripts and agents:** `toggle-fullscreen`, and
  `set-fullscreen ID on|off` to set one window's state by id without
  toggling. `scootctl windows` reports each window's `fullscreen`. See
  [docs/protocols.md](docs/protocols.md#fullscreen) for the details.

### 2026-09-21 — logs are plain text when they are not going to a terminal

- **`scoot`'s log output no longer contains color escape sequences when
  stdout is redirected or piped.** Color is still there when you are
  watching a terminal. Before this, `scoot --tty … > session.log` or
  `… | tee session.log` wrote sequences like
  `scanout\x1b[0m\x1b[2m=\x1b[0m"gpu"` into the file, so `grep` for a field
  name found nothing and any saved log was awkward to read. Nothing to do
  about it — existing logs are unaffected, only newly written ones change.

### 2026-09-21 — GPU scanout has run on a real GPU

No behaviour change; this is a claim in the docs becoming a measurement. If
you run `--tty --renderer gles` from a `gpu-scanout` build, the README and
[docs/tty.md](docs/tty.md) previously told you the tier had never run on a
real GPU and that every number behind it came from a software rasteriser.
On an Apple M2 under Asahi Linux it now measures **4–5x less compositor CPU
than the default tier under damage**, the same pixels, about 0.2 W less
power, and 7–16 MB more memory — with both tiers using no measurable CPU at
idle. pixman is still the default and still the right choice on a machine
without a real GPU. Method, spreads and what it does not cover:
[Asahi.md](Asahi.md)'s Test 4.

### 2026-09-19 — `--nested` follows the host window's size, and an idle session stops talking

Two things from running scoot nested inside
[webtop](https://docs.linuxserver.io/images/docker-webtop/), the deployment
the README names (issues #144 and #145).

- **A `--nested` session now resizes with its host window.** Resize the
  browser window (or drag the window scoot is running in, under any host)
  and the desktop inside fills it, at any size, for the whole life of the
  session — not just the size it came up at. Before this, only the host's
  *first* configure was acted on, and everything after was acked and
  ignored: the desktop kept its starting size and the host letterboxed the
  difference.
  Windows inside the session re-lay-out with it, and `scoot msg outputs`
  and `scoot msg screenshot` both report the new size.
  If scoot cannot follow the host to some new size (a bigger buffer pool it
  could not allocate), it says so in the log, stays at the size it was, and
  **keeps running**. You get letterboxing, not a dead session with your
  windows in it. A failure on the very first configure is still fatal, with
  the error it already printed — nothing is on screen at that point, so
  there is no session to save.
- **An idle session no longer logs two lines a second.** A client
  disconnecting cleanly is now `DEBUG`, not `INFO`. Under Selkies (every
  webtop deployment) the clipboard monitor runs `wl-paste` every 500 ms and
  each run is a whole fresh Wayland connection, so an idle session buried
  its own log in `wayland client disconnected`. A client killed by a
  *protocol error* still logs at `WARN`, unchanged — that is the line worth
  keeping, and it is the one that does not repeat. Run with
  `RUST_LOG=scoot=debug` to get the disconnect lines back.

### 2026-09-19 — `--headless --outputs N`, and a screenshot that refuses the wrong screen

`scoot --headless --outputs N` (1–8, default 1) creates N virtual outputs
side by side, each with its own `wl_output` (`headless`, `headless-2`, ...),
its own place in the coordinate space and its own scrolling strip. It exists
so per-output behaviour is testable without a second monitor; `--nested` and
`--tty` warn and ignore it, having one host window and one CRTC respectively.

**Only the first output is composited**, so two things follow that you would
notice:

- `scoot msg screenshot --output ID` now **refuses** an output scoot does not
  composite, instead of answering it with the first output's pixels. The `ID`
  was previously ignored outright, which meant `--output 2` returned a picture
  of output 1 labelled as output 2 — a mislabel an agent cannot detect.
  Omitting `--output` still always means the composited output.
- A bar on a second output reserves no space anywhere, the pointer is
  hit-tested against the first output's layer surfaces, one
  `wlr-output-management` head and one `ext-workspace` group are published,
  and a session lock covers the first output. See
  [docs/configuration.md](docs/configuration.md#more-than-one-output).

One fix you would only have hit with more than one output: a layer surface
created on an output other than the first is now configured against that
output and unmapped from it. Before, its initial configure was never sent
(the client would wait for one forever) and destroying it left it arranged.

### 2026-09-19 — dma-buf formats follow the renderer

The `zwp_linux_dmabuf_v1` feedback a client reads now names only what the
renderer this session is actually running can import, instead of a fixed pair
the CPU renderer could map. **If you use dma-buf clients you no longer have
to stay on `pixman`** — the line the entry below says that in is now wrong,
and this is what fixed it.

Three things you might notice:

- On a renderer that can import *neither* of the formats scoot serves, there
  is now **no `zwp_linux_dmabuf_v1` global at all** rather than one that would
  disconnect any client believing it. That is the safe answer, but it is not
  a small one, so scoot says so loudly at startup: every GL client falls back
  to Mesa's `wl_shm` swrast path — **software rendering**, on a machine you
  presumably picked `gles` for — and a shell that waits for dmabuf feedback
  before it will capture the screen (quickshell does) never captures
  anything, with no error of its own. If you see
  `can import none of the dma-buf formats this compositor serves` in the log,
  run `--renderer pixman`: it imports a linear dma-buf by mapping it and
  refuses essentially nothing.
- `main_device` in that feedback is the active renderer's own DRM render node
  where it has one, rather than `/dev/dri/renderD128` by path. On a machine
  with more than one GPU that is the difference between allocating on the
  device the import will happen on and allocating on the other one.
- `--tty --renderer gles` no longer refuses to start the GPU scanout tier
  over dma-buf formats. It used to fall back to the CPU renderer on a device
  whose GLES renderer could not import what was advertised; there is now
  nothing to contradict, so it comes up.

Screen *capture* is unchanged and still `wl_shm`-only: writing into a
client's dma-buf is a different capability from importing one, and has its
own item.

### 2026-09-19 — a second renderer, opt-in

`--renderer pixman|gles` (config: `[renderer] backend`) chooses what
composites each frame. **pixman, the CPU renderer, stays the default and is
not changing** — running with no GPU at all is a hard requirement. `gles` is
`--headless`/`--nested` only, and buys correctness parity rather than speed
today: it composites into an offscreen buffer and reads it back exactly as
pixman does, so on a software rasteriser it is slower. GPU scanout under
`--tty` is a separate, later piece of work. See
[`docs/tty.md`](docs/tty.md#which-renderer-draws-the-frames).

If you use dma-buf clients, stay on `pixman`: the advertised buffer formats
are still the CPU renderer's whichever renderer is active.

### 2026-09-18 — renamed from `flexwm` to `scoot`

A clean break, with **no fallback to the old names**:

| Was | Is |
| --- | --- |
| binary `flexwm` | binary `scoot` |
| crates `flexwm`/`flexwm-core`/`flexwm-ipc` | `scoot`/`scoot-core`/`scoot-ipc` |
| `flexwm.sock` | `scoot.sock` |
| `$FLEXWM_SOCKET` | `$SCOOT_SOCKET` |
| `~/.config/flexwm/config.toml` | `~/.config/scoot/config.toml` |

A config file left at `~/.config/flexwm/config.toml` is **not** loaded — move
it, or pass `--config PATH`.

The session-identity half of the same rename — these live in *your* files
rather than scoot's, which is why they bite. If your own setup named the old
desktop, update it:

| Was | Is | Who it breaks |
| --- | --- | --- |
| `XDG_CURRENT_DESKTOP=flexwm` (set by your own wrapper or session script) | `=scoot` (the compositor now exports this to every child itself, unconditionally) | anything matching on it — notably portal backend selection |
| `DesktopNames=flexwm` in a hand-rolled session `.desktop` | `DesktopNames=scoot` | greeter entries |
| `flexwm-portals.conf` | `scoot-portals.conf` | portal backend selection stops resolving |

The repo moved too: `github:yackey-labs/flexwm` → `github:scoot-sh/scoot`.
GitHub redirects the old URL, so an existing clone keeps working while
silently pointing at the old name — update `origin` by hand (`git remote
set-url origin https://github.com/scoot-sh/scoot.git`) and repoint any
pinned flake input (`scoot.url = "github:scoot-sh/scoot"`).

The names clients see followed too: the `wl_seat` name, `wl_output`'s `make`
(and the `xdg_output` description built from it) and the `--nested` window's
own title/app-id are all `scoot` now, so anything matching on those strings
needs updating.
