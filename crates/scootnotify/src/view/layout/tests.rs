//! The stack geometry's tests: card order, caps, wrap, hit areas.

use ab_glyph::{FontArc, FontVec};
use scootui::text::Text;

use super::*;
use crate::bus::hints::Urgency;
use crate::bus::notify::Action;
use crate::config::{Anchor, Config};
use crate::look::Look;
use crate::model::expiry::Clock;
use crate::model::store::{Icon, Notification};
use crate::view::clock::Wall;

fn text() -> Text {
    Text::new(FontArc::new(
        FontVec::try_from_vec(scootui::testfont::build()).unwrap(),
    ))
}

fn note(id: u32, app: &str, summary: &str, body: &str) -> Notification {
    Notification {
        id,
        app_name: app.to_owned(),
        sender: ":1.1".to_owned(),
        icon: Icon::None,
        image: Icon::None,
        summary: summary.to_owned(),
        body: body.to_owned(),
        plain_body: body.to_owned(),
        actions: Vec::new(),
        urgency: Urgency::Normal,
        category: String::new(),
        desktop_entry: String::new(),
        transient: false,
        resident: false,
        keep_history: true,
        output: None,
        value: None,
        seq: u64::from(id),
        timeout_ms: Some(10_000),
        created_ms: 1_000,
        shown_ms: None,
        origin: Vec::new(),
        clock: Clock::waiting(),
    }
}

#[test]
fn newest_is_on_top_and_oldest_below() {
    let text = text();
    let config = Config::default();
    let first = note(1, "a", "first", "one");
    let second = note(2, "b", "second", "two");
    let stack = layout(&[&first, &second], &config, &text, 13.0, 2_000);
    assert_eq!(stack.cards.len(), 2);
    assert_eq!(stack.cards[0].id, 2);
    assert_eq!(stack.cards[1].id, 1);
    assert!(stack.cards[0].rect.y < stack.cards[1].rect.y);
    assert_eq!(stack.hidden, 0);
    // Two live cards: the pill offers Clear all, with nothing hidden.
    let pill = stack.pill.as_ref().expect("two cards have a pill");
    assert!(pill.more.is_empty());
}

#[test]
fn past_max_visible_a_pill_covers_the_rest() {
    let text = text();
    let config = Config {
        max_visible: 2,
        ..Config::default()
    };
    let notes: Vec<Notification> = (1..=4).map(|id| note(id, "a", "s", "b")).collect();
    let refs: Vec<&Notification> = notes.iter().collect();
    let stack = layout(&refs, &config, &text, 13.0, 2_000);
    assert_eq!(stack.cards.len(), 2);
    assert_eq!(stack.cards[0].id, 4);
    assert_eq!(stack.hidden, 2);
    assert_eq!(
        stack.pill.as_ref().map(|pill| pill.more.as_str()),
        Some("2 more · ")
    );
    assert!(stack.height > stack.cards[1].rect.y + stack.cards[1].rect.height);
}

#[test]
fn the_input_region_is_the_cards_union() {
    let text = text();
    let config = Config::default();
    let first = note(1, "a", "first", "one");
    let second = note(2, "b", "second", "two");
    let stack = layout(&[&first, &second], &config, &text, 13.0, 2_000);
    assert_eq!(stack.input.len(), 3);
    assert_eq!(stack.input[0], stack.cards[0].rect);
    assert_eq!(stack.input[1], stack.cards[1].rect);
    assert_eq!(
        Some(stack.input[2]),
        stack.pill.as_ref().map(|pill| pill.rect)
    );
    // The gap between the cards is in neither rectangle.
    let gap_y = stack.cards[0].rect.y + stack.cards[0].rect.height;
    assert!(gap_y < stack.cards[1].rect.y);
}

#[test]
fn a_long_body_wraps_and_ellipsizes() {
    let text = text();
    let config = Config {
        body_lines: 2,
        ..Config::default()
    };
    let body = "word ".repeat(200);
    let single = note(1, "a", "s", &body);
    let stack = layout(&[&single], &config, &text, 13.0, 2_000);
    assert_eq!(stack.cards.len(), 1);
    assert_eq!(stack.cards[0].body.len(), 2);
    let last = stack.cards[0].body.last().unwrap();
    let tail: String = last.runs.iter().map(|run| run.text.as_str()).collect();
    assert!(tail.ends_with('…'), "{tail:?}");
}

#[test]
fn the_summary_caps_at_two_lines() {
    let text = text();
    let config = Config::default();
    let summary = "word ".repeat(200);
    let single = note(1, "a", &summary, "b");
    let stack = layout(&[&single], &config, &text, 13.0, 2_000);
    assert_eq!(stack.cards[0].summary.len(), 2);
}

#[test]
fn the_header_names_the_app_and_fixes_the_time() {
    let text = text();
    let config = Config {
        time_style: crate::config::TimeStyle::Absolute,
        ..Config::default()
    };
    let single = note(1, "mail", "s", "b");
    let early = layout(&[&single], &config, &text, 13.0, 2_000);
    let late = layout(&[&single], &config, &text, 13.0, 2_000_000);
    let words = |line: &Line| {
        line.runs
            .iter()
            .map(|run| run.text.as_str())
            .collect::<String>()
    };
    let created = single.created_ms;
    let want = crate::view::clock::Wall::utc().label(created, 2_000);
    assert_eq!(words(&early.cards[0].app), format!("mail · {want}"));
    // Absolute: a later layout the same day writes the same time (nothing
    // ticks, nothing goes stale).
    assert_eq!(words(&late.cards[0].app), format!("mail · {want}"));
}

#[test]
fn buttons_show_four_and_never_default() {
    let text = text();
    let config = Config::default();
    let mut single = note(1, "a", "s", "b");
    single.actions = (0..6)
        .map(|i| Action {
            key: if i == 0 {
                "default".to_owned()
            } else {
                format!("a{i}")
            },
            label: format!("Action {i}"),
        })
        .collect();
    let stack = layout(&[&single], &config, &text, 13.0, 2_000);
    assert_eq!(stack.cards[0].buttons.len(), 4);
    assert!(stack.cards[0].buttons.iter().all(|b| b.key != "default"));
    assert_eq!(stack.cards[0].buttons[0].key, "a1");
}

#[test]
fn an_empty_stack_has_no_size() {
    let text = text();
    let config = Config::default();
    let stack = layout(&[], &config, &text, 13.0, 2_000);
    assert_eq!((stack.width, stack.height), (400, 0));
    assert!(stack.cards.is_empty() && stack.input.is_empty());
}

fn busy_stack() -> Stack {
    let font = text();
    let mut rich = note(
        2,
        "mail",
        "Subject line",
        "A body that wraps around a few times over",
    );
    rich.value = Some(40);
    rich.actions = vec![
        Action {
            key: "open".to_owned(),
            label: "Open".to_owned(),
        },
        Action {
            key: "later".to_owned(),
            label: "Later".to_owned(),
        },
    ];
    let plain = note(1, "chat", "Hello", "World");
    layout(&[&plain, &rich], &Config::default(), &font, 13.0, 2_000)
}

