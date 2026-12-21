//! A fullscreen or maximized dialog that covers its focused parent takes the
//! parent's focus: what the keyboard, IPC, the top layer and the
//! framebuffer see of it, and the hotplug path that brings such a dialog
//! onto a screen.

use scoot_core::{Action, OutputId, Vertical};
use smithay::reexports::wayland_server::protocol::wl_surface::WlSurface;
use smithay::wayland::seat::WaylandFocus;

use super::*;

impl Fixture {
    /// The surface the seat's keyboard sends keys to.
    fn keyboard_surface(&self) -> Option<WlSurface> {
        self.state
            .seat
            .get_keyboard()
            .expect("a keyboard")
            .current_focus()
            .and_then(|focus| focus.wl_surface().map(|s| s.into_owned()))
    }

    fn surface(&self, index: usize) -> WlSurface {
        self.state.windows[&self.id(index)]
            .wl_surface()
            .expect("a surface")
            .into_owned()
    }

    /// Whether the first output hides its top layer under a fullscreen window.
    fn top_layer_covered(&self) -> bool {
        let output = self
            .state
            .space
            .outputs()
            .next()
            .cloned()
            .expect("an output");
        self.state.covered_by_fullscreen(&output)
    }
}

#[test]
fn a_fullscreen_dialog_over_its_focused_parent_takes_keys_ipc_focus_and_the_top_layer() {
    let mut fixture = Fixture::new();
    let app = fixture.map(Spec::tiled());
    let dialog = fixture.map(Spec::dialog_of(app));
    fixture.act(Action::FocusWindowId(fixture.id(app)));
    assert_eq!(fixture.state.focus, Some(fixture.id(app)));
    assert!(!fixture.top_layer_covered());

    fixture.done(Step::SetFullscreen { window: dialog });
    fixture.done(Step::Draw { window: dialog });
    fixture.settle();
    let id = fixture.id(dialog);
    assert_eq!(fixture.state.focus, Some(id));
    assert_eq!(fixture.state.world.focused_window(), Some(id));
    assert_eq!(fixture.keyboard_surface(), Some(fixture.surface(dialog)));
    let shown = fixture.snapshot(dialog);
    assert!(
        shown.focused && shown.visible && shown.fullscreen,
        "{shown:?}"
    );
    let parent = fixture.snapshot(app);
    assert!(!parent.focused && !parent.visible, "{parent:?}");
    assert_eq!(fixture.state.world.fullscreen_on(OutputId(1)), Some(id));
    assert!(fixture.top_layer_covered(), "the bar's layer hides");
    let pixels = fixture.render();
    assert_eq!(
        pixel(&pixels, 2, 2),
        DIALOG_BGRA,
        "the dialog fills the output"
    );

    // `focus-window-id` naming the parent lands on the dialog.
    fixture.state.handle_request(scoot_ipc::Request::Action(
        scoot_ipc::Action::FocusWindowId {
            id: fixture.id(app).0,
        },
    ));
    fixture.settle();
    assert_eq!(fixture.state.focus, Some(id));
    assert_eq!(fixture.keyboard_surface(), Some(fixture.surface(dialog)));
    fixture.act(Action::ToggleFloatingFocus);
    assert_eq!(
        fixture.state.focus,
        Some(id),
        "toggling comes straight back"
    );

    // Out of fullscreen the dialog keeps the focus, and the parent can have
    // it again.
    fixture.done(Step::UnsetFullscreen { window: dialog });
    fixture.done(Step::Draw { window: dialog });
    fixture.settle();
    assert_eq!(fixture.state.focus, Some(id));
    assert!(!fixture.top_layer_covered());
    fixture.act(Action::FocusWindowId(fixture.id(app)));
    assert_eq!(fixture.state.focus, Some(fixture.id(app)));
}

#[test]
fn a_dialog_maximized_by_a_taskbar_takes_its_parents_focus_and_leaves_the_top_layer() {
    let mut fixture = Fixture::new();
    let app = fixture.map(Spec::tiled());
    let dialog = fixture.map(Spec::dialog_of(app));
    fixture.act(Action::FocusWindowId(fixture.id(app)));
    let id = fixture.id(dialog);
    fixture.act(Action::SetMaximized {
        id,
        maximized: true,
    });
    fixture.done(Step::Draw { window: dialog });
    fixture.settle();
    assert_eq!(fixture.state.focus, Some(id));
    assert_eq!(fixture.keyboard_surface(), Some(fixture.surface(dialog)));
    assert!(fixture.snapshot(dialog).visible);
    assert!(!fixture.snapshot(app).visible);
    assert!(!fixture.top_layer_covered());
}

/// The hotplug path: an output showing its empty workspace is unplugged,
/// and the output adopting its workspaces shows one where a dialog went
/// fullscreen over the window with its focus while nobody could see it.
#[test]
fn unplugging_an_output_onto_a_workspace_whose_dialog_went_fullscreen_unseen_focuses_the_dialog() {
    let mut fixture = Fixture::new();
    crate::compositor::headless::add_output(&mut fixture.state, "headless-2", CANVAS, CANVAS)
        .expect("a second output");
    fixture.settle();
    let (second, area) = fixture
        .state
        .world
        .outputs()
        .into_iter()
        .find(|&(id, _)| id != OutputId(1))
        .expect("two outputs");
    fixture
        .state
        .pointer_move(f64::from(area.x + 20), f64::from(area.y + 20));
    fixture.act(Action::FocusOutput(second));
    let app = fixture.map(Spec::tiled());
    let dialog = fixture.map(Spec::dialog_of(app));
    fixture.act(Action::FocusWindowId(fixture.id(app)));
    for index in [app, dialog] {
        assert_eq!(
            fixture
                .state
                .world
                .window_workspace(fixture.id(index))
                .map(|w| w.0),
            Some(second),
            "both map on the second output"
        );
    }
    fixture.act(Action::FocusWorkspace(Vertical::Down));
    assert_eq!(fixture.state.focus, None, "an empty workspace");
    fixture.done(Step::SetFullscreen { window: dialog });
    fixture.done(Step::Draw { window: dialog });
    fixture.settle();

    assert!(fixture.state.remove_output(second));
    fixture.settle();
    let id = fixture.id(dialog);
    assert_eq!(fixture.state.focus, Some(id));
    assert_eq!(fixture.keyboard_surface(), Some(fixture.surface(dialog)));
    let shown = fixture.snapshot(dialog);
    assert!(shown.visible && shown.fullscreen, "{shown:?}");
    assert!(!fixture.snapshot(app).visible);
}
