{
  config,
  lib,
  pkgs,
  ...
}:

let
  cfg = config.programs.scoot;
  tomlFormat = pkgs.formats.toml { };

  # The desktop profile's shared option subtree.
  desktop = import ./desktop.nix { inherit lib; };

  # The shipped looks' manifests (the single source of the catalog's
  # shipped names).
  lookShipped = import ../lib/look-shipped.nix { inherit lib; };

  # The Nix side of the look catalog (sources, build-time renders): names
  # of shipped looks or paths to source look directories, read with
  # `builtins.fromTOML` (no derivations, no import-from-derivation, except a source string
  # that refers to an unbuilt derivation output). Null
  # `lookPackage` keeps the whole catalog side off (see the option).
  lookCatalogLib = import ../look-catalog.nix {
    inherit lib pkgs;
    scootLook = cfg.lookPackage;
    fallbackUiPackage = config.programs.scoot.desktop.theme.fonts.uiPackage or null;
    fallbackFont =
      if pkgs.stdenv.hostPlatform.isLinux then
        "${pkgs.dejavu_fonts.minimal}/share/fonts/truetype/DejaVuSans.ttf"
      else
        null;
  };

  # Stylix is not an input of this flake: its presence is
  # `config.lib.stylix` (defined by its palette module whether or not it is
  # enabled), and `stylix.enable` (false by default in Stylix itself) says
  # whether it is asked to theme anything. Same detection as
  # `nix/modules/scootbar.nix`.
  stylixPresent = config.lib ? stylix && (config.stylix.enable or false);

  # Stylix synthesis (the `stylix` look): on when scoot is managed, its
  # switch is on, Stylix itself is in use, and a render binary is on
  # hand. The look carries the palette; the declared default below
  # follows it.
  stylixActive = cfg.enable && cfg.stylix.enable && stylixPresent && cfg.lookPackage != null;

  # The resolved polarity for the synthesis: `light`/`dark` verbatim,
  # `either` (Stylix's default: automatic) by the luma rule (exact
  # integer math over `base00`/`base05`; the Nix side always passes
  # polarity explicitly, so the static files and the rendered look
  # agree by construction).
  stylixLib = import ../lib/look-from-stylix.nix { inherit lib; };
  stylixDark =
    if !stylixActive then
      false
    else if (config.stylix.polarity or "either") == "dark" then
      true
    else if (config.stylix.polarity or "either") == "light" then
      false
    else
      stylixLib.isDarkByLuma config.lib.stylix.colors.withHashtag.base00 config.lib.stylix.colors.withHashtag.base05;

  lookCatalog = lookCatalogLib.mkCatalog {
    looks = cfg.looks;
    stylix =
      if !stylixActive then
        null
      else
        {
          extends = cfg.stylix.extends;
          colors = config.lib.stylix.colors.withHashtag;
          fontsSans = config.stylix.fonts.sansSerif or null;
          fontsMono = config.stylix.fonts.monospace or null;
          sizes = {
            desktop = (config.stylix.fonts.sizes or { }).desktop or null;
            popups = (config.stylix.fonts.sizes or { }).popups or null;
            applications = (config.stylix.fonts.sizes or { }).applications or null;
            terminal = (config.stylix.fonts.sizes or { }).terminal or null;
          };
          opacity = {
            popups = (config.stylix.opacity or { }).popups or null;
            terminal = (config.stylix.opacity or { }).terminal or null;
          };
          cursor = config.stylix.cursor or null;
          # Gated by `stylix.wallpaper.enable` (on by default): off
          # leaves the image out, so a `color` set beside it stands
          # alone instead of pairing an image with a color.
          image = if cfg.stylix.wallpaper.enable then (config.stylix.image or null) else null;
          imageMode = config.stylix.imageScalingMode or "fill";
          isDark = stylixDark;
        };
  };

  # Rendered from the user's free-form settings. A value with no TOML
  # representation at all (e.g. a function) fails the option type-check
  # at evaluation time ("not of type 'TOML value'"), so the error aborts
  # before anything builds, let alone starts a session. A value that renders
  # but has the wrong *scoot* type (a string for `layout.gap`) reaches
  # the session and is refused there -- and the loader fails safe (whole
  # file discarded for defaults, session still boots), so a typo costs
  # the config, never the session. See
  # site/content/docs/scoot/configure.md#failure-semantics.
  configFile = tomlFormat.generate "scoot-config.toml" renderedSettings;

  # `settings`, plus `wallpaper.command` pointing at the installed scootbg
  # when the settings have a `[wallpaper]` table and the module installs
  # the binary -- so the section works whatever is on PATH. A `command`
  # the user set wins. Only for a table: anything else under `wallpaper`
  # renders as written and is refused, by name, by scoot itself. The store
  # path changes with every upgrade; scootbg leaves `command` out of the
  # section's fingerprint, so an upgrade never re-applies the section over
  # a `scootbg set` pick.
  hasWallpaper = cfg.settings ? wallpaper;
  injectCommand =
    cfg.wallpaper.enable
    && cfg.wallpaper.package != null
    && hasWallpaper
    && builtins.isAttrs cfg.settings.wallpaper;

  # An `image` as a look or a user gives it: a path renders as its store
  # path; `{ url, hash }` is fetched once, into the store, at build time
  # (`pkgs.fetchurl`, hash verified by Nix), so scootbg and the rendered
  # TOML only ever see a file. Anything else shaped as a set is a loud
  # eval error, not a TOML table scoot would refuse at startup.
  wallpaperImageValid =
    image:
    !builtins.isAttrs image
    || (image ? url && image ? hash && builtins.isString image.url && builtins.isString image.hash);
  resolveWallpaperImage =
    image:
    if builtins.isAttrs image then
      if image ? url && image ? hash && builtins.isString image.url && builtins.isString image.hash then
        pkgs.fetchurl {
          url = image.url;
          sha256 = image.hash;
        }
      else
        throw "programs.scoot wallpaper `image` as a set needs string `url` and `hash` (hash as SRI (`sha256-...`) or hex)"
    else
      image;

  # One `[wallpaper]` table with every `{ url, hash }` image — the
  # top-level `image` and each per-output `output.<name>.image` —
  # fetched into the store. Anything else renders as written: left as
  # a set, one would render as a TOML table that scoot's strict section
  # parse refuses at startup, so a set without string `url` and `hash`
  # fails here instead, naming the missing half.
  resolveWallpaperTable =
    table:
    let
      top =
        if builtins.isAttrs (table.image or null) then
          table // { image = toString (resolveWallpaperImage table.image); }
        else
          table;
    in
    if builtins.isAttrs (top.output or null) then
      top
      // {
        output = builtins.mapAttrs (
          name: per:
          if builtins.isAttrs per && builtins.isAttrs (per.image or null) then
            per // { image = toString (resolveWallpaperImage per.image); }
          else
            per
        ) top.output;
      }
    else
      top;

  renderedSettings =
    let
      commanded =
        if injectCommand then
          cfg.settings
          // {
            wallpaper = {
              command = lib.getExe' cfg.wallpaper.package "scootbg";
            }
            // cfg.settings.wallpaper;
          }
        else
          cfg.settings;
      # `settingsFile` is one line of the config: scoot itself reads and
      # writes that file, so nothing of it is in the store and a click
      # needs no rebuild. A `settings.file` the user wrote wins.
      pointed =
        if cfg.settingsFile == null || !(builtins.isAttrs (commanded.settings or { })) then
          commanded
        else
          commanded
          // {
            settings = {
              file = cfg.settingsFile;
            }
            // (commanded.settings or { });
          };
      # A user's `{ url, hash }` images, fetched like a look's above:
      # the TOML only takes strings here, so each derivation
      # stringifies to its output path. Anything else under `wallpaper`
      # (a color, a plain string image, a non-table) renders as written.
      fetched =
        if pointed ? wallpaper && builtins.isAttrs pointed.wallpaper then
          pointed // { wallpaper = resolveWallpaperTable pointed.wallpaper; }
        else
          pointed;
    in
    fetched;

  # Session script path: beside the rendered config, derived from
  # `configFile`'s directory, so a relocated config keeps its script
  # next to it (`scoot/session.sh` by default -- `dirOf` answers
  # `"scoot"`, i.e. the default path is unchanged). A bare filename
  # (`configFile = "config.toml"`) has no directory (`dirOf` answers
  # `"."`); the script then lands at the config root as `session.sh`.
  # `configFile` is relative to $XDG_CONFIG_HOME by contract (see the
  # option), so an absolute path is already user error on the config
  # half and stays one here.
  scriptPath =
    let
      d = builtins.dirOf cfg.configFile;
    in
    if d == "." || d == "" then "session.sh" else "${d}/session.sh";

  # Whether a Nix-declared look target output is structurally sound:
  # relative, normalized, ASCII-only (printable, no control characters),
  # no `..`, no leading `/`, no backslash, no hidden segments, 1 to 512
  # bytes, each segment 1 to 64 bytes. Only staying under the config home
  # through symlinks stays runtime-checked by `scoot look validate` (see
  # `target_path_problem` in `src/scoot-look/targets.blood`); this fails
  # the evaluation on everything else, matching the tool's grammar.
  targetOutputValid =
    output:
    let
      segments = lib.splitString "/" output;
      segmentOk =
        segment:
        segment != ""
        && segment != "."
        && segment != ".."
        && !(lib.hasPrefix "." segment)
        && builtins.stringLength segment <= 64;
    in
    output != ""
    && builtins.stringLength output <= 512
    && builtins.match "^[ -~]*$" output != null
    && !(lib.hasInfix "\\" output)
    && !(lib.hasPrefix "/" output)
    && !(lib.hasInfix "//" output)
    && !(lib.hasSuffix "/" output)
    && lib.all segmentOk segments;

  # One Nix-declared look target as a store directory of regular files:
  # `target.toml` plus the template file named `template` (what the
  # manifest's `template = "template"` names). Built with `runCommandLocal`
  # copying bytes into real files, never symlinks: Home Manager turns every
  # `xdg.configFile` entry into a store symlink, and the tool refuses
  # symlinked manifests/templates (`O_NOFOLLOW`), so per-file entries would
  # make every Nix-declared target refuse. A directory `source` instead
  # links the target directory itself (`scoot/look-targets/<name>` ->
  # store dir), the shape slice 1 supports (`discover_in` canonicalizes a
  # symlinked dir): the files inside stay regular and validate/apply pass.
  # One directory symlink per target (not one for the whole tree) so a
  # hand-written sibling in the same parent keeps working beside the
  # managed ones. `recursive` stays unset (false): Home Manager then links
  # the directory itself, not per-file.
  lookTargetDir =
    name: target:
    let
      tomlFile = builtins.toFile "${name}-target.toml" (targetTomlText name target);
      templateFile =
        if builtins.isPath target.template then
          target.template
        else if lib.isStorePath target.template then
          builtins.toFile "${name}-template" (builtins.readFile target.template)
        else
          builtins.toFile "${name}-template" target.template;
    in
    pkgs.runCommandLocal "scoot-look-target-${name}" { } ''
      mkdir -p $out
      cp -- "${tomlFile}" "$out/target.toml"
      cp -- "${templateFile}" "$out/template"
    '';

  # One Nix-declared look target as its `target.toml` bytes: the same
  # grammar slice 1 reads (name, relative output, the template file
  # beside it, the user's own reload). Strings render through
  # `builtins.toJSON`, whose `"..."` spelling is also a valid TOML
  # basic string (same `\"`/`\\`/control escapes, raw UTF-8 otherwise),
  # so an argv entry carrying spaces or quotes encodes exactly once and
  # the tool still runs it directly, never through a shell.
  targetTomlText =
    name: target:
    builtins.concatStringsSep "\n" (
      [
        "name = ${builtins.toJSON name}"
        "output = ${builtins.toJSON target.output}"
        ''template = "template"''
      ]
      ++ lib.optionals (target.reload != null) (
        [
          "[reload]"
          "argv = ${builtins.toJSON target.reload.argv}"
        ]
        ++ lib.optionals (target.reload.timeout_secs != null) [
          "timeout_secs = ${toString target.reload.timeout_secs}"
        ]
      )
    )
    + "\n";