#[test]
fn an_inset_stack_is_the_same_stack_moved_by_the_pad() {
    let bare = busy_stack();
    assert!(bare.pad.is_zero());
    let pad = Pad {
        top: 8,
        right: 12,
        bottom: 16,
        left: 20,
    };
    let padded = inset(bare.clone(), pad);
    assert_eq!(padded.pad, pad);
    assert_eq!(padded.width, bare.width + 32);
    assert_eq!(padded.height, bare.height + 24);
    assert_eq!(padded.cards.len(), bare.cards.len());
    let moved = |rect: Rect| Rect {
        x: rect.x + 20,
        y: rect.y + 8,
        ..rect
    };
    for (was, now) in bare.cards.iter().zip(&padded.cards) {
        assert_eq!(now.rect, moved(was.rect));
        assert_eq!(now.progress_bar, was.progress_bar.map(moved));
        assert_eq!(
            now.capsule.map(|capsule| capsule.ring),
            was.capsule.map(|capsule| moved(capsule.ring))
        );
        assert_eq!(now.id, was.id);
        for (a, b) in was.buttons.iter().zip(&now.buttons) {
            assert_eq!(b.rect, moved(a.rect));
            assert_eq!(b.label, a.label);
        }
        let lines = |card: &Card| -> Vec<Line> {
            card.summary
                .iter()
                .chain([&card.app, &card.go])
                .chain(&card.body)
                .cloned()
                .collect()
        };
        for (a, b) in lines(was).iter().zip(&lines(now)) {
            assert_eq!((b.x, b.baseline), (a.x + 20, a.baseline + 8));
            assert_eq!(b.runs, a.runs);
        }
    }
    // The shadow band clicks through: the input region is the cards and
    // the pill, moved with them.
    assert_eq!(
        padded.input,
        padded
            .cards
            .iter()
            .map(|card| card.rect)
            .chain(padded.pill.as_ref().map(|pill| pill.rect))
            .collect::<Vec<_>>()
    );
    assert_eq!(
        padded.pill.as_ref().map(|pill| pill.rect),
        bare.pill.as_ref().map(|pill| moved(pill.rect))
    );
    for (was, now) in bare.cards.iter().zip(&padded.cards) {
        assert_eq!(now.close, moved(was.close));
        assert_eq!(now.icon, moved(was.icon));
    }
    for card in &padded.cards {
        assert!(card.rect.x + card.rect.width + pad.right <= padded.width);
        assert!(card.rect.y + card.rect.height + pad.bottom <= padded.height);
    }
}

#[test]
fn no_pad_and_no_cards_change_nothing() {
    let bare = busy_stack();
    assert_eq!(inset(bare.clone(), Pad::ZERO), bare);
    let font = text();
    let empty = layout(&[], &Config::default(), &font, 13.0, 0);
    let pad = Pad {
        top: 5,
        right: 5,
        bottom: 5,
        left: 5,
    };
    let still_empty = inset(empty.clone(), pad);
    assert_eq!(still_empty, empty);
    assert_eq!(
        still_empty.height, 0,
        "an empty stack hides, not a padded blank"
    );
}

fn with_actions(mut n: Notification, labels: &[&str]) -> Notification {
    n.actions = labels
        .iter()
        .enumerate()
        .map(|(i, label)| Action {
            key: format!("k{i}"),
            label: (*label).to_owned(),
        })
        .collect();
    n
}

#[test]
fn the_wash_card_puts_the_tile_left_the_text_beside_it_and_the_meta_line_last() {
    let text = text();
    let config = Config {
        time_style: crate::config::TimeStyle::Absolute,
        ..Config::default()
    };
    let single = note(1, "mail", "s", "b");
    let stack = layout(&[&single], &config, &text, 13.0, 2_000);
    let card = &stack.cards[0];
    let top = card.rect.y + config.border_px + PAD;
    let content_x = config.border_px + PAD;
    assert_eq!(
        card.icon,
        Rect {
            x: content_x,
            y: top,
            width: TILE_PX,
            height: TILE_PX
        }
    );
    let text_x = i64::from(content_x + TILE_PX + TILE_GAP);
    assert_eq!(card.summary[0].x, text_x);
    assert!(card.summary[0].baseline > i64::from(top));
    let meta: String = card.app.runs.iter().map(|run| run.text.as_str()).collect();
    let want = format!(
        "mail · {}",
        crate::view::clock::Wall::utc().label(single.created_ms, 2_000)
    );
    assert_eq!(meta, want);
    assert_eq!(card.app.x, text_x);
    assert!(card.app.baseline > card.body.last().unwrap().baseline);
    let go: String = card.go.runs.iter().map(|run| run.text.as_str()).collect();
    // The test font has neither an arrow nor a guillemet: the plain one.
    assert_eq!(go, "Go to mail >");
    assert_eq!(
        (card.go.x, card.go.baseline),
        (card.app.x, card.app.baseline)
    );
    assert_eq!(
        card.close,
        Rect {
            x: config.width_px - config.border_px - CLOSE_INSET - CLOSE_PX,
            y: card.rect.y + config.border_px + CLOSE_INSET,
            width: CLOSE_PX,
            height: CLOSE_PX
        }
    );
    assert!(card.rect.height >= TILE_PX + 2 * (PAD + config.border_px));
    assert_ne!(card.lifted, card.fill);
}

#[test]
fn a_long_app_name_ellipsizes_before_the_time() {
    let text = text();
    let long = note(1, &"x".repeat(400), "s", "b");
    let stack = layout(&[&long], &Config::default(), &text, 13.0, 2_000);
    let card = &stack.cards[0];
    // The name gives way; the time after it stays whole.
    let name = &card.app.runs[0].text;
    assert!(name.ends_with('…'), "{name}");
    assert_eq!(card.app.runs[1].text, " · now");
    let meta: String = card.app.runs.iter().map(|run| run.text.as_str()).collect();
    assert!(text.measure(None, &meta, meta_em(13.0)) <= 400);
}

#[test]
fn the_pill_shows_under_two_or_more_and_counts_the_hidden() {
    let text = text();
    let config = Config {
        max_visible: 2,
        ..Config::default()
    };
    let notes: Vec<Notification> = (1..=5).map(|id| note(id, "a", "s", "b")).collect();
    let refs: Vec<&Notification> = notes.iter().collect();
    let one = layout(&refs[..1], &config, &text, 13.0, 2_000);
    assert!(one.pill.is_none());
    assert_eq!(one.height, one.cards[0].rect.height);
    // Two shown, none hidden: Clear all alone.
    let two = layout(&refs[..2], &config, &text, 13.0, 2_000);
    assert_eq!(two.pill.as_ref().map(|p| p.more.as_str()), Some(""));
    let five = layout(&refs, &config, &text, 13.0, 2_000);
    let pill = five.pill.as_ref().unwrap();
    assert_eq!(pill.more, "3 more · ");
    let last = &five.cards[1].rect;
    assert_eq!(pill.rect.y, last.y + last.height + GAP);
    assert_eq!(pill.rect.height, PILL_H);
    assert_eq!(five.height, pill.rect.y + PILL_H);
    // On the anchored side: right by default.
    assert_eq!(pill.rect.x + pill.rect.width, five.width);
    let left = layout(
        &refs,
        &Config {
            anchor: Anchor::BottomLeft,
            ..config.clone()
        },
        &text,
        13.0,
        2_000,
    );
    assert_eq!(left.pill.as_ref().unwrap().rect.x, 0);
}

