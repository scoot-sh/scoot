//! One output: its `wl_output`, and the lock surface covering it
//! (`scootui::auth_screen::surface`: the frame drawn once, the bands over
//! it, the buffers).

use scootui::auth_screen::surface::{Owner, ScreenSurface};
use wayland_client::protocol::wl_output::WlOutput;
use wayland_protocols::ext::session_lock::v1::client::ext_session_lock_surface_v1::ExtSessionLockSurfaceV1;
use wayland_protocols_wlr::output_power_management::v1::client::zwlr_output_power_v1::ZwlrOutputPowerV1;

pub use scootui::auth_screen::surface::{FrameInputs, Size};

/// scootlock, for its surfaces.
pub const OWNER: Owner = Owner {
    name: "scootlock",
    memfd: c"scootlock",
    without: "the compositor's own lock backdrop",
};

/// The lock surface on one output.
pub type LockSurface = ScreenSurface<ExtSessionLockSurfaceV1>;

/// One `wl_output` global.
#[derive(Debug)]
pub struct Output {
    /// The registry name of the global: the key everything is found by.
    pub global: u32,
    pub wl_output: WlOutput,
    /// The output's name (`wl_output.name`, v4), for the backdrop index.
    pub name: Option<String>,
    /// `wl_output.scale`.
    pub scale: i32,
    pub lock: Option<LockSurface>,
    /// Its `zwlr_output_power_v1`, when the compositor offers the
    /// manager: read only, never `set_mode`.
    pub power: Option<ZwlrOutputPowerV1>,
    /// Its panel is on, as far as the compositor says (`power`'s last
    /// `mode`). True without the protocol: nothing says otherwise.
    pub lit: bool,
}