in
{
  # The idle policy's user half (swayidle unit, inhibitor, locker
  # config) and the notification daemon's user half (the active
  # daemon's unit, its config, the bar feed): options under `programs.scoot.desktop.idle`
  # and `...notifications`, declared there. Imported here (not by
  # consumers) so the profile's user side is one import. The audio
  # slot's user half (the OSD unit, its config, the control scripts),
  # the privilege-prompt and keyring halves (the agent package, the
  # secrets client), the capture slot's user half, the apps slot's
  # user half (the terminal and file manager, the `xdg-open`
  # plumbing, the WiFi/Bluetooth pickers, the automounter), and the
  # theme's
  # user half (fonts, cursor, GTK/Qt settings, the dark-mode signal,
  # the look's app files) ride the same way.
  #
  # The shared keymap's user half (`programs.scoot.desktop.keys`):
  # the `[binds]`, its tools and its slot scripts. Same pattern.
  imports = [
    ./idle-home.nix
    ./notifications-home.nix
    ./scootnotify-home.nix
    ./clipboard-home.nix
    ./launcher-home.nix
    ./capture-home.nix
    ./auth-home.nix
    ./audio-home.nix
    ./nightlight-home.nix
    ./power-home.nix
    ./displays-home.nix
    ./apps-home.nix
    ./inputmethod-home.nix
    ./keys-home.nix
    ./theme-home.nix
  ];

  options.programs.scoot = {
    enable = lib.mkEnableOption "scoot, the scrolling-tiling Wayland compositor";

    # One switch plus a look choice for a working desktop (see
    # `desktop.nix` and site/content/docs/desktop/index.md). Each side wires only what it owns;
    # this side owns the config file (the look's `[appearance]` and
    # `[wallpaper]`), the portal config and the `[xwayland]` knob.
    desktop = desktop.options;

    # The look catalog: names of shipped looks (`afterglow`, `linen`)
    # or paths to source look directories. A retired shipped name
    # (`frostline`, `graphite`, `hearth`, `matte-ink`, `nocturne`,
    # `sumi`, and the older `ginger-night`, `moonrise`, `music-desk`,
    # `radial-burst`, `vinyl-sunset`) becomes the look that replaced it,
    # with an evaluation warning. Each entry renders at build time
    # through the `scoot-look` binary and links as
    # `~/.local/share/scoot/looks/<name>` (sources) and
    # `~/.local/share/scoot/rendered/<name>` (renders), in list order —
    # first wins, so a path named like a shipped look shadows it. A
    # shipped name outside the catalog, a directory without a readable
    # `look.toml`, or a manifest whose `name` is not a look name fails
    # the evaluation naming it. Read only with `desktop.enable`. A
    # literal `stylix` means the synthesized Stylix look (below): it
    # appends when synthesis is on (naming it while synthesis is off
    # fails the evaluation), and a directory named `stylix`
    # goes as a path, not a string.
    looks = lib.mkOption {
      type = lib.types.listOf (
        lib.types.oneOf [
          lib.types.str
          lib.types.path
          lib.types.package
        ]
      );
      default = lookShipped.shippedNames;
      defaultText = lib.literalExpression "every shipped look";
      example = [
        "afterglow"
        "linen"
        ./my-looks/afterglow-green
      ];
      apply = map lookShipped.lookItem;
      description = ''
        The looks home-manager installs: shipped look names or paths to
        source look directories, or look packs (a directory whose
        subdirectories are looks, such as a flake's
        `lookPacks.<name>`), or add-on look packages
        (`pkgs.scoot-look-evergreen`, from the overlay; unfree, so it
        needs `allowUnfree`), plus `stylix` when Stylix synthesis is on.
        Default: every shipped look. A look with `extends`
        resolves its base through this same list, so list the base too.
      '';
    };

    # The declared default: what a fresh state starts on. Null removes
    # the look layer. The live choice is state home-manager does not
    # own: each activation runs `scoot look sync`, which starts on this
    # when nothing is recorded, switches to it when it changed, falls
    # back to it when the live choice left the catalog, and otherwise
    # keeps the live choice. With the profile on and no choice, the
    # look is `afterglow` (the profile sets it below). A retired shipped
    # name becomes the look that replaced it, with a warning, unless
    # `looks` declares a look of that name. An unknown name fails the
    # evaluation naming the catalog.
    look = lib.mkOption {
      type = lib.types.nullOr lib.types.str;
      default = null;
      defaultText = lib.literalMD ''
        `"afterglow"` when `desktop.enable` is on (the profile sets it),
        `null` (nothing themed) otherwise
      '';
      example = "linen";
      apply = lookShipped.migrateName lookCatalog.names;
      description = ''
        One name from `looks`: the declared default look. Moved here
        from `programs.scoot.desktop.look` (breaking): update the path.
        Setting `look = null` explicitly is the opt-out, and themes
        nothing. Each value is a default a value you set in `settings`
        beats per key; the live choice in `<state>/look.json` beats this
        until it changes (see `scoot look sync`).
      '';
    };

    # User-owned look targets, Nix-declared (`scoot/look-targets/<name>/`
    # without the hand-writing): each entry renders the same on-disk
    # `target.toml` plus template that `scoot look apply` reads, parallel
    # to Stylix targets. Named `lookTargets` (not `look.targets`):
    # `programs.scoot.look` is the declared-default string (null or one
    # name from `looks`), and an option cannot be both that value and a
    # parent — so the targets live beside it. The declared look still
    # wins: targets only add rendered files, never look tokens. A sync
    # with any target configured (Nix-declared or hand-written) renders
    # fresh instead of pointing at the catalog render, which was built
    # without the templates (see `scoot look sync`).
    lookTargets = lib.mkOption {
      type = lib.types.attrsOf (
        lib.types.submodule {
          options = {
            template = lib.mkOption {
              type = lib.types.either lib.types.path lib.types.lines;
              example = ../../docs/examples/look-targets/alacritty/colors.tmpl;
              description = ''
                The template the target renders: a path to a template file,
                or the template text itself. Renders with the active look's
                tokens on every apply (see
                site/content/docs/reference/look-targets.md).
              '';
            };

            output = lib.mkOption {
              type = lib.types.str;
              example = "kitty/colors.conf";
              description = ''
                Where the rendered file lands, relative to the config home
                (`kitty/colors.conf`), mirrored under `targets/` in the
                render. Relative and normalized: ASCII only, no `..`, no
                absolute path, no hidden segments, no control characters.
                Anything else fails the evaluation; staying under the config
                home through symlinks stays checked by `scoot look validate`.
              '';
            };

            reload = lib.mkOption {
              type = lib.types.nullOr (
                lib.types.submodule {
                  options = {
                    argv = lib.mkOption {
                      type = lib.types.listOf lib.types.str;
                      example = [
                        "kitty"
                        "@"
                        "set-colors"
                        "--all"
                      ];
                      description = ''
                        The program plus its arguments, run directly (never
                        through a shell) after a successful swap. A bare name
                        on `PATH` or an absolute path. The program shape and
                        control characters stay checked by `scoot look
                        validate`, not at evaluation.
                      '';
                    };

                    timeout_secs = lib.mkOption {
                      type = lib.types.nullOr (lib.types.ints.between 1 300);
                      default = null;
                      example = 10;
                      description = ''
                        How long to wait, in seconds (1 to 300). Null is the
                        tool's 30 s default.
                      '';
                    };
                  };
                }
              );
              default = null;
              example = {
                argv = [
                  "kitty"
                  "@"
                  "set-colors"
                  "--all"
                ];
                timeout_secs = 10;
              };
              description = ''
                The app's live-reload command, run after a successful swap
                with a bounded wait. A reload failure is a note, never a
                rollback. Null renders the file and runs nothing (most
                apps: they reload on file change, on next launch, or by
                hand — see the starter pack docs).
              '';
            };
          };
        }
      );
      default = { };
      example = lib.literalExpression ''
        {
          kitty-colors = {
            template = ./kitty-colors.tmpl;
            output = "kitty/colors.conf";
            reload.argv = [ "kitty" "@" "set-colors" "--all" ];
          };
        }
      '';
      description = ''
        User-owned look targets, Nix-declared: each entry links as a
        directory symlink `scoot/look-targets/<name>` to a store directory
        of regular files (`target.toml` plus the template file named
        `template`), which reads exactly like a hand-written target. Needs
        only `programs.scoot.enable` (no catalog, no profile).
      '';
    };

    # The `scoot-look` binary that renders the catalog at build time:
    # `pkgs.scoot-look` with the flake's overlay, else null. Null keeps
    # the whole catalog side off (no sources, no renders, no declared
    # default, no activation step): a files-only setup manages no looks.
    lookPackage = lib.mkOption {
      type = lib.types.nullOr lib.types.package;
      default = pkgs.scoot-look or null;
      defaultText = lib.literalExpression "pkgs.scoot-look or null";
      example = lib.literalExpression "inputs.scoot.packages.\${pkgs.stdenv.hostPlatform.system}.scoot-look";
      description = ''
        The scoot-look package that renders `looks` at build time. Null
        installs no catalog: `look sync` then has no declared default
        and leaves the live choice alone.
      '';
    };

    # `pkgs.scoot` when the flake's overlay (`overlays.default`) is
    # applied, else null: nothing is guessed, since a `scoot` from anywhere
    # else would silently install someone else's build. The flake wrapper
    # (`homeModules.scoot` in `flake.nix`) fills this with the flake's own build via `mkDefault` on
    # Linux and with null (files only) on Darwin; direct-module users
    # without the overlay set it explicitly (see the `example`), or leave
    # it null for a files-only setup -- the module manages files
    # regardless, and asserts nothing about the package.
    package = lib.mkOption {
      type = lib.types.nullOr lib.types.package;
      default = pkgs.scoot or null;
      defaultText = lib.literalExpression "pkgs.scoot or null";
      example = lib.literalExpression "inputs.scoot.packages.\${pkgs.stdenv.hostPlatform.system}.scoot";
      description = ''
        The scoot package to install. Null means install no binary --
        the module then only manages files.
      '';
    };

    # Free-form TOML value, NOT a typed schema per field -- deliberately.
    # The config moves fast (three tables landed this month); a typed
    # schema goes stale and then lies about what the compositor accepts,
    # while free-form never drifts. `[binds]` is arbitrary keys anyway,
    # so a schema would need an escape hatch exactly where most of the
    # user content lives. Typed options exist only where they carry
    # behavior beyond the file (`enable`, `package`, `configFile`,
    # `sessionScript`, `portals.enable`); everything the compositor
    # reads passes through here verbatim. Field names, types and
    # defaults are documented in site/content/docs/scoot/configure.md, and the worked
    # example in site/content/docs/scoot/configure.md#example-configtoml is pasted from a live
    # `scoot --print-default-config` emission, not hand-written.
    settings = lib.mkOption {
      type = tomlFormat.type;
      default = { };
      example = {
        layout.gap = 8;
        binds = {
          "super+t" = "spawn foot";
          "ctrl+alt+space" = "spawn fuzzel";
        };
        autostart.commands = [ "spawn waybar" ];
      };
      description = ''
        Free-form scoot configuration, rendered verbatim to TOML.
        An empty set renders a valid minimal file (the compositor runs
        on built-in defaults, exactly as with no file at all).
      '';
    };

    settingsFile = lib.mkOption {
      # A path literal passes the type so that the assertion below can
      # say what is wrong with it: it would be copied to the store.
      type = lib.types.nullOr (lib.types.either lib.types.str lib.types.path);
      default = null;
      example = "~/dotfiles/scoot/settings.toml";
      description = ''
        Where `scoot msg set` and the settings window save what you
        choose, in quotes and from `/` or `~/`: a file in your dotfiles,
        so you can commit it. scoot writes it while it runs, so a click
        needs no rebuild, and it makes the file if it is not there.
        Null is `~/.config/scoot/settings.toml`. What `settings` sets
        goes before it, key by key.
      '';
    };

    # Stylix as a source of a look (design section 5): on by default,
    # effective only when Stylix itself is in use (see `stylixPresent`
    # above) and a render binary is on hand. On, the catalog gains a
    # synthesized look named `stylix` (the palette, fonts, sizes,
    # opacity, cursor and image serialized through `scoot-look
    # import-base16`) and the declared default below follows it. No app
    # module reads Stylix: it reaches the desktop only as that look.
    # Nothing here needs Stylix, and nothing changes without it.
    stylix = {
      enable = lib.mkOption {
        type = lib.types.bool;
        default = true;
        description = ''
          Synthesize the `stylix` look from Stylix when it is in use
          (`config.lib.stylix` exists and `stylix.enable` is on) and
          make it the declared default. A value you set in `settings`
          always wins over the look; this only turns the synthesis off.
          Nothing here needs Stylix, and nothing changes without it.
        '';
      };

      # The base the synthesized look extends: what fills every token
      # the palette does not set (the wallpaper when `stylix.image` is
      # unset, the terminal hues and static editor leaves, the night
      # temperature, shape and opacity). Default: `afterglow` with the
      # desktop profile on (the profile's default look), none otherwise. The base resolves through `looks`, so
      # list it there; a custom path leaves the eval-time static
      # leaves inert (the runtime layer still works).
      extends = lib.mkOption {
        type = lib.types.nullOr lib.types.str;
        default = if (cfg.desktop.enable or false) then "afterglow" else null;
        defaultText = lib.literalExpression ''
          "afterglow" when programs.scoot.desktop.enable is on, null otherwise
        '';
        example = "linen";
        # A retired base follows its replacement unless `looks` declares a
        # source of that name (the user's own look).
        apply = lookShipped.migrateName (
          map (entry: entry.name) (
            lookCatalogLib.mkEntries (builtins.filter (item: item != "stylix") cfg.looks)
          )
        );
        description = ''
          The look the synthesized `stylix` look extends. Null extends
          nothing: a standalone look of the Stylix palette alone.
        '';
      };

      # Just the Stylix wallpaper defaults, so a solid-color background
      # stays reachable under Stylix: set this to `false` to leave
      # `stylix.image` out of the synthesized look and choose your own
      # wallpaper color (a `color` you set stands alone) or image. The
      # palette, fonts, cursor and the rest stay Stylix's.
      wallpaper.enable = lib.mkOption {
        type = lib.types.bool;
        default = true;
        description = ''
          Carry `stylix.image` and `stylix.imageScalingMode` into the
          synthesized `stylix` look when theming is on. Set to `false`
          to leave the image out: the look inherits its wallpaper from
          `extends` (or carries a flat background color without one),
          so a `color` you set stands alone.
        '';
      };

      # The shipped-look-shaped theme value for `stylix` (the Stylix
      # palette over the base look's static leaves): what
      # `look-shipped.nix` resolves the `stylix` look to. Internal: set
      # beside the catalog, read by the theme.
      theme = lib.mkOption {
        type = lib.types.nullOr lib.types.attrs;
        internal = true;
        default = lookCatalog.stylixTheme;
        description = ''
          The synthesized theme value for the `stylix` look.
        '';
      };
    };

    # Where the rendered TOML lands, relative to $XDG_CONFIG_HOME
    # (i.e. `xdg.configFile`). Overriding this is the only way to move
    # the config: scoot itself reads a fixed default path unless passed
    # `--config`, and the module does not launch scoot, so a path here
    # that scoot never reads would be a file to nowhere.
    configFile = lib.mkOption {
      type = lib.types.str;
      default = "scoot/config.toml";
      example = "scoot/config.toml";
      description = ''
        Location of the rendered config, relative to $XDG_CONFIG_HOME.
        Keep the default unless you also pass the same path via
        `--config` wherever you launch scoot.
      '';
    };

    # Behavior half of "Starting a session" (see
    # site/content/docs/scoot/index.md#starting-a-session): the config declares the
    # baseline, a script carries ordering/conditionals. When set, this
    # text is written executable beside the config (at
    # `<dirOf configFile>/session.sh` -- `scoot/session.sh` by default);
    # launch it with `scoot -- ~/.config/<that path>` (or exec it from
    # your greetd/startwm entry). On NixOS, the matching half is the
    # NixOS module's `programs.scoot.session.command`: set it to the full
    # `<package>/bin/scoot --tty -- /home/<user>/.config/<that path>`
    # line -- an absolute path, since `Exec=` lines get no shell
    # expansion -- so the greeter entry runs this script instead of the
    # `scoot-session` launcher (see site/content/docs/desktop/login.md#the-greeter, which shows the pairing
    # together). That entry runs without the launcher's session wiring;
    # startup programs that want the wiring belong in `[autostart]`
    # instead. Null writes no file.
    sessionScript = lib.mkOption {
      type = lib.types.nullOr lib.types.lines;
      default = null;
      example = ''
        waybar &
        mako &
        exec foot
      '';
      description = ''
        Session startup script, written executable beside the rendered
        config at `<dirOf configFile>/session.sh` (`scoot/session.sh`
        with the default `configFile`). Launch it with
        `scoot -- ~/.config/scoot/session.sh` for the default (or
        `~/.config/<that path>` after a `configFile` override), or exec
        it from your greetd/startwm entry -- on NixOS, set the NixOS
        module's `programs.scoot.session.command` to the full
        `<package>/bin/scoot --tty -- /home/<user>/.config/<that path>`
        line (an absolute path -- `Exec=` lines get no shell expansion)
        so the login-screen entry runs it instead of the `scoot-session`
        launcher. That entry runs without the launcher's session wiring
        (no `scoot-session.target`, no `graphical-session.target`, no
        activation import: the profile's user units never start there);
        for wired startup programs, use `[autostart]` instead. Null
        writes no file.
      '';
    };

    # scootbg, the wallpaper daemon a `[wallpaper]` section runs. Spelled
    # as in the NixOS module (`programs.scoot.wallpaper.*`), so either side
    # reads like the other.
    wallpaper = {
      # Follows the settings and the catalog: a `[wallpaper]` table is
      # what asks for the binary, and a catalog look with an image
      # needs it for the same reason — the look layer carries the
      # image, and the compositor runs it through scootbg. The catalog
      # half only counts with the profile (without it no catalog
      # installs). Nothing else here needs it.
      enable = lib.mkOption {
        type = lib.types.bool;
        default = hasWallpaper || ((cfg.desktop.enable or false) && lookCatalog.hasWallpaper);
        defaultText = lib.literalExpression ''
          config.programs.scoot.settings ? wallpaper || a catalog look ships an image wallpaper
        '';
        description = ''
          Install `wallpaper.package` and point `settings.wallpaper.command`
          at it (unless you set `command` yourself). On whenever `settings`
          has a `wallpaper` table or a catalog look ships an image. Set it
          to `false` to leave both alone: `[wallpaper]` then runs `scootbg`
          from PATH (a system package, say: the NixOS module's
          `programs.scoot.wallpaper`).
        '';
      };

      # `pkgs.scootbg` with the flake's overlay, else null. The flake
      # wrapper injects the flake's own scootbg on Linux (the same revision
      # as `package`) and null on Darwin, where scootbg does not build: a
      # macOS config that edits a `[wallpaper]` for a Linux box renders it
      # as written, with no `command`, and installs nothing.
      package = lib.mkOption {
        type = lib.types.nullOr lib.types.package;
        default = pkgs.scootbg or null;
        defaultText = lib.literalExpression "pkgs.scootbg or null";
        example = lib.literalExpression "inputs.scoot.packages.\${pkgs.stdenv.hostPlatform.system}.scootbg";
        description = ''
          The scootbg package to install when `wallpaper.enable` is set.
          Null installs nothing and leaves `command` alone.
        '';
      };
    };

    portals = {
      # On by default behind `enable`: `scoot-portals.conf` is inert
      # until a session names `XDG_CURRENT_DESKTOP=scoot` (which the
      # compositor exports to everything it spawns), and the per-user
      # path below is the highest-precedence lookup slot, so installing
      # it changes nothing outside a scoot session. Turn it off if you
      # manage portal backends some other way.
      enable = lib.mkOption {
        type = lib.types.bool;
        default = true;
        description = ''
          Install `scoot-portals.conf` to the per-user
          xdg-desktop-portal lookup path, so ScreenCast/Screenshot
          resolve to the `wlr` backend inside a scoot session.
        '';
      };
    };
  };

  config = lib.mkMerge [
    (lib.mkIf cfg.enable {
      # No assertion that `package` is set: a files-only setup (binary
      # from elsewhere, e.g. a system package) is legitimate, and with
      # defaults this still manages a (minimal, valid) config plus the
      # portals file -- both harmless. `package`'s description states
      # that null installs no binary.

      assertions = [
        {
          assertion =
            let
              table = cfg.settings.wallpaper or null;
              topOk = !(builtins.isAttrs (table.image or null)) || wallpaperImageValid table.image;
              perOk =
                !(builtins.isAttrs (table.output or null))
                || lib.all (per: !(builtins.isAttrs (per.image or null)) || wallpaperImageValid per.image) (
                  builtins.attrValues table.output
                );
            in
            !(builtins.isAttrs table) || (topOk && perOk);
          message = "programs.scoot wallpaper `image` as a set needs string `url` and `hash` (hash as SRI (`sha256-...`) or hex)";
        }
        {
          assertion =
            cfg.settingsFile == null
            || (
              builtins.isString cfg.settingsFile
              && (lib.hasPrefix "/" cfg.settingsFile || lib.hasPrefix "~/" cfg.settingsFile)
              && !(lib.hasPrefix builtins.storeDir cfg.settingsFile)
            );
          message = ''
            programs.scoot.settingsFile must be a path in quotes that begins
            with / or ~/, such as "~/dotfiles/scoot/settings.toml". Without
            the quotes Nix copies the file to its store, where scoot cannot
            save what you choose.
          '';
        }
      ];

      home.packages =
        lib.optional (cfg.package != null) cfg.package
        ++ lib.optional (cfg.wallpaper.enable && cfg.wallpaper.package != null) cfg.wallpaper.package;

      xdg.configFile.${cfg.configFile}.source = configFile;

      xdg.configFile.${scriptPath} = lib.mkIf (cfg.sessionScript != null) {
        executable = true;
        text = "#!/bin/sh\n" + cfg.sessionScript;
      };

      # Per-user slot from portals.conf(5), highest precedence; see
      # resources/scoot-portals.conf for what each backend line means and
      # why. This closes the remainder handed off by the session-environment
      # ticket, which this module now owns.
      xdg.configFile."xdg-desktop-portal/scoot-portals.conf" = lib.mkIf cfg.portals.enable {
        source = ../../resources/scoot-portals.conf;
      };
    })

    # `scoot-session.target` for the user units the profile owns: scoot's
    # own session scope, which every one of them starts in -- and which
    # no other desktop starts, unlike the shared
    # `graphical-session.target` it pulls in (`BindsTo`). The NixOS side
    # installs the same file beside its login entry (its
    # `systemd.user.units` carry it whenever `session.enable` is); this
    # side installs its own copy so a home-manager-only setup -- no
    # launcher, no login entry -- still has the target to start: import
    # `WAYLAND_DISPLAY`, `XDG_CURRENT_DESKTOP` and `XDG_SESSION_TYPE` into
    # the user manager, then `systemctl --user start scoot-session.target`
    # (stopped the same way on the way out; see
    # site/content/docs/desktop/index.md). It is the same file, not
    # a second definition: `xdg.configFile` sources
    # `resources/systemd/user/scoot-session.target` itself -- the bytes
    # the NixOS side installs verbatim -- so the two installs cannot
    # drift (a new directive in the file reaches both). The typed
    # `systemd.user.targets` option would render into that same
    # `systemd/user/scoot-session.target` path with its own INI
    # rendering (lists as duplicate keys, comments dropped), so a
    # hand-written copy there could silently diverge; the raw file is
    # byte-identical by construction. A user file wins over the system
    # one, so both paths stay identical where both are installed.
    # Present whenever a unit below can want it (any slot on, with the
    # profile or standalone); an idle file with nothing wanting it
    # starts nothing.
    (lib.mkIf
      (
        cfg.desktop.enable
        || cfg.desktop.idle.enable
        || cfg.desktop.notifications.enable
        || cfg.desktop.clipboard.enable
        || cfg.desktop.audio.enable
        || cfg.desktop.nightlight.enable
        || cfg.desktop.displays.enable
        || cfg.desktop.automount.enable
        || cfg.desktop.inputMethod.enable
      )
      {
        xdg.configFile."systemd/user/scoot-session.target".source =
          ../../resources/systemd/user/scoot-session.target;
      }
    )

    # The desktop profile's user half. `enable` owns the session-adjacent
    # defaults this side has (the portal config; the session entry and the
    # system packages are the NixOS side's, the bar is the bar module's,
    # which reads this profile). `look` themes the rendered config, each
    # leaf at `mkOptionDefault` so a value the user wrote wins -- the look
    # is the override path (Stylix reaches the desktop only as the
    # synthesized `stylix` look).
    (lib.mkIf cfg.desktop.enable {
      assertions = [
        {
          # A profile for a compositor that is not installed is
          # nonsense; without `enable` there is no session for the
          # profile's daemons to join.
          assertion = cfg.enable;
          message = ''
            programs.scoot.desktop.enable needs programs.scoot.enable:
            the profile themes and serves a scoot session, so scoot itself
            must be installed.
          '';
        }
      ];

      programs.scoot.portals.enable = lib.mkDefault true;
    })

    # The `[xwayland]` knob, in its own element: a nested `mkIf` on the leaf
    # would leave an empty `settings.xwayland` behind when off (the
    # condition empties the value, not the path), which a whole-element
    # gate does not.
    (lib.mkIf (cfg.desktop.enable && cfg.desktop.xwayland.enable) {
      programs.scoot.settings.xwayland.enabled = lib.mkDefault true;
    })

    # The default look, with the profile only: afterglow when enabled
    # without a choice (a value the user sets wins over this default,
    # including an explicit null to theme nothing). One rung above the
    # Stylix source's `mkDefault` (1000) and below the option's own
    # `default = null` (1500): Stylix, when synthesized, beats the
    # profile, and the profile beats nothing chosen. It lives here
    # and on the NixOS side rather than as the option default, so a look
    # never lands without the profile (the refusal below keeps firing
    # then, except for the synthesized `stylix` look, which installs
    # its own catalog).
    (lib.mkIf cfg.desktop.enable {
      programs.scoot.look = lib.mkOverride 1200 "afterglow";
    })

    # The Stylix source, when synthesized: the declared default
    # `stylix` at `mkDefault` (1000), above the profile's `mkOverride
    # 1200` and below the user. Swapping away and back works like any
    # other look; the apps never read Stylix, only this look.
    (lib.mkIf stylixActive {
      programs.scoot.look = lib.mkDefault "stylix";
    })

    # A look without the profile is a silent no-op; refuse it loudly
    # instead (kept outside `desktop.enable` so it still fires then, the
    # way the greeter's assertions sit outside `enable`) — except the
    # synthesized `stylix` look, whose catalog installs without the
    # profile too. The catalog below installs with the profile (or that
    # synthesis) for the same reason.
    (lib.mkIf (cfg.look != null) {
      assertions = [
        {
          assertion = cfg.desktop.enable || (stylixActive && cfg.look == "stylix");
          message = ''
            programs.scoot.look needs programs.scoot.desktop.enable:
            the look is applied by the profile, so the profile must be on.
          '';
        }
        {
          # Unknown here, not at the next activation: a typo fails the
          # evaluation naming the catalog, never a half-applied switch.
          assertion = builtins.elem cfg.look lookCatalog.names;
          message = ''
            programs.scoot.look is `${cfg.look}`, which is not in programs.scoot.looks (${lib.concatStringsSep ", " lookCatalog.names}).
          '';
        }
      ];
    })

    # The bar half lives in the bar module (`nix/modules/scootbar.nix`
    # reads this profile): a set of `programs.scootbar` here would need
    # that module imported, and a conditional set of an undeclared option
    # fails eval whatever the condition is, so the profile never sets
    # across the module boundary.

    # The look catalog: each declared source linked as
    # `~/.local/share/scoot/looks/<name>`, each build-time render as
    # `~/.local/share/scoot/rendered/<name>`, plus the synthesized
    # `stylix` look when Stylix is in use. The link targets the
    # catalog's rendered entry, never a raw store path, so the next
    # generation re-resolves it. Only with the profile (or the Stylix
    # synthesis, which carries its own look) and a render binary:
    # without either, no declaration can win, so nothing is installed
    # and `scoot look sync` stays unmanaged.
    (lib.mkIf ((cfg.desktop.enable || stylixActive) && lookCatalog.sources != null) {
      home.packages = lookCatalog.fontPackages;

      xdg.dataFile = lib.listToAttrs (
        map (entry: {
          name = "scoot/looks/${entry.name}";
          value = {
            # Interpolated, so the source carries string context and
            # home-manager links it as is. A bare path value makes it
            # `builtins.path` a second copy named `hm_<name>`, a store
            # path different from the one the NixOS half links
            # (`ln -s ${entry.src}`), and `scoot look list` then shows
            # every look twice, the second shadowed.
            source = "${entry.src}";
          };
        }) lookCatalog.entries
        ++ map (name: {
          name = "scoot/rendered/${name}";
          value = {
            source = lookCatalog.rendered.${name};
          };
        }) lookCatalog.names
      );

      # The declared default: the name, or an empty file for null (no
      # look layer). `sync` reads this after `linkGeneration`, so it
      # always sees the new generation's declaration.
      xdg.configFile."scoot/look-default".text = if cfg.look == null then "" else cfg.look;

      # The `org/gnome/desktop/interface` key names the merged
      # `dconf.settings` still carry — set by the user or another
      # module, since scoot defines none — so `sync` leaves those to
      # home-manager however the live value reads.
      xdg.configFile."scoot/look-nix-claims".text =
        let
          claimed = builtins.attrNames (config.dconf.settings."org/gnome/desktop/interface" or { });
        in
        lib.concatStringsSep "\n" (map (leaf: "/org/gnome/desktop/interface/${leaf}") claimed);

      # The theme targets opted out, one name per line, so the managed
      # `sync` honors them the way the eval-time theme already does: a
      # `cursor` line renders no cursor keys into the scoot fragment
      # and writes no cursor dconf keys or settings.ini cursor lines;
      # a `fonts` line resolves no font, renders no bar `font` key and
      # writes no `font-name` key, settings.ini font line or
      # fontconfig file. Empty with every target on. `sync` reads this
      # beside the declared default (see `scoot look sync`); a
      # hand-written file works the same with no Nix involved.
      xdg.configFile."scoot/look-nix-targets".text = lib.concatStringsSep "\n" (
        lib.optional (!cfg.desktop.theme.targets.cursor.enable) "cursor"
        ++ lib.optional (!cfg.desktop.theme.targets.fonts.enable) "fonts"
      );

      # The Stylix targets owning a path scoot also themes, one app per
      # line (D14): `scoot look apply` names these as "owned by Stylix's
      # target" instead of pretending the look reached them. Read with
      # the same `or` guards as the synthesis above, so an older Stylix
      # without a target, or no Stylix at all, evaluates to no lines.
      xdg.configFile."scoot/look-stylix-targets".text =
        let
          targets = ((config.stylix or { }).targets or { });
          owned = name: (((targets.${name} or { }).enable or false));
        in
        lib.concatStringsSep "\n" (
          lib.optional (owned "gtk") "gtk"
          ++ lib.optional (owned "qt") "qt"
          ++ lib.optional (owned "foot") "foot"
          ++ lib.optional (owned "mako") "mako"
          ++ lib.optional (owned "fuzzel") "fuzzel"
          ++ lib.optional (owned "swaylock") "swaylock"
          ++ lib.optional (owned "wob") "wob"
          ++ lib.optional (owned "fcitx5") "fcitx5"
          ++ lib.optional (owned "starship") "starship"
          ++ lib.optional (owned "helix") "helix"
          ++ lib.optional (owned "btop") "btop"
        );

      # The rule of section 6.3, after the links and the dconf database
      # land: home-manager's own `dconfSettings` step writes first, so
      # the toolkit step never fights it over a claimed key. Without a
      # binary on hand (a files-only setup whose `scoot` comes from
      # elsewhere), the links above still install and the sync runs
      # whenever a `scoot` is on PATH instead of failing the switch.
      home.activation.scootLookSync = {
        before = [ ];
        after = [
          "linkGeneration"
          "dconfSettings"
        ];
        data =
          if cfg.package != null then
            "${cfg.package}/bin/scoot look sync"
          else
            ''
              if command -v scoot >/dev/null 2>&1; then
                scoot look sync
              else
                echo "scoot-look-sync: no scoot binary on PATH: catalog installed, live choice untouched"
              fi
            '';
      };
    })

    # User-owned look targets, Nix-declared: one directory symlink per
    # target (`scoot/look-targets/<name>` -> a store directory of regular
    # files `target.toml` + `template`), which reads like a hand-written
    # target, so `scoot look apply` reads them with no other change (see
    # the `lookTargets` option). Gated on `enable` alone: targets work
    # with no catalog and no profile, like hand-written ones. A bad name
    # or output fails the evaluation naming the entry; staying under the
    # config home through symlinks stays runtime-checked by
    # `scoot look validate`.
    #
    # Sync note: a sync with any target configured (Nix-declared or
    # hand-written) renders fresh instead of pointing at the catalog
    # render, which was built without the templates — so these stay a
    # repoint only in the no-targets case. The catalog build cannot
    # absorb them: `scoot-look build` renders one look's fragments, and
    # templates render per-user at apply time against the active look.
    (lib.mkIf (cfg.enable && cfg.lookTargets != { }) {
      xdg.configFile = lib.listToAttrs (
        map (
          name:
          let
            target = cfg.lookTargets.${name};
          in
          if builtins.match "[a-z0-9-]{1,32}" name == null then
            throw "programs.scoot.lookTargets `${name}`: names must match [a-z0-9-]{1,32} (the target directory name)"
          else if !targetOutputValid target.output then
            throw "programs.scoot.lookTargets.${name}: output `${target.output}` must be a relative ASCII path under the config home (no `..`, no absolute path, no hidden segments, no control characters)"
          else
            {
              name = "scoot/look-targets/${name}";
              value = {
                source = lookTargetDir name target;
              };
            }
        ) (builtins.attrNames cfg.lookTargets)
      );
    })

    # No app module reads Stylix: the compositor's `[appearance]`,
    # cursor and `[wallpaper]` theming moved into the synthesized
    # `stylix` look above (the catalog and the declared default), which
    # the runtime layer carries. A value set in `settings` still wins
    # per key over any look.
  ];
}