#[test]
fn buttons_take_their_labels_width_or_share_the_row() {
    let text = text();
    let config = Config::default();
    let short = with_actions(note(1, "a", "s", "b"), &["Open", "Copy path"]);
    let stack = layout(&[&short], &config, &text, 13.0, 2_000);
    let buttons = &stack.cards[0].buttons;
    assert_eq!(buttons.len(), 2);
    for button in buttons {
        let want = text.measure(None, &button.label, button_em(13.0)) + 2 * BUTTON_PAD_X;
        assert_eq!(button.rect.width, want, "{}", button.label);
        assert_eq!(button.rect.height, BUTTON_H);
    }
    assert_eq!(
        buttons[1].rect.x,
        buttons[0].rect.x + buttons[0].rect.width + BUTTON_GAP
    );
    // Labels too long for one row: an equal share each, ellipsized, inside
    // the content.
    let long_label = "word ".repeat(40);
    let long = with_actions(
        note(1, "a", "s", "b"),
        &[&long_label, &long_label, &long_label, &long_label],
    );
    let stack = layout(&[&long], &config, &text, 13.0, 2_000);
    let buttons = &stack.cards[0].buttons;
    assert_eq!(buttons.len(), 4);
    let widths: Vec<u32> = buttons.iter().map(|b| b.rect.width).collect();
    assert!(widths.windows(2).all(|w| w[0] == w[1]), "{widths:?}");
    let last = buttons.last().unwrap();
    assert!(last.rect.x + last.rect.width <= config.width_px - config.border_px - PAD);
    assert!(buttons.iter().all(|b| b.label.ends_with('…')));
}

#[test]
fn a_critical_card_wears_urgent_and_a_warning_tile() {
    let text = text();
    let mut critical = note(1, "upower", "Battery low", "5%");
    critical.urgency = Urgency::Critical;
    let look = Look::default();
    let stack = layout_styled(
        &[&critical],
        &Config::default(),
        &text,
        13.0,
        2_000,
        &look,
        &Wall::utc(),
    );
    let card = &stack.cards[0];
    assert_eq!(card.tile, '!');
    assert_eq!(card.accent.fill, look.theme.urgent);
}

#[test]
fn app_accents_follow_the_look_switch() {
    let text = text();
    let single = note(1, "firefox", "s", "b");
    let on = Look::default();
    let off = Look {
        app_accent: false,
        ..Look::default()
    };
    let lay = |look: &Look| {
        layout_styled(
            &[&single],
            &Config::default(),
            &text,
            13.0,
            2_000,
            look,
            &Wall::utc(),
        )
    };
    let own = scootui::app_color::app_accent("firefox", on.surface, on.theme.foreground).unwrap();
    assert_eq!(lay(&on).cards[0].accent, own);
    assert_eq!(lay(&off).cards[0].accent.fill, off.theme.accent);
    // The first button's tint is the accent on the ladder over the surface.
    let card = &lay(&on).cards[0];
    let ladder = on.ladder();
    assert_eq!(
        card.primary.0,
        on.surface.mix(own.fill, ladder.selected.alpha)
    );
    assert_ne!(card.primary.0, card.primary.1);
}

#[test]
fn a_tiny_or_huge_config_never_overflows() {
    let text = text();
    let busy = with_actions(
        note(1, &"n".repeat(300), &"s".repeat(300), &"b ".repeat(2000)),
        &["a", "b", "c", "d"],
    );
    for width_px in [10, 11, 40, 1024] {
        for border_px in [0, 8] {
            let config = Config {
                width_px,
                border_px,
                ..Config::default()
            };
            let stack = layout(&[&busy, &busy], &config, &text, 13.0, 2_000);
            for card in &stack.cards {
                assert!(card.close.x + card.close.width <= stack.width);
                for button in &card.buttons {
                    assert!(button.rect.width >= 1);
                }
            }
            assert!(
                stack
                    .pill
                    .as_ref()
                    .is_none_or(|pill| pill.rect.x + pill.rect.width <= stack.width)
            );
        }
    }
}

/// The time part of a card's meta line ("" when said by the card above).
fn time_of(card: &Card) -> String {
    card.app
        .runs
        .get(1)
        .map(|run| run.text.trim_start_matches(" · ").to_owned())
        .unwrap_or_default()
}

#[test]
fn relative_times_are_said_once_and_the_stack_knows_when_they_change() {
    let text = text();
    let config = Config::default();
    let mut a = note(1, "a", "s", "b");
    let mut b = note(2, "b", "s", "b");
    let mut c = note(3, "c", "s", "b");
    a.created_ms = 10_000;
    b.created_ms = 20_000;
    c.created_ms = 200_000;
    // Seen at 30 s: a and b are "now", c (from the future) too.
    let stack = layout(&[&a, &b], &config, &text, 13.0, 30_000);
    assert_eq!(time_of(&stack.cards[0]), "now");
    assert_eq!(
        time_of(&stack.cards[1]),
        "",
        "the same label twice is said once"
    );
    assert_eq!(stack.cards[1].time_label, "now");
    // The earliest change: a turns "1m" at 70 s.
    assert_eq!(stack.relabel_ms, Some(70_000));
    // At 100 s: b is 1m (newest, first), a is 1m too (blank).
    let stack = layout(&[&a, &b], &config, &text, 13.0, 100_000);
    assert_eq!(time_of(&stack.cards[0]), "1m");
    assert_eq!(time_of(&stack.cards[1]), "");
    // A different label after a blank one is drawn again.
    let stack = layout(&[&a, &b, &c], &config, &text, 13.0, 100_000);
    let times: Vec<String> = stack.cards.iter().map(time_of).collect();
    assert_eq!(times, ["now", "1m", ""]);
    // Absolute times never ask for a wake.
    let absolute = Config {
        time_style: crate::config::TimeStyle::Absolute,
        ..Config::default()
    };
    assert_eq!(
        layout(&[&a], &absolute, &text, 13.0, 30_000).relabel_ms,
        None
    );
    // An hour on, the label is the clock time and nothing ticks.
    let late = layout(&[&a], &config, &text, 13.0, 10_000 + 3_600_000);
    assert_eq!(late.relabel_ms, None);
}

#[test]
fn an_image_takes_the_right_of_the_text_and_holds_the_card_open() {
    let text = text();
    let config = Config::default();
    let plain = note(
        1,
        "app",
        "a summary long enough to wrap onto a second line somewhere",
        "b",
    );
    let mut pictured = plain.clone();
    pictured.image = crate::model::store::Icon::Path("/p.png".to_owned());
    let without = layout(&[&plain], &config, &text, 13.0, 2_000);
    let with = layout(&[&pictured], &config, &text, 13.0, 2_000);
    let card = &with.cards[0];
    let image = card.image.expect("an image slot");
    let content_right = config.width_px - config.border_px - PAD;
    assert_eq!((image.width, image.height), (IMAGE_PX, IMAGE_PX));
    assert_eq!(image.x + image.width, content_right);
    assert!(image.y >= card.close.y + CLOSE_PX);
    // The text stops a gap short of it.
    assert!(card.summary.iter().all(|line| {
        let width: u32 = line
            .runs
            .iter()
            .map(|run| {
                text.measure_face(
                    None,
                    &run.text,
                    13.0,
                    run_face(
                        run.bold,
                        run.italic,
                        scootui::text::Face::weight(crate::look::style::DEFAULT_TITLE_WEIGHT),
                    ),
                )
            })
            .sum();
        line.x as u32 + width <= image.x - IMAGE_GAP + 2
    }));
    assert!(card.rect.y + card.rect.height >= image.y + image.height + PAD);
    assert!(without.cards[0].image.is_none());
}

