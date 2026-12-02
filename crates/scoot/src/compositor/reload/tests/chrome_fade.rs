//! The chrome cross-fade through a real reload: which reloads fade, what
//! the reply carries, what a reload mid-fade diffs against and starts
//! from, that the frames stop once the fade lands, and that a lock lands
//! it at once.

use std::time::{Duration, Instant};

use scoot_ipc::{LookFade, Response};

use super::super::LookLayerState;
use super::{
    Fixture, LOOK_FOCUS_A, LOOK_FOCUS_B, applied, field, locker, look_fragment,
    reload_scoped_with_look,
};
use crate::compositor::chrome_fade::Chrome;
use crate::compositor::decorations::{Appearance, Color};
use crate::compositor::test_support::Harness;

/// A look's ring colors plus a fading wallpaper, the way `render_scoot`
/// writes them (a color wallpaper: no image path to resolve).
fn fading(focus: &str, transition: &str) -> String {
    format!("{focus}\n[wallpaper]\ncolor = \"#101010\"\ntransition = \"{transition}\"\n")
}

fn fade_of(response: &Response) -> Option<LookFade> {
    match response {
        Response::Reloaded { fade, .. } => fade.clone(),
        other => panic!("expected a reload report, got {other:?}"),
    }
}

fn hex(text: &str) -> Color {
    Color::parse(text).expect("a parsable color")
}

/// What the session runs: the fade's target mid-fade, else the appearance.
fn running(fixture: &Fixture) -> Chrome {
    fixture.state.chrome_fade.as_ref().map_or_else(
        || Chrome::of(&fixture.state.appearance),
        |fade| fade.target(),
    )
}

#[test]
fn a_look_swap_fades_the_ring_from_what_shows_and_names_its_timing() {
    let mut fixture = Fixture::with_config("");
    reload_scoped_with_look(&mut fixture, &fading(LOOK_FOCUS_A, "fade"), "a", "a");
    // Land the first look's own fade so the swap below starts from it.
    fixture
        .state
        .advance_chrome_fade(Instant::now() + Duration::from_secs(5));
    assert!(fixture.state.chrome_fade.is_none());
    assert_eq!(
        fixture.state.appearance.focus_ring_active_color,
        hex("#FF9A30")
    );

    let response = reload_scoped_with_look(&mut fixture, &fading(LOOK_FOCUS_B, "wipe"), "b", "b");
    assert_eq!(
        fade_of(&response),
        Some(LookFade {
            duration_ms: 500,
            easing: "ease-out".to_owned()
        }),
        "a wipe fades the chrome over the wallpaper's default timing"
    );
    assert!(applied(&response).contains(&field::RING_ACTIVE.to_owned()));
    // On screen: still the old colors, the fade starting from them.
    assert_eq!(
        fixture.state.appearance.focus_ring_active_color,
        hex("#FF9A30")
    );
    assert_eq!(
        running(&fixture).active,
        hex("#3D579A"),
        "the session runs the new look"
    );

    // A frame mid-way shows neither end; the landing frame shows the target.
    let start = Instant::now();
    fixture
        .state
        .advance_chrome_fade(start + Duration::from_millis(150));
    let mid = fixture.state.appearance.focus_ring_active_color;
    assert!(mid != hex("#FF9A30") && mid != hex("#3D579A"), "{mid:?}");
    fixture
        .state
        .advance_chrome_fade(start + Duration::from_secs(1));
    assert!(fixture.state.chrome_fade.is_none());
    assert_eq!(
        fixture.state.appearance.focus_ring_active_color,
        hex("#3D579A")
    );
    assert_eq!(
        fixture.state.appearance.focus_ring_inactive_color,
        hex("#D5D7DD")
    );
}

