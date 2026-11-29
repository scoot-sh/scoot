//! Sets `SCOOT_BUILD_VERSION`, which `src/lib.rs` exports as `VERSION`
//! (`build_label.rs` says how it is worked out).

#[path = "build_label.rs"]
mod build_label;

fn main() {
    build_label::emit();
}