/// The image has its own column: the action row follows the body by the
/// same gap with or without it, and the card is as tall as the taller of
/// the text and the image, never the two stacked.
#[test]
fn an_image_never_pushes_the_action_row_down() {
    let text = text();
    let config = Config::default();
    let mut plain = note(
        1,
        "scoot",
        "Screenshot of column 3 saved",
        "~/Pictures/scoot/column-3.png",
    );
    plain.actions = vec![
        Action {
            key: "open".to_owned(),
            label: "Open".to_owned(),
        },
        Action {
            key: "copy".to_owned(),
            label: "Copy path".to_owned(),
        },
    ];
    let mut pictured = plain.clone();
    pictured.image = crate::model::store::Icon::Path("/p.png".to_owned());
    let body_m = Metrics::of(&text, 13.0);
    for note in [&plain, &pictured] {
        let card = layout(&[note], &config, &text, 13.0, 2_000).cards[0].clone();
        let body_bottom =
            card.body.last().unwrap().baseline as u32 - body_m.line_baseline() + body_m.line_h;
        assert_eq!(
            card.buttons[0].rect.y,
            body_bottom + BUTTON_ABOVE,
            "with image: {}",
            card.image.is_some()
        );
        if let Some(image) = card.image {
            // Beside the text, not below it: the image ends above the meta line.
            assert!(image.y + image.height <= card.app.baseline as u32);
            assert!(
                image.x
                    >= card.buttons.last().unwrap().rect.x
                        + card.buttons.last().unwrap().rect.width
            );
        }
    }
    let a = layout(&[&plain], &config, &text, 13.0, 2_000).cards[0]
        .rect
        .height;
    let b = layout(&[&pictured], &config, &text, 13.0, 2_000).cards[0]
        .rect
        .height;
    assert_eq!(
        a, b,
        "a short image beside three rows of text adds no height"
    );
}

/// Label changes a few seconds apart share one wake (the latest of them);
/// one further away waits for its own. k cards that arrived together wake
/// about once a minute, not k times.
#[test]
fn label_changes_a_few_seconds_apart_share_one_wake() {
    assert_eq!(snap_relabel(&[]), None);
    assert_eq!(snap_relabel(&[70_000]), Some(70_000));
    assert_eq!(snap_relabel(&[72_000, 70_000, 74_500]), Some(74_500));
    assert_eq!(
        snap_relabel(&[70_000, 70_000 + RELABEL_SNAP_MS + 1]),
        Some(70_000),
        "past the snap, the later one gets its own wake"
    );
    assert_eq!(snap_relabel(&[u64::MAX, u64::MAX - 1]), Some(u64::MAX));
    // Through layout: three cards created within 3 s relabel once.
    let text = text();
    let config = Config::default();
    let notes: Vec<Notification> = (0..3u32)
        .map(|i| {
            let mut n = note(i + 1, "foot", "Build", "done");
            n.created_ms = 10_000 + u64::from(i) * 1_500;
            n
        })
        .collect();
    let live: Vec<&Notification> = notes.iter().collect();
    let stack = layout(&live, &config, &text, 13.0, 20_000);
    assert_eq!(
        stack.relabel_ms,
        Some(73_000),
        "one wake at the last 'now' → '1m'"
    );
}

/// A card keys its app color on the `desktop-entry` hint, else the app
/// name: Files (`org.gnome.Nautilus`) and VS Code (`code`) read the
/// colors their launcher rows and windows read.
#[test]
fn a_card_keys_its_color_on_its_desktop_entry() {
    assert_eq!(
        identity("org.gnome.Nautilus", "Files"),
        "org.gnome.Nautilus"
    );
    assert_eq!(identity("", "Files"), "Files");
    assert_eq!(identity("  ", "Files"), "Files");
    let look = Look::default();
    let accent =
        |key: &str| scootui::app_color::app_accent(key, look.surface, look.theme.foreground);
    assert_eq!(
        accent(identity("org.gnome.Nautilus", "Files")),
        accent("nautilus")
    );
    assert_eq!(accent(identity("code", "Code")), accent("code.desktop"));
}

/// The plain body's fast wrap is the general wrap's lines, runs and
/// baselines: spaces, hard newlines, over-long words, wide characters,
/// truncation at the last line.
#[test]
fn a_plain_body_wraps_as_the_general_wrap_does() {
    let text = text();
    let span = |source: &str| crate::markup::Span {
        text: source.to_owned(),
        bold: false,
        italic: false,
        underline: false,
    };
    for source in [
        "A body long enough to wrap onto a second line of the panel",
        "one two three four five six seven eight nine ten",
        "averyverylongwordthatdoesnotfitanywhereatall",
        "  leading spaces and  double  spaces  ",
        "first line\nsecond line\n\nfourth",
        "日本語のテキストは折り返します",
        "",
        "\n\n",
    ] {
        for max_width in [8u32, 40, 120, 400] {
            for max_lines in [1usize, 2, 3] {
                let dispatched = wrap_spans(
                    &[span(source)],
                    &text,
                    13.0,
                    max_width,
                    max_lines,
                    4,
                    5,
                    11,
                    16,
                    0.0,
                    Face::BOLD,
                );
                let general = wrap_spans_general(
                    &[span(source)],
                    &text,
                    13.0,
                    max_width,
                    max_lines,
                    4,
                    5,
                    11,
                    16,
                    0.0,
                    Face::BOLD,
                );
                assert_eq!(dispatched, general, "{source:?} {max_width} {max_lines}");
                // The fast path itself, where the dispatch takes it.
                if !source.chars().any(char::is_control) {
                    let plain = wrap_plain(
                        source,
                        &text,
                        13.0,
                        max_width,
                        max_lines,
                        4,
                        5,
                        11,
                        16,
                        0.0,
                        Face::BOLD,
                    );
                    assert_eq!(plain, general, "{source:?} {max_width} {max_lines}");
                }
            }
        }
    }
}

#[test]
fn the_tether_plan_is_pinned_for_the_lab() {
    // The same fixture the lab's signature test reads, so the two plans
    // stay one.
    let fixture: serde_json::Value = serde_json::from_str(include_str!(
        "../../../../../lab/tests/fixtures/tether-plan.json"
    ))
    .unwrap();
    let metrics = &fixture["metrics"];
    assert_eq!(metrics["cell"], TETHER_CELL);
    assert_eq!(metrics["height"], TETHER_H);
    assert_eq!(metrics["gap"], TETHER_GAP);
    assert_eq!(metrics["min_cell"], TETHER_MIN_CELL);
    assert_eq!(metrics["max_cells"], TETHER_MAX_CELLS);
    assert_eq!(metrics["hint"], TETHER_HINT);
    assert_eq!(metrics["above"], TETHER_ABOVE);
    assert_eq!(metrics["radius"], TETHER_RADIUS);
    for case in fixture["cases"].as_array().unwrap() {
        let columns = case["columns"].as_u64().unwrap() as u32;
        let column = case["column"].as_u64().unwrap() as u32;
        let available = case["available"].as_u64().unwrap() as u32;
        let plan = tether_plan(columns, column, available);
        assert_eq!(plan.first, case["first"].as_u64().unwrap() as u32, "{case}");
        assert_eq!(plan.count, case["count"].as_u64().unwrap() as u32, "{case}");
        assert_eq!(plan.cell, case["cell"].as_u64().unwrap() as u32, "{case}");
        assert_eq!(
            plan.more_left,
            case["more_left"].as_bool().unwrap(),
            "{case}"
        );
        assert_eq!(
            plan.more_right,
            case["more_right"].as_bool().unwrap(),
            "{case}"
        );
    }
}

