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
    assert_eq!(words(&early.cards[0].app), "mail");
    assert_eq!(words(&early.cards[0].time), want);
    // Absolute: a later layout the same day writes the same time (nothing
    // ticks, nothing goes stale).
    assert_eq!(words(&late.cards[0].time), want);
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
    assert_eq!((stack.width, stack.height), (380, 0));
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
        assert_eq!(now.id, was.id);
        for (a, b) in was.buttons.iter().zip(&now.buttons) {
            assert_eq!(b.rect, moved(a.rect));
            assert_eq!(b.label, a.label);
        }
        let lines = |card: &Card| -> Vec<Line> {
            card.summary
                .iter()
                .chain([&card.app, &card.time])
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
        assert_eq!(now.rule, moved(was.rule));
    }
    // Every card sits wholly inside the padded surface.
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
fn the_header_row_lines_up_tile_name_time_and_close() {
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
    let content_right = config.width_px - content_x;
    assert_eq!(
        card.icon,
        Rect {
            x: content_x,
            y: top,
            width: TILE_PX,
            height: TILE_PX
        }
    );
    // Close reaches CLOSE_OVERHANG into the pad, centered on the header.
    assert_eq!(
        card.close.x + card.close.width,
        content_right + CLOSE_OVERHANG
    );
    assert_eq!(card.close.y + CLOSE_PX / 2, top + HEADER_H / 2);
    // The time ends a gap before the glyph; the name starts a gap after
    // the tile.
    assert!(
        card.time.x as u32 + text.measure(None, "00:00", meta_em(13.0))
            <= card.close.x + (CLOSE_PX - CLOSE_GLYPH) / 2 - HEAD_GAP
    );
    assert_eq!(card.app.x as u32, content_x + TILE_PX + HEAD_GAP);
    // The rule sits between the header and the summary, the content width
    // across.
    assert_eq!(card.rule.y, top + HEADER_H + RULE_ABOVE);
    assert_eq!(
        (card.rule.x, card.rule.width, card.rule.height),
        (content_x, content_right - content_x, 1)
    );
    assert!(card.summary[0].baseline > i64::from(card.rule.y + 1 + RULE_BELOW));
}

#[test]
fn a_long_app_name_ellipsizes_before_the_time() {
    let text = text();
    let long = note(1, &"x".repeat(400), "s", "b");
    let stack = layout(&[&long], &Config::default(), &text, 13.0, 2_000);
    let card = &stack.cards[0];
    let name: String = card.app.runs.iter().map(|run| run.text.as_str()).collect();
    assert!(name.ends_with('…'), "{name}");
    let name_w = text.measure(None, &name, meta_em(13.0));
    assert!(card.app.x as u32 + name_w + HEAD_GAP <= card.time.x as u32);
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
    // One card: no pill.
    let one = layout(&refs[..1], &config, &text, 13.0, 2_000);
    assert!(one.pill.is_none());
    assert_eq!(one.height, one.cards[0].rect.height);
    // Two shown, none hidden: Clear all alone.
    let two = layout(&refs[..2], &config, &text, 13.0, 2_000);
    assert_eq!(two.pill.as_ref().map(|p| p.more.as_str()), Some(""));
    // Five, two shown: "3 more · ".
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
    let own = crate::look::style::app_accent("firefox", on.surface, on.theme.foreground).unwrap();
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
                assert!(card.close.x + card.close.width <= stack.width + CLOSE_OVERHANG + PAD);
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

fn time_of(card: &Card) -> String {
    card.time.runs.iter().map(|run| run.text.as_str()).collect()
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
    assert_eq!(image.y, card.rule.y + 1 + RULE_BELOW);
    // The text stops a gap short of it.
    assert!(card.summary.iter().all(|line| {
        let width: u32 = line
            .runs
            .iter()
            .map(|run| text.measure_face(None, &run.text, 13.0, face(run.bold)))
            .sum();
        line.x as u32 + width <= image.x - IMAGE_GAP + 2
    }));
    // The card is at least as tall as the image needs.
    assert!(card.rect.y + card.rect.height >= image.y + image.height + PAD);
    assert!(without.cards[0].image.is_none());
}
