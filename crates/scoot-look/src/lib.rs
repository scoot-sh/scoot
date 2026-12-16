//! `scoot-look`: the look format as a pure crate.
//!
//! A look is a directory with a `look.toml` of tokens; this crate parses,
//! validates (keys *and* values) and renders per-app fragments from it.
//! Pure by contract (design section 3.3): no Wayland, no fontconfig, no
//! image decoder, no process spawning. It builds on macOS beside
//! `scoot-core`, and nothing in it needs Nix.
//!
//! # Nix and non-Nix paths
//!
//! The same source tree serves both. A plain binary install (tagged-release
//! tarball, `install.sh`, a distro package) carries its catalog as
//! directories of plain files and renders them with the `scoot-look`
//! binary in this crate; a Nix install renders the same sources at build
//! time with the same binary. Listing, previewing, applying, switching and
//! authoring looks never require Nix: Nix is one way to render and install
//! the catalog, never the only way.
//!
//! Catalog order (both paths): user-looks, installed-looks, home-manager,
//! system, shipped. Origin is by directory ([`Origin`]); only the lookup of
//! those directories differs between a Nix and a non-Nix box, and that
//! lookup lives in the caller, not here.
//!
//! # Pipeline
//!
//! 1. [`parse_look_toml`](schema::parse_look_toml) parses one file, refusing
//!    unknown keys, grammar violations, non-allowlisted `[apps.<app>]` keys
//!    and per-key value mismatches: there is no unvalidated path.
//! 2. [`validate_for_origin`](schema::validate_for_origin) adds the
//!    origin-dependent rules; [`validate_apps_allowlist`](allowlist::validate_apps_allowlist)
//!    re-checks the allowlist by name over already-parsed tables.
//! 3. [`resolve`] follows `extends` over source looks only.
//! 4. [`check`](contrast::check) measures contrast, refusing or warning by
//!    origin.
//! 5. [`render_scoot`](render::render_scoot),
//!    [`render_bar`](render::render_bar), [`render_gtk3_css`](render::render_gtk3_css),
//!    [`render_gtk4_css`](render::render_gtk4_css),
//!    [`render_qt_scheme`](render::render_qt_scheme),
//!    [`render_qt6ct_conf`](render::render_qt6ct_conf),
//!    [`render_gtk_ini`](render::render_gtk_ini),
//!    [`render_foot`](render::render_foot) and
//!    [`render_fontconfig`](render::render_fontconfig) emit the
//!    first-party, toolkit and foot fragments from the resolved look
//!    plus [`RenderInputs`](render::RenderInputs), [`render_greet`](render::render_greet)
//!    emits the login-screen fragment scootgreet reads at system build
//!    time (never live), and
//!    [`leaves`] renders the third-party daemon leaves (mako, wob, the
//!    fcitx5 classic UI theme, the night light).
//!
//! [`import_base16`](import::import_base16) maps a base16 or base24 scheme
//! to a source look's `look.toml` (design section 5.3): the plain-install
//! source of palettes, pure like the rest here.
//!
//! [`catalog`] discovers the source looks on any box, in the search order
//! above: the same discovery behind `scoot look list` and the bar's looks
//! picker, so the two can never disagree about what the catalog holds.
//!
//! [`state`] is the per-session state (`<state>/look.json` plus the `look`
//! link): the state-dir rule scoot and scootbar share (scootbg takes no
//! look state), the record (with the toolkit half: `toolkit` and the last
//! `color-scheme` the tool wrote), the link repair the compositor runs at
//! startup, the seed a private session copies at startup, and the lock
//! every writer takes for the `scoot look apply` tool.
//!
//! [`app_color`] is the color each app carries across the desktop (its
//! notification tile and wash, its launcher tile and selected row): one
//! stable hue per app name, searched per look to a lightness that reads.
//!
//! [`mix`] mixes two colors in OKLab: each step of the cross-fade the
//! window chrome and the bar run beside the wallpaper on a look change.
//!
//! [`retired`] maps the names of looks retired from the shipped catalog to
//! the shipped looks that replaced them.
//!
//! [`sun`] is the solar position behind `scoot look auto --sun`: sunrise and
//! sunset for a place and an instant, polar day and night included.
//!
//! The effectful checks live in the caller: fonts through their carrier,
//! the wallpaper through `scootbg check-image`, the fragments through the
//! apps' own strict parsers.

pub mod allowlist;
pub mod app_color;
pub mod avatar_color;
pub mod catalog;
pub mod contrast;
pub mod from_image;
pub mod grammar;
pub mod import;
pub mod ladder;
pub mod leaf_path;
pub mod leaves;
pub mod mix;
pub mod render;
pub mod resolve;
pub mod resolved;
pub mod retired;
pub mod scene;
pub mod schema;
pub mod shadow;
// Test and tooling support (the docs site's copies), not part of the look
// format: hidden from the docs, never read by the apps at run time.
#[doc(hidden)]
pub mod site_export;
pub mod state;
pub mod static_leaves;
pub mod sun;
pub mod targets;

pub use allowlist::{
    ValueKind, allows, check_app_value, is_wallpaper_override_key, validate_apps_allowlist,
    value_kind,
};
pub use contrast::{ContrastPair, ContrastReport, check as check_contrast, format_ratio};
pub use grammar::GrammarError;
pub use import::{ImportOptions, import_base16};
pub use leaf_path::{locate_leaf, wallpaper_file_error, wallpaper_files_errors};
pub use leaves::{
    render_fcitx5_theme, render_leaf_files, render_mako, render_nightlight, render_wob,
};
pub use render::{
    BAR_RADIUS_LIMIT, RenderInputs, font_desc, gtk_theme_name, parse_kv_config, qt_argb,
    qt_argb_soft, qt_style_name, render_bar, render_fontconfig, render_foot, render_foot_legacy,
    render_fuzzel, render_greet, render_gtk_ini, render_gtk3_css, render_gtk4_css, render_json,
    render_launch, render_notify, render_qt_scheme, render_qt6ct_conf, render_scoot,
    render_swaylock, ring_active_color, ring_inactive_color, source_hash,
};
pub use resolve::resolve;
pub use resolved::ResolvedLook;
pub use schema::{Origin, RawLook, check_name_matches_dir, parse_look_toml, validate_for_origin};
pub use static_leaves::{STATIC_LEAVES, StaticKind, StaticLeaf, check_static_leaf, leaf_for};
pub use targets::{
    DEFAULT_RELOAD_TIMEOUT_SECS, MAX_RELOAD_ARGV, MAX_TEMPLATE_BYTES, RawTarget, Reload,
    check_name_matches_dir as check_target_name_matches_dir, check_target_path, parse_target_toml,
    reload_timeout, render_template, target_tokens, tokens_for_target,
};