#[test]
fn the_tether_adds_a_row_to_its_card_alone() {
    let text = text();
    let config = Config::default();
    let first = note(1, "a", "first", "one");
    let second = note(2, "b", "second", "two");
    let plain = layout(&[&first, &second], &config, &text, 13.0, 2_000);
    let tethered = layout_with_tether(
        &[&first, &second],
        &config,
        &text,
        13.0,
        2_000,
        &Look::default(),
        &Wall::utc(),
        Some(Tether {
            card: 1,
            column: 2,
            columns: 3,
        }),
    );
    assert!(tethered.cards[1].tether.is_some(), "card 1 carries it");
    assert!(tethered.cards[0].tether.is_none(), "card 2 does not");
    let row = tethered.cards[1].tether.as_ref().unwrap();
    assert_eq!(row.cells.len(), 3);
    assert_eq!(row.lit, 1);
    assert!(row.left.is_none() && row.right.is_none());
    // Below the meta line, at the text column, left to right.
    let base = &plain.cards[1];
    assert!(row.cells[0].y >= base.app.baseline as u32);
    assert!(row.cells[0].x > base.rect.x);
    assert!(row.cells.windows(2).all(|pair| pair[0].x < pair[1].x));
    assert!(row.cells.iter().all(|cell| cell.height == TETHER_H));
    // The row is inside the card, and the card grew by exactly its height
    // plus the space above.
    let card = &tethered.cards[1];
    let last = row.cells.last().unwrap();
    assert!(last.y + last.height < card.rect.y + card.rect.height);
    assert_eq!(card.rect.height, base.rect.height + TETHER_ABOVE + TETHER_H);
}

#[test]
fn a_tether_with_no_column_or_card_draws_nothing() {
    let text = text();
    let config = Config::default();
    let note = note(1, "a", "first", "one");
    for tether in [
        Tether {
            card: 99,
            column: 2,
            columns: 3,
        },
        Tether {
            card: 1,
            column: 0,
            columns: 3,
        },
        Tether {
            card: 1,
            column: 2,
            columns: 0,
        },
        Tether {
            card: 1,
            column: 4,
            columns: 3,
        },
    ] {
        let stack = layout_with_tether(
            &[&note],
            &config,
            &text,
            13.0,
            2_000,
            &Look::default(),
            &Wall::utc(),
            Some(tether),
        );
        assert!(stack.cards[0].tether.is_none(), "{tether:?}");
    }
}

#[test]
fn the_tether_moves_with_its_card() {
    let text = text();
    let config = Config::default();
    let note = note(1, "a", "first", "one");
    let stack = layout_with_tether(
        &[&note],
        &config,
        &text,
        13.0,
        2_000,
        &Look::default(),
        &Wall::utc(),
        Some(Tether {
            card: 1,
            column: 2,
            columns: 3,
        }),
    );
    let card = &stack.cards[0];
    let row = card.tether.as_ref().unwrap();
    let moved = card.translated(5, 7);
    let moved_row = moved.tether.as_ref().unwrap();
    assert_eq!(moved_row.lit, row.lit);
    for (before, after) in row.cells.iter().zip(&moved_row.cells) {
        assert_eq!(after.x, before.x - 5);
        assert_eq!(after.y, before.y - 7);
    }
}

#[test]
fn a_long_tether_clips_around_its_source_with_hints() {
    let text = text();
    let config = Config::default();
    let note = note(1, "a", "first", "one");
    let stack = layout_with_tether(
        &[&note],
        &config,
        &text,
        13.0,
        2_000,
        &Look::default(),
        &Wall::utc(),
        Some(Tether {
            card: 1,
            column: 100,
            columns: 100,
        }),
    );
    let row = stack.cards[0].tether.as_ref().unwrap();
    assert_eq!(row.cells.len(), TETHER_MAX_CELLS as usize);
    assert_eq!(row.lit, row.cells.len() - 1, "the source is the last cell");
    assert!(row.left.is_some(), "columns clipped on the left");
    assert!(row.right.is_none(), "nothing past the source");
    let left = row.left.unwrap();
    assert!(left.x < row.cells[0].x);
}

#[test]
fn a_mid_window_source_lights_its_own_cell() {
    let text = text();
    let config = Config::default();
    let note = note(1, "a", "first", "one");
    let stack = layout_with_tether(
        &[&note],
        &config,
        &text,
        13.0,
        2_000,
        &Look::default(),
        &Wall::utc(),
        Some(Tether {
            card: 1,
            column: 50,
            columns: 100,
        }),
    );
    let row = stack.cards[0].tether.as_ref().expect("the tether row");
    assert_eq!(row.cells.len(), TETHER_MAX_CELLS as usize);
    // The 50th column (index 49) is the 13th cell of the window that starts
    // at index 37, not the window's last cell: the clamp must not hide a
    // dropped `first`.
    assert_eq!(row.cells[12].x, row.cells[row.lit].x);
    assert_eq!(row.lit, 12);
    assert!(row.left.is_some() && row.right.is_some());
}

#[test]
fn an_image_card_keeps_the_tether_out_of_the_image() {
    let text = text();
    let config = Config::default();
    let mut note = note(1, "a", "first", "one");
    note.image = Icon::Name("icon".to_owned());
    let stack = layout_with_tether(
        &[&note],
        &config,
        &text,
        13.0,
        2_000,
        &Look::default(),
        &Wall::utc(),
        Some(Tether {
            card: 1,
            column: 6,
            columns: 11,
        }),
    );
    let card = &stack.cards[0];
    let image = card.image.expect("the image keeps its column");
    let row = card.tether.as_ref().expect("the tether row");
    let last = row.cells.last().unwrap();
    assert!(
        last.x + last.width <= image.x,
        "cells stop before the image column: {last:?} vs {image:?}"
    );
}

/// A notification whose latest update carries `value` is the one-row
/// capsule: the tile, one summary line and the ring, no body, no meta line
/// and no progress bar.
#[test]
fn a_progress_hint_lays_out_a_capsule() {
    let text = text();
    let config = Config::default();
    let mut build = note(1, "foot", "cargo build --release", "Compiling 212 of 336");
    build.value = Some(63);
    let stack = layout(&[&build], &config, &text, 13.0, 2_000);
    let card = &stack.cards[0];
    let capsule = card.capsule.expect("a capsule");
    assert_eq!(capsule.value, 63);
    assert_eq!(
        card.rect.height,
        2 * config.border_px + 2 * CAPSULE_PAD + CAPSULE_TILE,
        "one row, the tile and the pad"
    );
    assert_eq!(card.icon.width, CAPSULE_TILE);
    assert_eq!(card.summary.len(), 1);
    assert!(card.body.is_empty());
    assert!(card.progress.is_none() && card.progress_bar.is_none());
    // The ring is inside the card, on the tile's row, left of the close
    // box.
    let ring = capsule.ring;
    assert_eq!((ring.width, ring.height), (CAPSULE_RING, CAPSULE_RING));
    assert_eq!(
        ring.y,
        card.rect.y + config.border_px + CAPSULE_PAD + (CAPSULE_TILE - CAPSULE_RING) / 2
    );
    assert!(ring.x + ring.width < card.close.x);
    assert!(ring.x > card.icon.x + card.icon.width);
    // The ring's room comes out of the summary's line, whose first run
    // starts left of it.
    assert!(card.summary[0].x < i64::from(ring.x));
    // No meta line: nothing to draw, and nothing the next card's time
    // could be deduplicated against.
    assert!(card.app.runs.iter().all(|run| run.text.is_empty()));
    assert!(card.go.runs.iter().all(|run| run.text.is_empty()));
}

