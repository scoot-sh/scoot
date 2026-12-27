# The part of `programs.scootbar` that home-manager and NixOS share: the
# options, the rendered `bar.toml` and the package
# with its Cargo features. `scootbar-home.nix` and `scootbar-nixos.nix`
# import it and add what only their side has (where the file goes, the
# systemd user unit). Written for Written for site/src/content/docs/scootbar/index.md, "The status bar: scootbar".
#
# The precedence of a `settings` value, highest first:
#
#   1. what the user wrote (priority 100, the module system's default);
#   2. this module's plain default (priority 1600): a font, and only a
#      font, since the bar refuses to start without one — and only while
#      no look layer covers it (see below).
#
# The look is not a rung here at evaluation time at all: it arrives as a
# runtime layer under the user's own file (see `scoot look sync`), merged
# per key below every `settings` value above. Without scoot (no look
# catalog), `stylix.enable` renders the `stylix` look's bar fragment at
# build time and pins it as a fixed `[look] layer`; the plain-default
# font is then left out, so the layer's own face shows instead of
# shadowing it. With a catalog present the option does nothing and
# warns. No app module reads Stylix itself: the reads are in
# `../lib/scootbar-stylix-layer.nix`, beside the scoot-side synthesis.
#
# Everything else the bar reads has its own default in the binary, so an
# absent key is that default.
{
  config,
  lib,
  pkgs,
  ...
}:

let
  cfg = config.programs.scootbar;
  tomlFormat = pkgs.formats.toml { };

  # The bar-only Stylix path (see `../lib/scootbar-stylix-layer.nix`):
  # whether the `stylix` look's bar fragment renders, the fixed `[look]
  # layer` pointing at it, and the warning when a catalog present makes
  # the option a no-op. Only `active`, `layer` and
  # `warning` are read here; the Stylix reads stay in that file.
  barOnly = import ../lib/scootbar-stylix-layer.nix { inherit lib pkgs; } {
    inherit config cfg;
    scootLook = cfg.lookPackage;
    fallbackFont = fallbackFont;
  };

  # The module's one plain default: DejaVu Sans as a file (there is no
  # fontconfig). Left out while the bar-only layer covers the font (see
  # above), so the layer's own face shows.
  fallbackFont = "${pkgs.dejavu_fonts.minimal}/share/fonts/truetype/DejaVuSans.ttf";

  # The crate's built-in layout (`crates/scootbar/default-bar.toml`). The
  # profile renders a file, and a file replaces the built-in layout whole:
  # without these defaults the desktop profile's bar would show the clock
  # only (an empty `Layout::default`), and the volume/brightness modules
  # would not exist to toast from. Defaults, so a user's list wins per
  # section; only the sections the built-in names are set.
  barBuiltIn = builtins.fromTOML (builtins.readFile ../../crates/scootbar/default-bar.toml);

  # The desktop profile (`programs.scoot.desktop` in the scoot modules),
  # when those are imported beside this one. Each `or` keeps this
  # evaluating with the scoot module absent (as in this file's own
  # checks): nothing here requires it. The profile never sets across the
  # boundary in the other direction either (a conditional set of an
  # undeclared option fails eval whatever the condition is), so this read
  # is the whole bar half of the profile.
  desktopProfile = ((config.programs.scoot or { }).desktop or { });
  profileOn = desktopProfile.enable or false;
  # `bar.enable = false` leaves the bar entirely to the user: neither
  # enabled nor themed by the profile.
  profileManagesBar = desktopProfile.bar.enable or true;

  # The notification daemon (`programs.scoot.desktop.notifications`
  # in the scoot modules), when those are imported beside this one.
  # Each `or` keeps this evaluating with the scoot module absent or
  # older than the notifications slot. The daemon behind it is the
  # only half that changes when mako replaces scootnotify: the module
  # id and the feed stay, while the bar module below picks the bell
  # (scootnotify, which owns a center) or the push module (mako, whose
  # click toggles do-not-disturb).
  notifProfile = (desktopProfile.notifications or { });
  notifOn = (notifProfile.enable or false);
  notifDaemon = (notifProfile.daemon or "scootnotify");
  notifPkg = (notifProfile.package or null);
  # The per-state icons (`desktop.notifications.bar.icons` in the scoot
  # modules). Only `idle` is read here (mako's push module static icon,
  # shown until the first update and whenever an update names none); the
  # bell draws its own and takes no icon keys. `unread` and `dnd` ride
  # the mako feed's per-update icons (see
  # `nix/modules/notifications-home.nix`). Each `or` keeps this
  # evaluating with the scoot module absent or older than the icons
  # (the defaults then come from this file's own `desktop.nix`, so the
  # two cannot drift).
  notifIcons =
    let
      iconDefaults = (import ./desktop.nix { inherit lib; }).options.notifications.bar.icons;
    in
    {
      idle = iconDefaults.idle.default;
      unread = iconDefaults.unread.default;
      dnd = iconDefaults.dnd.default;
    }
    // (notifProfile.bar.icons or { });
  # The profile asked for a notification module (before the build's
  # features are considered): a build without `push` warns and leaves the
  # tables and layout entry out rather than rendering a file the daemon
  # refuses at start.
  notifWanted =
    profileOn
    && profileManagesBar
    && notifOn
    && notifPkg != null
    && (notifDaemon == "mako" || notifDaemon == "scootnotify");
  notifBarModuleNeeded = notifWanted && builtIn "push";
  # The bell for scootnotify: its click opens the center, its right
  # click toggles do-not-disturb, both the module's own defaults. The
  # push module for mako: mako's feed has no center, so the click
  # toggles do-not-disturb through makoctl. Both are built by the
  # `push` feature, and both define the module id `notifications` the
  # feed writes to, so a bar has exactly one of them.
  notifBell = notifBarModuleNeeded && notifDaemon == "scootnotify";
  notifMakoPush = notifBarModuleNeeded && notifDaemon == "mako";

  # The WiFi and Bluetooth pickers (`programs.scoot.desktop.apps` in
  # the scoot modules, home-manager side: only that side builds the
  # scripts), when those are imported beside this one. A click on
  # either module then opens the same picker the keyboard binds open,
  # fed the bar's own list: the network module's scan into
  # `scoot-network-pick menu` (and its popup rows into `connect`), the
  # bluetooth module's devices into `scoot-bluetooth-pick menu`. Wired
  # only where the bar has the module built in: a `[network]` or
  # `[bluetooth]` key in a build without it is refused at startup.
  appsProfile = desktopProfile.apps or { };
  appsScripts = appsProfile.scripts or { };
  builtIn =
    feature:
    cfg.features == null || cfg.package.hasEveryFeature or false || builtins.elem feature cfg.features;

  # A built-in layout entry is kept only when this build has the module it
  # names and, for `notifications`, when the profile defines the table
  # (the bell for scootnotify, the push module for mako). A file naming an
  # unknown id is refused at start, unlike the crate's built-in path which
  # drops it. `notifications` is carried by the `push` feature. `power`
  # needs `popup` too: its click opens the menu, and a build without
  # popups refuses the `popup` action (the crate's built-in path drops it
  # the same way, `crates/scootbar/src/config/default_bar.rs`).
  layoutKept =
    id:
    let
      feature = if id == "notifications" then "push" else id;
    in
    builtIn feature
    && (id != "notifications" || notifBarModuleNeeded)
    && (id != "power" || builtIn "popup");
  # The power menu's table rides with its place: the built-in's click
  # that opens the menu (a rendered file replaces the built-in's tables
  # whole, and without it a click does nothing). The icon needs no key:
  # with none the module draws scootbar's own power symbol (the built-in
  # names no icon key either), so a user's `icon` is never refused beside
  # a second icon key the profile wrote.
  powerPlaced = profileOn && profileManagesBar && layoutKept "power";
  barLeft = lib.filter layoutKept barBuiltIn.left;
  barRight = lib.filter layoutKept barBuiltIn.right;
  pickerWired =
    slot: feature:
    profileOn
    && profileManagesBar
    && (appsProfile.${slot}.enable or false)
    && (appsScripts.${slot} or null) != null
    && builtIn feature;
  networkPicker = "${appsScripts.network}/bin/scoot-network-pick";
  bluetoothPicker = "${appsScripts.bluetooth}/bin/scoot-bluetooth-pick";
