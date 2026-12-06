# scootui: the shared shell-app crate

`crates/scootui` is the library the shell apps share: pure drawing plus the
Wayland client scaffolding, behind Cargo features so a consumer pays only
for what it links. It holds no app logic: each app owns its state machine
and calls into scootui to draw, read input and serve its socket. Each
feature is described in `crates/scootui/Cargo.toml`, and each app's
`Cargo.toml` names the ones it enables. SVG rasterization is not a scootui
feature: scootlaunch owns it.

## Adding a consumer

Depend with `default-features = false` and name only the features the app
uses (the defaults, `widgets` and `icons`, are the bar's). A feature an app
does not enable must not change its binary: scootbar's `ldd` gate and the
size budgets in the app docs enforce this. New shared drawing goes behind a
new feature, not into the always-on set. Tests use `test-support` plus the
headless `scoot` binary beside the test binary
(`SCOOTLAUNCH_REQUIRE_SCOOT=1` turns the skip into a failure); screenshot
fixtures the docs reproduce are generated in code, never checked in as
binaries.