#[test]
fn frames_run_only_while_the_fade_does() {
    let mut fixture = Fixture::with_config("");
    reload_scoped_with_look(&mut fixture, &fading(LOOK_FOCUS_A, "none"), "a", "a");
    reload_scoped_with_look(&mut fixture, &fading(LOOK_FOCUS_B, "fade"), "b", "b");
    fixture.state.render();
    assert!(fixture.state.chrome_fade.is_some());
    assert!(
        fixture.state.needs_render,
        "a running fade asks for the next frame"
    );
    // Past its end the next frame lands it, and the one after is idle.
    fixture.state.chrome_fade = fixture.state.chrome_fade.take().map(|fade| {
        crate::compositor::chrome_fade::ChromeFade::new(
            Chrome::of(&fixture.state.appearance),
            fade.target(),
            [Color::new(0.0, 0.0, 0.0, 1.0); 2],
            scoot_rt::fade::Fade::new(1, scoot_rt::fade::Easing::Linear).expect("1 ms"),
            Instant::now() - Duration::from_secs(1),
        )
        .expect("a fade")
    });
    fixture.state.render();
    assert!(
        fixture.state.chrome_fade.is_none(),
        "the frame past the end lands it"
    );
    assert_eq!(
        fixture.state.appearance.focus_ring_active_color,
        hex("#3D579A")
    );
    assert!(
        !fixture.state.needs_render,
        "nothing asks for a frame once it landed: the frame timer drops itself"
    );
}

#[test]
fn no_wallpaper_or_none_or_zero_lands_at_once_with_no_fade_in_the_reply() {
    for layer in [
        LOOK_FOCUS_B.to_owned(),
        fading(LOOK_FOCUS_B, "none"),
        format!("{LOOK_FOCUS_B}\n[wallpaper]\ncolor = \"#101010\"\n"),
    ] {
        let mut fixture = Fixture::with_config("");
        reload_scoped_with_look(&mut fixture, LOOK_FOCUS_A, "a", "a");
        let response = reload_scoped_with_look(&mut fixture, &layer, "b", "b");
        assert_eq!(fade_of(&response), None, "{layer}");
        assert!(fixture.state.chrome_fade.is_none(), "{layer}");
        assert_eq!(
            fixture.state.appearance.focus_ring_active_color,
            hex("#3D579A"),
            "{layer}"
        );
    }
}

#[test]
fn a_reload_mid_fade_diffs_against_the_target_and_restarts_from_what_shows() {
    let mut fixture = Fixture::with_config("");
    reload_scoped_with_look(&mut fixture, &fading(LOOK_FOCUS_A, "none"), "a", "a");
    reload_scoped_with_look(&mut fixture, &fading(LOOK_FOCUS_B, "fade"), "b", "b");
    fixture
        .state
        .advance_chrome_fade(Instant::now() + Duration::from_millis(100));
    let shown = Chrome::of(&fixture.state.appearance);

    // The same look again: nothing differs from what the session runs, so
    // nothing reports and the running fade keeps running untouched.
    let again = reload_scoped_with_look(&mut fixture, &fading(LOOK_FOCUS_B, "fade"), "b", "b");
    assert!(applied(&again).is_empty(), "{again:?}");
    assert_eq!(Chrome::of(&fixture.state.appearance), shown);
    assert_eq!(running(&fixture).active, hex("#3D579A"));

    // Back to the first look mid-fade: it fades back from the mix on
    // screen, never from either end.
    let back = reload_scoped_with_look(&mut fixture, &fading(LOOK_FOCUS_A, "fade"), "a2", "a2");
    assert!(
        applied(&back).contains(&field::RING_ACTIVE.to_owned()),
        "{back:?}"
    );
    assert_eq!(
        Chrome::of(&fixture.state.appearance),
        shown,
        "it starts on screen"
    );
    assert_eq!(running(&fixture).active, hex("#FF9A30"));
}