/// A capsule's buttons are still there, one row under the line, and the
/// card closes a pad below them: a running task can still be cancelled.
#[test]
fn a_capsules_actions_stay_reachable() {
    let text = text();
    let config = Config::default();
    let mut build = note(1, "foot", "cargo build --release", "Compiling");
    build.value = Some(63);
    build.actions = vec![Action {
        key: "cancel".to_owned(),
        label: "Cancel".to_owned(),
    }];
    let stack = layout(&[&build], &config, &text, 13.0, 2_000);
    let card = &stack.cards[0];
    assert!(card.capsule.is_some());
    let button = &card.buttons[0];
    assert_eq!(
        card.rect.height,
        2 * config.border_px + 2 * CAPSULE_PAD + CAPSULE_TILE + BUTTON_ABOVE + BUTTON_H
    );
    assert!(button.rect.y >= card.rect.y + config.border_px + CAPSULE_PAD + CAPSULE_TILE);
    assert!(button.rect.y + button.rect.height <= card.rect.y + card.rect.height - CAPSULE_PAD);
    assert_eq!(
        button.rect.x,
        card.icon.x + CAPSULE_TILE + CAPSULE_GAP,
        "the row starts in the text column"
    );
}

/// The close box and the source tether still land on a capsule: the close
/// in the corner, the map as a row under the line.
#[test]
fn a_capsule_keeps_the_close_and_the_tether() {
    let text = text();
    let config = Config::default();
    let mut build = note(1, "foot", "cargo build --release", "Compiling");
    build.value = Some(63);
    let stack = layout_with_tether(
        &[&build],
        &config,
        &text,
        13.0,
        2_000,
        &Look::default(),
        &Wall::utc(),
        Some(Tether {
            card: 1,
            column: 2,
            columns: 3,
        }),
    );
    let card = &stack.cards[0];
    assert!(card.capsule.is_some());
    assert!(
        card.close.x > card.rect.x
            && card.close.x + card.close.width <= card.rect.x + card.rect.width
    );
    assert!(
        card.close.y >= card.rect.y
            && card.close.y + card.close.height <= card.rect.y + card.rect.height
    );
    let row = card.tether.as_ref().expect("the tether row");
    assert_eq!(row.cells.len(), 3);
    let first = row.cells[0];
    assert!(first.y >= card.rect.y + config.border_px + CAPSULE_PAD + CAPSULE_TILE);
    assert_eq!(
        card.rect.height,
        2 * config.border_px + 2 * CAPSULE_PAD + CAPSULE_TILE + TETHER_ABOVE + TETHER_H
    );
}

/// A burst of progress updates keeps the same capsule rectangle: only the
/// ring (and the summary) change, so nothing restacks.
#[test]
fn progress_updates_keep_the_capsule_rect() {
    let text = text();
    let config = Config::default();
    let mut build = note(1, "foot", "cargo build --release", "Compiling");
    build.value = Some(10);
    let a = layout(&[&build], &config, &text, 13.0, 2_000);
    build.value = Some(64);
    let b = layout(&[&build], &config, &text, 13.0, 2_000);
    assert_eq!(a.cards[0].rect, b.cards[0].rect);
    assert_eq!(a.cards[0].capsule.map(|c| c.value), Some(10));
    assert_eq!(b.cards[0].capsule.map(|c| c.value), Some(64));
}

/// Without a progress hint the card stays a card.
#[test]
fn no_progress_hint_keeps_the_full_card() {
    let text = text();
    let config = Config::default();
    let done = note(1, "foot", "Build finished", "0 warnings · 1m 12s");
    let stack = layout(&[&done], &config, &text, 13.0, 2_000);
    let card = &stack.cards[0];
    assert!(card.capsule.is_none());
    assert!(!card.body.is_empty());
    assert!(card.app.runs.iter().any(|run| !run.text.is_empty()));
    assert!(card.progress.is_none() && card.progress_bar.is_none());
    assert!(card.rect.height > 2 * config.border_px + 2 * CAPSULE_PAD + CAPSULE_TILE);
}

/// A critical card keeps its full shape and its progress bar: the message,
/// the "!" tile and the urgent ring are never hidden behind a pill.
#[test]
fn a_critical_progress_hint_stays_a_full_card() {
    let text = text();
    let config = Config::default();
    let mut critical = note(
        1,
        "UPower",
        "Battery at 6%",
        "Suspending at 5%. Plug in now.",
    );
    critical.value = Some(6);
    critical.urgency = Urgency::Critical;
    let stack = layout(&[&critical], &config, &text, 13.0, 2_000);
    let card = &stack.cards[0];
    assert!(card.capsule.is_none());
    assert!(card.progress_bar.is_some());
    assert_eq!(card.progress, Some(6));
    assert_eq!(card.tile, '!');
    assert_eq!(card.inks.ring, Look::default().theme.urgent);
}

/// A progress hint arriving on a card that was already a card (a replace
/// that adds `value`) shrinks it into the capsule, and the next update
/// without one grows it back.
#[test]
fn a_value_arriving_on_a_card_turns_it_into_a_capsule() {
    let text = text();
    let config = Config::default();
    let mut task = note(1, "foot", "cargo build --release", "Compiling");
    let card = layout(&[&task], &config, &text, 13.0, 2_000);
    assert!(card.cards[0].capsule.is_none());
    task.value = Some(12);
    let capsule = layout(&[&task], &config, &text, 13.0, 2_000);
    assert!(capsule.cards[0].capsule.is_some());
    assert!(capsule.cards[0].rect.height < card.cards[0].rect.height);
    task.value = None;
    let back = layout(&[&task], &config, &text, 13.0, 2_000);
    assert!(back.cards[0].capsule.is_none());
    assert_eq!(back.cards[0].rect, card.cards[0].rect);
}

/// A capsule between cards is a shorter row, never an overlap: the next
/// card starts a gap under it.
#[test]
fn a_capsule_between_cards_keeps_the_stack_apart() {
    let text = text();
    let config = Config::default();
    let mut build = note(2, "foot", "cargo build", "Compiling");
    build.value = Some(50);
    let chat = note(1, "chat", "Hello", "World");
    let stack = layout(&[&chat, &build], &config, &text, 13.0, 2_000);
    assert!(stack.cards[0].capsule.is_some());
    assert!(stack.cards[1].capsule.is_none());
    assert!(stack.cards[1].rect.y >= stack.cards[0].rect.y + stack.cards[0].rect.height);
    assert_eq!(stack.cards[1].rect.y, stack.cards[0].rect.height + GAP);
}

/// A capsule shows no time, so it neither dedupes nor hides the time of
/// the card under it.
#[test]
fn a_capsule_does_not_suppress_the_next_cards_time() {
    let text = text();
    let config = Config::default();
    let mut build = note(2, "foot", "cargo build", "Compiling");
    build.value = Some(50);
    let chat = note(1, "chat", "Hello", "World");
    let stack = layout(&[&chat, &build], &config, &text, 13.0, 2_000);
    let below = &stack.cards[1];
    assert!(below.capsule.is_none());
    assert!(
        below.app.runs[1].text.contains("now"),
        "the card under the capsule still says when: {:?}",
        below.app.runs
    );
}

