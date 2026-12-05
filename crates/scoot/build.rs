//! Two jobs: building the `gpu-scanout` libgbm stub (the end of `main`),
//! and, for `--tty`'s `backend_libinput`, locating libinput. Unlike every other
//! pkg-config-based sys crate this project links against (libseat-sys,
//! udev-sys, xkbcommon-sys), `input-sys` (libinput's raw FFI bindings) has
//! no build-script logic of its own to locate libinput's shared library --
//! it only picks which prebuilt bindings to use for the installed version.
//! On NixOS the actual `.so` lives under the package's own `/nix/store`
//! path, which is on no default linker search path, so without this the
//! final link step fails with "cannot find -linput" even though
//! `pkg-config --exists libinput` succeeds. See the `Cargo.toml` comment on
//! the `pkg-config` build-dependency this uses.

// The version label is not set here: it is `scoot_version::VERSION`
// (crates/scoot-version/build_label.rs says why it is a crate of its own).

fn main() {
    // Naming any path scopes cargo's reruns to the paths named, so name
    // both inputs.
    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rerun-if-changed=gbm-stub/gbm_stub.c");
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("linux") {
        return;
    }
    match pkg_config::Config::new().probe("libinput") {
        Ok(library) => {
            for path in library.link_paths {
                println!("cargo:rustc-link-search=native={}", path.display());
            }
        }
        Err(error) => {
            // Don't fail the build over this: without libinput the link step
            // still fails with its own error.
            println!("cargo:warning=could not locate libinput via pkg-config: {error}");
        }
    }

    // The `gpu-scanout` static libgbm stub (`gbm-stub/gbm_stub.c`) satisfies
    // gbm-sys's `-lgbm` without a DT_NEEDED entry, dlopening the real libgbm
    // only when a GBM entry point is called. Gated on the feature so the
    // `--no-default-features` build compiles no C.
    //
    // `static=gbm` must precede the plain `-lgbm` under `--as-needed`, and
    // nothing in cargo/rustc guarantees that order. A flipped order fails
    // loudly (a `DT_NEEDED libgbm` the ldd gate catches), never silently.
    //
    // Linux-only: elsewhere `backend_gbm` cannot link, and a macOS build would
    // need a C compiler for nothing.
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("linux")
        && std::env::var("CARGO_FEATURE_GPU_SCANOUT").is_ok()
    {
        cc::Build::new().file("gbm-stub/gbm_stub.c").compile("gbm");
    }
}