#[test]
fn a_plain_reload_fades_only_when_the_look_itself_changed() {
    let mut fixture = Fixture::with_config("");
    let first = fixture
        .state
        .reload_with_state(LookLayerState::Present(look_fragment(
            &fading(LOOK_FOCUS_A, "fade"),
            "a",
            "a",
        )));
    assert!(
        fade_of(&first).is_some(),
        "a new look layer fades: {first:?}"
    );
    fixture
        .state
        .advance_chrome_fade(Instant::now() + Duration::from_secs(5));

    // The user's own edit, same look: lands at once, as it always did.
    fixture.rewrite("[appearance]\nfocus_ring_active_color = \"#00FF00\"\n");
    let edit = fixture
        .state
        .reload_with_state(LookLayerState::Present(look_fragment(
            &fading(LOOK_FOCUS_A, "fade"),
            "a",
            "a",
        )));
    assert_eq!(fade_of(&edit), None, "{edit:?}");
    assert!(fixture.state.chrome_fade.is_none());
    assert_eq!(
        fixture.state.appearance.focus_ring_active_color,
        hex("#00FF00")
    );
}

#[test]
fn a_locked_session_lands_the_fade_at_once() {
    let mut harness: Harness<(), ()> = Harness::headless(Appearance::default(), super::CANVAS);
    let dir = tempfile::tempdir().expect("a temp dir");
    let path = dir.path().join("config.toml");
    std::fs::write(&path, "").expect("a config file");
    harness.state.config_path = Some(path);
    let client = harness.spawn(locker);
    harness.wait_for_ack(client);
    let deadline = Instant::now() + Duration::from_secs(10);
    while !harness.state.session_lock.is_locked() {
        assert!(Instant::now() < deadline, "the lock never landed");
        harness
            .event_loop
            .dispatch(Some(Duration::from_millis(5)), &mut harness.state)
            .expect("a compositor dispatch");
    }
    harness
        .state
        .reload_scoped_with_state(LookLayerState::Present(look_fragment(
            &fading(LOOK_FOCUS_A, "none"),
            "a",
            "a",
        )));
    harness
        .state
        .reload_scoped_with_state(LookLayerState::Present(look_fragment(
            &fading(LOOK_FOCUS_B, "fade"),
            "b",
            "b",
        )));
    assert!(harness.state.chrome_fade.is_some());
    harness.state.render();
    assert!(
        harness.state.chrome_fade.is_none(),
        "no ring is drawn locked: it lands"
    );
    assert_eq!(
        harness.state.appearance.focus_ring_active_color,
        hex("#3D579A")
    );
}

/// Swapping from a look with a glow to one without fades the glow out with
/// the ring instead of cutting it off at the first frame: mid-fade the
/// drawn strength is between the two, the session already runs 0, and a
/// second identical reload re-reports nothing.
#[test]
fn a_look_swap_fades_the_glow_out_with_the_ring() {
    let mut fixture = Fixture::with_config("");
    let glowing = format!("{LOOK_FOCUS_A}focus_ring_glow = 0.35\n");
    reload_scoped_with_look(&mut fixture, &fading(&glowing, "fade"), "a", "a");
    fixture
        .state
        .advance_chrome_fade(Instant::now() + Duration::from_secs(5));
    assert_eq!(fixture.state.appearance.focus_ring_glow, 0.35);

    let response = reload_scoped_with_look(&mut fixture, &fading(LOOK_FOCUS_B, "fade"), "b", "b");
    assert!(
        applied(&response).contains(&field::RING_GLOW.to_owned()),
        "{response:?}"
    );
    assert!(fade_of(&response).is_some());
    assert_eq!(
        fixture.state.appearance.focus_ring_glow, 0.35,
        "the first frame starts from the glow on screen"
    );
    assert_eq!(running(&fixture).glow, 0.0, "the session runs the new look");

    let start = Instant::now();
    fixture
        .state
        .advance_chrome_fade(start + Duration::from_millis(150));
    let mid = fixture.state.appearance.focus_ring_glow;
    assert!(mid > 0.0 && mid < 0.35, "mid-fade glow {mid}");

    let again = reload_scoped_with_look(&mut fixture, &fading(LOOK_FOCUS_B, "fade"), "b", "b");
    assert!(
        !applied(&again).contains(&field::RING_GLOW.to_owned()),
        "a reload mid-fade diffs the glow against the target: {again:?}"
    );

    fixture
        .state
        .advance_chrome_fade(start + Duration::from_secs(5));
    assert!(fixture.state.chrome_fade.is_none());
    assert_eq!(fixture.state.appearance.focus_ring_glow, 0.0);
}