/// A capsule has only its line, so an empty summary borrows the body's first
/// line of text, and with no body either, the app's name.
#[test]
fn a_capsule_with_no_summary_says_the_bodys_first_line() {
    let text = text();
    for (body, want) in [
        (
            "\n<b>Downloading</b> ubuntu.iso\nfrom a mirror",
            "Downloading ubuntu.iso",
        ),
        ("", "foot"),
        ("<b></b>\n  ", "foot"),
    ] {
        let mut get = note(1, "foot", "  ", body);
        get.value = Some(41);
        let stack = layout(&[&get], &Config::default(), &text, 13.0, 2_000);
        let said: String = stack.cards[0].summary[0]
            .runs
            .iter()
            .map(|run| run.text.as_str())
            .collect();
        assert_eq!(said, want, "{body:?}");
        assert!(stack.cards[0].body.is_empty());
    }
}

/// A capsule draws no time, so its age never wakes the loop to relabel.
#[test]
fn a_capsule_schedules_no_time_label_wake() {
    let text = text();
    let config = Config::default();
    let mut build = note(1, "foot", "cargo build", "Compiling");
    assert!(
        layout(&[&build], &config, &text, 13.0, 2_000)
            .relabel_ms
            .is_some()
    );
    build.value = Some(50);
    assert_eq!(
        layout(&[&build], &config, &text, 13.0, 2_000).relabel_ms,
        None
    );
}

/// Each wrapped line's text.
fn said(lines: &[Line]) -> Vec<String> {
    lines
        .iter()
        .map(|line| line.runs.iter().map(|run| run.text.as_str()).collect())
        .collect()
}

/// `body` parsed and wrapped as a card's body is, wide enough that only
/// its newlines can break it.
fn wrapped(body: &str, max_lines: usize) -> Vec<Line> {
    wrap_spans(
        &crate::markup::parse(body),
        &text(),
        13.0,
        4_000,
        max_lines,
        4,
        5,
        11,
        16,
        0.0,
        Face::BOLD,
    )
}

#[test]
fn a_newline_breaks_the_line() {
    let lines = wrapped("a\nb", 5);
    assert_eq!(said(&lines), ["a", "b"]);
    assert_eq!(lines[0].baseline, 16);
    assert_eq!(lines[1].baseline, 32);
}

/// A body has few lines to spend, and a blank one must neither take one
/// nor end the text.
#[test]
fn blank_lines_are_skipped() {
    for body in [
        "a\n\nb",
        "a\n \t \nb",
        "\n\na\nb\n\n",
        "a  \n  b  \n",
        "a<b>\n</b>\nb",
        "a&#10;&#10;b",
    ] {
        assert_eq!(said(&wrapped(body, 5)), ["a", "b"], "{body:?}");
    }
    for body in ["\n", "\n\n\n", " \n \n", "\n\n ", "\n \t"] {
        assert!(wrapped(body, 5).is_empty(), "{body:?}");
    }
}

#[test]
fn text_past_the_last_line_is_an_ellipsis() {
    assert_eq!(said(&wrapped("a\nb\nc", 2)), ["a", "b…"]);
    assert_eq!(said(&wrapped("a\n\nc", 1)), ["a…"]);
    assert_eq!(said(&wrapped("a\nb\n\n \n", 2)), ["a", "b"]);
    assert_eq!(said(&wrapped("a\n\n", 1)), ["a"]);
}

#[test]
fn a_style_spans_the_newline_inside_it() {
    let lines = wrapped("<b>one\ntwo</b> three", 5);
    assert_eq!(said(&lines), ["one", "two three"]);
    assert!(lines[0].runs[0].bold);
    assert!(lines[1].runs[0].bold);
    assert!(!lines[1].runs[1].bold);
}

#[test]
fn a_cards_body_takes_a_line_per_newline() {
    let text = text();
    let config = Config::default();
    let one = note(1, "a", "s", "one");
    let two = note(1, "a", "s", "one\ntwo");
    let one = layout(&[&one], &config, &text, 13.0, 2_000);
    let two = layout(&[&two], &config, &text, 13.0, 2_000);
    let card = &two.cards[0];
    assert_eq!(said(&card.body), ["one", "two"]);
    let step = card.body[1].baseline - card.body[0].baseline;
    assert_eq!(i64::from(card.rect.height - one.cards[0].rect.height), step);
}

/// The spec's summary is one line: a newline in it is a space, not a break
/// and not two words run together.
#[test]
fn a_newline_in_a_summary_is_a_space() {
    let text = text();
    let config = Config::default();
    let mut note = note(1, "a", "one\ntwo", "");
    for value in [None, Some(40)] {
        note.value = value;
        let stack = layout(&[&note], &config, &text, 13.0, 2_000);
        assert_eq!(said(&stack.cards[0].summary), ["one two"], "{value:?}");
    }
}

/// `body` wrapped in a box `width` px wide.
fn wrapped_in(body: &str, width: u32, max_lines: usize) -> Vec<Line> {
    wrapped_with(&text(), body, width, max_lines)
}

/// [`wrapped_in`] with the text's font built once.
fn wrapped_with(text: &Text, body: &str, width: u32, max_lines: usize) -> Vec<Line> {
    wrap_spans(
        &crate::markup::parse(body),
        text,
        13.0,
        width,
        max_lines,
        4,
        5,
        11,
        16,
        0.0,
        Face::BOLD,
    )
}

/// A width that holds a space but not the space and a `W`.
fn narrower_than_space_and_w() -> u32 {
    let text = text();
    let both = text.advance(' ', 13.0) + text.advance('W', 13.0);
    both.round() as u32 - 1
}

/// Whether any run of `lines` draws a character.
fn draws_something(lines: &[Line]) -> bool {
    lines
        .iter()
        .any(|line| line.runs.iter().any(|run| !run.text.is_empty()))
}

/// A leading space was the line's only break opportunity, so a
/// first word wider than the line cut the line before it: nothing drew.
#[test]
fn a_leading_space_does_not_hide_a_word_wider_than_the_line() {
    let width = narrower_than_space_and_w();
    // The plain path, and the general path (a newline sends it there).
    for body in [" Wb.b", "\tWb.b", "  Wb.b", " Wb.b\n", "\n Wb.b", " W\nb"] {
        for max_lines in [1, 2, 5] {
            let lines = wrapped_in(body, width, max_lines);
            assert!(draws_something(&lines), "{body:?} in {max_lines} lines");
        }
    }
    // Free lines show the word whole, hard-broken, with no blank line first.
    let lines = wrapped_in(" Wb.b", width, 5);
    assert!(!said(&lines)[0].trim().is_empty(), "{:?}", said(&lines));
    assert_eq!(said(&lines).concat(), "Wb.b");
    // The last line says it is cut.
    let lines = wrapped_in(" Wb.b", width, 1);
    assert!(said(&lines)[0].ends_with('…'), "{:?}", said(&lines));
}