in
{
  options.programs.scootbar = {
    enable = lib.mkEnableOption "scootbar, the status bar";

    # `pkgs.scootbar` with the flake's overlay, else null; the flake's
    # wrappers (`homeModules.scootbar`, `nixosModules.scootbar`) fill it
    # with the flake's own build. Null with `enable` is refused: the unit
    # would have nothing to run.
    package = lib.mkOption {
      type = lib.types.nullOr lib.types.package;
      default = pkgs.scootbar or null;
      defaultText = lib.literalExpression "pkgs.scootbar or null";
      example = lib.literalExpression "inputs.scoot.packages.\${pkgs.stdenv.hostPlatform.system}.scootbar";
      description = ''
        The scootbar package. Its Cargo features are `features`, below;
        a `package` you build yourself is used as given when `features`
        is null.
      '';
    };

    # The modules are Cargo features (one per module, `clock` the default;
    # site/src/content/docs/scootbar/index.md). Null builds what `package` is; a list is exactly the
    # modules that build has, so `[ ]` is a plain bar that needs no font.
    features = lib.mkOption {
      type = lib.types.nullOr (lib.types.listOf lib.types.str);
      default = null;
      example = [
        "clock"
        "workspaces"
      ];
      description = ''
        The modules to build the bar with, as Cargo features: exactly the
        ones listed (`scootbar.override { buildNoDefaultFeatures = true;
        buildFeatures = features; }`), so an empty list is a bar with
        no modules. Null keeps `package` as it is (its default features).
        Needs a `package` that takes those overrides, as the flake's does.
        A module the layout names must be built in: the bar refuses to
        start otherwise, saying which are.
      '';
    };

    # Free-form: a new option never needs a module change first, and the
    # file's schema is site/src/content/docs/scootbar/cli.md's, checked by the bar itself
    # (an unknown key is a loud error naming it, and the check in this
    # flake runs the real binary over the rendered file).
    settings = lib.mkOption {
      type = tomlFormat.type;
      default = { };
      example = {
        bar = {
          height = 32;
          opacity = 0.9;
        };
        left = [ "workspaces" ];
        center = [ "clock" ];
        colors.accent = "#89b4fa";
        clock.format = "%H:%M";
      };
      description = ''
        The contents of `bar.toml`, rendered as TOML. The options are
        listed in site/src/content/docs/scootbar/cli.md ("The config file").
        Any file here replaces the bar's built-in default layout whole
        (site/src/content/docs/scootbar/configure.md, "The built-in
        default"): a standalone bar with no `left`/`center`/`right` set
        shows only the clock. With `programs.scoot.desktop` managing the
        bar, the profile supplies the crate's built-in `left`/`right`
        lists as defaults, filtered to the build's features and to the
        notification daemon it defines, so an empty table still shows the
        default bar. What is not set takes the binary's plain default,
        unless a look layer carries it at runtime: the `stylix` look's fragment while `stylix.enable`
        renders one, else the active look through `scoot look sync`.
      '';
    };

    # The `scoot-look` binary that renders the bar-only Stylix fragment
    # at build time. Null keeps that path off: with Stylix in use and no
    # catalog, the bar is then unthemed.
    lookPackage = lib.mkOption {
      type = lib.types.nullOr lib.types.package;
      default = pkgs.scoot-look or null;
      defaultText = lib.literalExpression "pkgs.scoot-look or null";
      description = ''
        The scoot-look package that renders the bar-only Stylix fragment
        (`stylix.enable`, below) at build time. Null keeps that path off.
      '';
    };

    stylix.enable = lib.mkOption {
      type = lib.types.bool;
      default = true;
      description = ''
        The bar-only Stylix path: with Stylix present and enabled, and
        no scoot look catalog in this configuration, render the `stylix`
        look's bar fragment at build time (the same `scoot-look` binary
        the catalog uses) and pin it as a fixed `[look] layer` in the
        rendered `bar.toml`. A value you set in `settings` still wins per
        key at runtime; this only turns the layer off. With a catalog
        present the option does nothing and warns. Nothing here needs
        Stylix, and nothing changes without it.
      '';
    };

    # Read-only results the two sides use.
    finalPackage = lib.mkOption {
      type = lib.types.nullOr lib.types.package;
      readOnly = true;
      internal = true;
      description = "`package` with `features` applied.";
    };
    configFile = lib.mkOption {
      type = lib.types.package;
      readOnly = true;
      internal = true;
      description = "The rendered `bar.toml`.";
    };
    powerPlaced = lib.mkOption {
      type = lib.types.bool;
      readOnly = true;
      internal = true;
      description = "Whether the desktop profile puts the power menu on this bar.";
    };
    systemd.enable = lib.mkOption {
      type = lib.types.bool;
      default = true;
      description = ''
        Run the bar as a systemd user service, `scootbar.service`, wanted
        by the session scope (`scoot-session.target` under the desktop
        profile, `graphical-session.target` standalone) and restarted
        when it fails (scoot does not supervise its clients). Turn it off
        to start `scootbar daemon` from your compositor's autostart instead.
      '';
    };
  };

  config = lib.mkMerge [
    {
      programs.scootbar = {
        finalPackage =
          if cfg.package == null || cfg.features == null || cfg.package.hasEveryFeature or false then
            cfg.package
          else
            cfg.package.override {
              buildNoDefaultFeatures = true;
              buildFeatures = cfg.features;
            };
        configFile = tomlFormat.generate "scootbar-bar.toml" cfg.settings;
        inherit powerPlaced;
      };
    }

    (lib.mkIf cfg.enable {
      assertions = [
        {
          assertion = cfg.package != null;
          message = ''
            programs.scootbar.package is null: apply the flake's overlay
            (inputs.scoot.overlays.default), import the flake's module
            (inputs.scoot.homeModules.scootbar / nixosModules.scootbar) or set
            the option, so the service has a bar to run.
          '';
        }
        {
          assertion =
            cfg.features == null
            || cfg.package == null
            || cfg.package ? override
            || cfg.package.hasEveryFeature or false;
          message = ''
            programs.scootbar.features needs a package with `.override`
            (the flake's `scootbar`, which takes buildFeatures); the given
            package has none. Leave features null, or build the package
            with the features you want.
          '';
        }
        {
          # The static idle icon is the push module's; the bell draws
          # its own. Only mako's push table carries it, so only that
          # path has to obey the one-glyph rule (the bar refuses
          # anything else where it is drawn). The icons option itself
          # is checked for both daemons in notifications-home.nix.
          assertion = !notifMakoPush || (import ./desktop.nix { inherit lib; }).isStateIcon notifIcons.idle;
          message = ''
            programs.scoot.desktop.notifications.bar.icons.idle is
            empty (no icon while idle) or exactly one glyph: got ${notifIcons.idle}.
          '';
        }
        {
          # The bell and a user's push table would both define the
          # module id `notifications`; the bar refuses the duplicate at
          # startup. The profile owns the bell for scootnotify, so a
          # push table left over from before the switch is refused
          # here, with the way out, instead of rendering a bar that
          # will not start.
          assertion = !(notifBell && cfg.settings ? push.notifications);
          message = ''
            programs.scootbar.settings.push.notifications collides with
            the profile's [bell.notifications] while
            programs.scoot.desktop.notifications.daemon is "scootnotify":
            both define the bar module "notifications", which the bar
            refuses. Move the click bindings to
            programs.scootbar.settings.bell.notifications, or set
            programs.scoot.desktop.notifications.daemon = "mako" to keep
            the push module.
          '';
        }
        {
          # The mirror collision: a user who customized the bell and then
          # switched to mako keeps their bell table, while the profile
          # defines the push module. Both define the module id
          # `notifications`; refuse it here rather than render a bar that
          # cannot start.
          assertion = !(notifMakoPush && cfg.settings ? bell.notifications);
          message = ''
            programs.scootbar.settings.bell.notifications collides with
            the profile's [push.notifications] while
            programs.scoot.desktop.notifications.daemon is "mako": both
            define the bar module "notifications", which the bar refuses.
            Drop or move programs.scootbar.settings.bell.notifications, or
            set programs.scoot.desktop.notifications.daemon = "scootnotify"
            to keep the bell.
          '';
        }
      ];

      # A font only when something draws text; the bar refuses to start
      # for a font it cannot use and needs none for a bar with no modules.
      # Priority 1600: below the user, above the binary's own default —
      # and only while no look layer covers the font (the bar-only layer
      # carries its own face, which a default in the file would shadow
      # per key at runtime; see the precedence note up top).
      programs.scootbar.settings =
        lib.mkIf ((cfg.features != [ ] || cfg.package.hasEveryFeature or false) && !barOnly.active)
          {
            bar.font = lib.mkOverride 1600 fallbackFont;
          };
    })

    # The bar-only Stylix layer (see `../lib/scootbar-stylix-layer.nix`):
    # the `stylix` look's bar fragment, pinned as a fixed `[look] layer`
    # under the user's own file. A `look.layer` set in `settings` wins
    # (plain beats `mkDefault`).
    (lib.mkIf barOnly.active {
      programs.scootbar.settings.look.layer = lib.mkDefault barOnly.layer;
    })

    # With a catalog present the option does nothing, and says so.
    (lib.mkIf (barOnly.warning != null) {
      warnings = [ barOnly.warning ];
    })

    # The profile wants a notification module but the bar was built
    # without `push`: the table and the layout entry are left out (a
    # rendered file naming an unknown module is refused at start), and the
    # loss is said once at eval rather than a dead bar at login.
    (lib.mkIf (notifWanted && !builtIn "push") {
      warnings = [
        "programs.scoot.desktop.notifications.enable needs the push feature (the bell and the push module): add \"push\" to programs.scootbar.features; the notification module is left out of the bar"
      ];
    })

    # The desktop profile's bar half: the profile turns this bar on (at
    # `mkDefault`, so an explicit value still wins). The look reaches
    # the bar as a runtime layer under the user's own file (see
    # `scoot look sync`), never as eval-time values here.
    (lib.mkIf (profileOn && profileManagesBar) {
      programs.scootbar.enable = lib.mkDefault true;
    })

    # The profile's bar is the built-in layout, not the clock-only layout
    # an empty rendered file selects (see `barBuiltIn`). A user's own list
    # wins per section. Entries are filtered to what this build has and
    # what the profile actually defines: a rendered file is refused at
    # startup for an unknown module id, and `notifications` exists only
    # while a bell/push table does (or a reduced-feature build has no
    # `workspaces`, `volume`, ... at all).
    (lib.mkIf (profileOn && profileManagesBar) {
      programs.scootbar.settings.left = lib.mkDefault barLeft;
      programs.scootbar.settings.right = lib.mkDefault barRight;
    })

    # The built-in's one layout-only `[bar]` key rides along too: a
    # rendered file replaces the built-in whole, so without it the
    # profile's bar would sit flush (`margin` falls back to 0) where the
    # plain bar floats one layout gap in. Only layout is carried: the
    # look's runtime layer owns radius, opacity, padding and spacing, and
    # a `margin` set in `settings` (a number too, `0` included) wins
    # over this default. File keys beat the look layer per key, so a
    # future look setting `bar.margin` in `[apps.scootbar]` would be
    # shadowed under the profile, as `left` and `right` are today.
    (lib.mkIf (profileOn && profileManagesBar) {
      programs.scootbar.settings.bar.margin = lib.mkDefault barBuiltIn.bar.margin;
    })

    # The notification daemon's bar half. With scootnotify the feed
    # writes the `bell` module (DND state and the unread count through
    # the daemon's own push: see `nix/modules/notifications-home.nix`):
    # an empty table, so the module's own defaults stand -- a click
    # opens the notification center under the clicked bell, and a
    # right click toggles do-not-disturb, both through the daemon on
    # PATH (the profile installs it: `programs.scootnotify` on the
    # home-manager side, `environment.systemPackages` on NixOS). Not
    # pinning absolute paths here keeps `--edge`, `--output` and
    # `SCOOTNOTIFY_BELL`, and the tooltip lines that name the clicks.
    # A value set in `settings` wins per key. With mako the bell would
    # have no center behind it, so that path keeps the `push` module
    # below.
    (lib.mkIf (notifBell && cfg.enable) {
      programs.scootbar.settings.bell.notifications = lib.mkOptionDefault { };
    })

    # Mako's push module: DND state and the unread count arrive through
    # `scoot-notify-sync`, with a click toggling do-not-disturb through
    # `makoctl`, by absolute path, so it works whatever is on PATH. Each
    # leaf a priority below the user's: a value set in `settings` wins
    # per key. Placement stays yours (the module is defined, not placed
    # -- add `"notifications"` to a list to show it; see
    # site/src/content/docs/scootbar/theming.md). Like the other profile
    # halves, a bar the user turned off stays unthemed too. The idle
    # icon stands while the text is empty (a quiet desktop keeps a
    # clickable indicator, not a hole); it is in DejaVu Sans, the bar's
    # own default font, and empty (`bar.icons.idle = ""`) sets no static
    # icon at all, so a quiet desktop shows nothing. The unread and DND
    # states arrive as per-update icons from the feed, overriding this
    # while set.
    (lib.mkIf (notifMakoPush && cfg.enable) {
      programs.scootbar.settings.push.notifications = {
        icon = lib.mkIf (notifIcons.idle != "") (lib.mkOptionDefault notifIcons.idle);
        on-click = lib.mkOptionDefault {
          exec = [
            "${lib.getExe' notifPkg "makoctl"}"
            "mode"
            "-t"
            "do-not-disturb"
          ];
        };
      };
    })

    # The power menu's bar half (see `powerPlaced` above): the built-in's
    # click that opens the menu, a priority below the user's, so an
    # `on-click` set in `settings.power` wins. Defined even where a user's
    # own `right` leaves the module out (an unplaced table is read and
    # never drawn), as the push module's is. The Lock row's command is
    # ./scootbar-home.nix's: only that side runs the locker.
    (lib.mkIf (powerPlaced && cfg.enable) {
      programs.scootbar.settings.power.on-click = lib.mkOptionDefault barBuiltIn.power.on-click;
    })

    # The apps pickers' bar half (see `pickerWired` above): each
    # command a priority below the user's, so a command
    # set in `settings` wins per key. Like the other profile halves, a
    # bar the user turned off stays unwired.
    (lib.mkIf (pickerWired "network" "network" && cfg.enable) {
      programs.scootbar.settings.network = {
        menu-command = lib.mkOptionDefault [
          networkPicker
          "menu"
        ];
        connect-command = lib.mkOptionDefault [
          networkPicker
          "connect"
        ];
      };
    })
    # The bluetooth module's click opens the whole picker (`pick`: the
    # paired devices, pairing, audio output, power) in place of the
    # module's own default, which toggles the adapter's power: one
    # stray click would drop every Bluetooth device, a keyboard or
    # mouse among them. A click is a launched command, so the bar
    # never waits on it, and fuzzel's lock keeps a second click from
    # opening a second menu. `menu-command` stays wired for the
    # module's `menu` action (its own device list).
    (lib.mkIf (pickerWired "bluetooth" "bluetooth" && cfg.enable) {
      programs.scootbar.settings.bluetooth = {
        menu-command = lib.mkOptionDefault [
          bluetoothPicker
          "menu"
        ];
        on-click = lib.mkOptionDefault {
          exec = [
            bluetoothPicker
            "pick"
          ];
        };
      };
    })
  ];
}