/// The fuzz behind the test above: every short body over an alphabet of words,
/// spaces and breaks, in boxes from the ellipsis's width up: a body with
/// text draws text or an ellipsis, in no more than the lines it has, and
/// the wrap ends.
#[test]
fn a_body_with_text_always_draws_text_or_an_ellipsis() {
    let alphabet = ['W', 'b', '.', ' ', '\t', '\n', '\r', '\u{85}'];
    let text = text();
    let ellipsis = text.measure(None, "…", 13.0);
    let w = text.advance('W', 13.0).round() as u32;
    let widths = [
        ellipsis,
        ellipsis + w / 2,
        w + 1,
        2 * w,
        narrower_than_space_and_w(),
    ];
    let mut body = String::new();
    let mut checked = 0u32;
    for len in 1..=5u32 {
        for n in 0..(alphabet.len() as u32).pow(len) {
            body.clear();
            let mut rest = n;
            for _ in 0..len {
                body.push(alphabet[(rest % alphabet.len() as u32) as usize]);
                rest /= alphabet.len() as u32;
            }
            if !body.contains(['W', 'b', '.']) {
                continue;
            }
            for width in widths {
                for max_lines in [1usize, 2, 3] {
                    let lines = wrapped_with(&text, &body, width, max_lines);
                    assert!(lines.len() <= max_lines, "{body:?} {width} {max_lines}");
                    assert!(
                        draws_something(&lines),
                        "{body:?} in {width} px, {max_lines} lines drew nothing"
                    );
                    checked += 1;
                }
            }
        }
    }
    assert!(checked > 100_000, "{checked}");
}

/// The line-break controls other than \n joined two words.
const BREAKS: [char; 5] = ['\n', '\r', '\x0b', '\x0c', '\u{85}'];

#[test]
fn every_line_break_control_breaks_a_body() {
    for c in BREAKS {
        assert_eq!(said(&wrapped(&format!("a{c}b"), 5)), ["a", "b"], "{c:?}");
        assert_eq!(said(&wrapped(&format!("a{c}{c}b"), 5)), ["a", "b"], "{c:?}");
        assert_eq!(said(&wrapped(&format!("a {c} b"), 5)), ["a", "b"], "{c:?}");
        assert_eq!(said(&wrapped(&format!("{c}a{c}"), 5)), ["a"], "{c:?}");
        assert_eq!(
            said(&wrapped(&format!("a{c}b{c}c"), 2)),
            ["a", "b…"],
            "{c:?}"
        );
        assert!(wrapped(&format!("{c}{c} {c}"), 5).is_empty(), "{c:?}");
    }
    // CRLF is one break, not two lines, and mixes with the rest.
    assert_eq!(said(&wrapped("a\r\nb", 5)), ["a", "b"]);
    assert_eq!(said(&wrapped("a\r\n\r\nb\n\rc", 5)), ["a", "b", "c"]);
    assert_eq!(said(&wrapped("<b>a\rb</b>", 5)), ["a", "b"]);
    assert_eq!(said(&wrapped("a&#13;b&#12;c", 5)), ["a", "b", "c"]);
}

/// A space-like character that is not a break stays text, as it always
/// did: a line of non-breaking spaces is a line.
#[test]
fn other_whitespace_is_not_a_break() {
    assert_eq!(said(&wrapped("a\u{a0}b", 5)), ["a\u{a0}b"]);
    assert_eq!(said(&wrapped("\u{a0}\na", 5)), ["\u{a0}", "a"]);
    assert_eq!(said(&wrapped("\u{3000}\na", 5)), ["\u{3000}", "a"]);
}

#[test]
fn every_line_break_control_in_a_summary_is_a_space() {
    for c in BREAKS {
        assert_eq!(one_line(&format!("a{c}b")), "a b", "{c:?}");
        assert_eq!(one_line(&format!("a {c} b")), "a b", "{c:?}");
        assert_eq!(one_line(&format!("{c}a{c}{c}b{c}")), "a b", "{c:?}");
        assert_eq!(one_line(&format!("a{c}")), "a", "{c:?}");
    }
    assert_eq!(one_line("a\r\nb"), "a b");
    assert!(matches!(one_line("a b"), Cow::Borrowed(_)));
    assert_eq!(one_line("a\u{a0}b"), "a\u{a0}b");
}

#[test]
fn a_break_control_in_a_summary_is_a_space_on_a_card() {
    let text = text();
    let config = Config::default();
    for c in BREAKS {
        let mut note = note(1, "a", &format!("one{c}two"), "");
        for value in [None, Some(40)] {
            note.value = value;
            let stack = layout(&[&note], &config, &text, 13.0, 2_000);
            assert_eq!(
                said(&stack.cards[0].summary),
                ["one two"],
                "{c:?} {value:?}"
            );
        }
    }
}

#[test]
fn a_break_control_in_a_body_breaks_a_card_and_a_capsules_line() {
    let text = text();
    let config = Config::default();
    for c in BREAKS {
        let note = note(1, "a", "s", &format!("one{c}two"));
        let stack = layout(&[&note], &config, &text, 13.0, 2_000);
        assert_eq!(said(&stack.cards[0].body), ["one", "two"], "{c:?}");
        assert_eq!(
            stand_in_line(&format!("{c}{c}one{c}two"), "app"),
            "one",
            "{c:?}"
        );
    }
}

/// A body of nothing but spaces, wider than the box, ends at once: the
/// wrap skips them in one pass, not one cut line at a time.
#[test]
fn a_body_of_spaces_wraps_in_one_pass() {
    let body = " ".repeat(8_000);
    let width = narrower_than_space_and_w();
    assert!(said(&wrapped_in(&body, width, 5)).len() <= 1);
    assert!(
        said(&wrapped_in(&format!("{body}W"), width, 5))
            .concat()
            .contains('W')
    );
}

fn refused_note(asked: Option<&str>, error: &str) -> Notification {
    let path = std::path::Path::new("/home/u/.config/scoot/notify.toml");
    let card = crate::refused::notification(path, asked, error);
    let mut own = note(1, &card.app_name, &card.summary, &card.body);
    own.plain_body = crate::markup::plain(&crate::markup::parse(&card.body));
    own.sender = card.sender;
    own
}

#[test]
fn a_refused_configs_check_command_stays_on_the_card() {
    let text = text();
    let long_error = "e".repeat(4000);
    let long_path = format!("/home/u/{}/notify.toml", "d".repeat(300));
    for body_lines in [1, 2, 5] {
        let config = Config {
            body_lines,
            ..Config::default()
        };
        for (asked, error) in [
            (None, long_error.as_str()),
            (Some(long_path.as_str()), long_error.as_str()),
        ] {
            let card = refused_note(asked, error);
            let stack = layout(&[&card], &config, &text, 13.0, 2_000);
            let body = &stack.cards[0].body;
            assert!(body.len() <= body_lines as usize, "{body_lines}");
            let said = said(body).join(" ");
            let shown = if body_lines == 1 {
                "scootnotify daemon"
            } else {
                "scootnotify daemon --check"
            };
            assert!(said.contains(shown), "{body_lines} lines: {said}");
        }
    }
}

#[test]
fn the_daemons_own_card_has_no_go_label_under_the_pointer() {
    let text = text();
    let own = refused_note(None, "config is not UTF-8");
    let other = note(2, "foot", "cargo build", "done");
    let stack = layout(&[&own, &other], &Config::default(), &text, 13.0, 2_000);
    for card in &stack.cards {
        let own = card.app.runs[0].text == "scootnotify";
        assert_eq!(card.goes, !own);
        let go: String = card.go.runs.iter().map(|run| run.text.as_str()).collect();
        assert_eq!(go.is_empty(), own, "no go label to draw: {go:?}");
    }
}
