//! The deck's geometry: the front card, the sheets, critical breakouts, the
//! pill's count, and what stays as it was.

use super::*;
use crate::bus::hints::Urgency;
use crate::model::store::Notification;
use crate::view::layout::{GAP, layout_styled};
use crate::view::render::tests::{make_text, note};

fn lay(notes: &[Notification]) -> (Stack, Stack) {
    let text = make_text();
    let config = Config::default();
    let look = Look::default();
    let live: Vec<&Notification> = notes.iter().collect();
    let list = layout_styled(
        &live,
        &config,
        &text,
        13.0,
        2_000,
        &look,
        &crate::view::clock::Wall::utc(),
    );
    let critical = |id: u32| {
        notes
            .iter()
            .any(|n| n.id == id && n.urgency == Urgency::Critical)
    };
    let deck = collapse(list.clone(), critical, &config, &look, &text, 13.0);
    (list, deck)
}

#[test]
fn the_newest_card_fronts_a_deck_of_two_sheets_and_the_pill_counts_the_rest() {
    let notes: Vec<_> = (1..=5).map(|id| note(id, "s", "b")).collect();
    let (list, deck) = lay(&notes);
    // max_visible 3: the list shows 3, hides 2.
    assert_eq!((list.cards.len(), list.hidden), (3, 2));
    assert_eq!(deck.cards.len(), 1);
    let front = deck.cards[0].rect;
    assert_eq!(deck.cards[0].id, 5, "the newest is in front");
    assert_eq!(front.y, 0);
    // Two sheets, back to front, each peeking further and narrower.
    assert_eq!(deck.sheets.len(), MAX_SHEETS);
    let (back, near) = (deck.sheets[0].rect, deck.sheets[1].rect);
    assert_eq!(near.y + near.height, front.y + front.height + SHEET_PEEK);
    assert_eq!(
        back.y + back.height,
        front.y + front.height + 2 * SHEET_PEEK
    );
    assert_eq!(near.x, front.x + SHEET_INSET);
    assert_eq!(back.x, front.x + 2 * SHEET_INSET);
    assert!(back.width < near.width && near.width < front.width);
    // Their tops hide behind the front card.
    assert!(near.y > front.y && near.y < front.y + front.height);
    // Every card not in full is counted: 2 collapsed + 2 hidden.
    assert_eq!(deck.hidden, 4);
    let pill = deck.pill.as_ref().expect("a pill");
    assert_eq!(pill.more, "4 more · ");
    assert_eq!(pill.rect.y, front.y + front.height + 2 * SHEET_PEEK + GAP);
    assert_eq!(deck.height, pill.rect.y + pill.rect.height);
    // The input covers the card, the sheets' band and the pill.
    assert_eq!(deck.input.len(), 3);
    assert_eq!(deck.input[1].y, front.y + front.height);
    assert_eq!(deck.input[1].height, 2 * SHEET_PEEK);
    // A deck is shorter than its list.
    assert!(deck.height < list.height);
}

#[test]
fn critical_cards_break_out_above_the_deck() {
    let mut notes: Vec<_> = (1..=3).map(|id| note(id, "s", "b")).collect();
    notes[0].urgency = Urgency::Critical;
    let (_, deck) = lay(&notes);
    // The critical card (oldest) shows in full above the newest normal one.
    let ids: Vec<u32> = deck.cards.iter().map(|card| card.id).collect();
    assert_eq!(ids, [1, 3]);
    assert_eq!(deck.cards[0].rect.y, 0);
    let critical = deck.cards[0].rect;
    assert_eq!(deck.cards[1].rect.y, critical.y + critical.height + GAP);
    // One normal card behind the front: one sheet.
    assert_eq!(deck.sheets.len(), 1);
    // The lines moved with their card.
    let line = &deck.cards[1].summary[0];
    assert!(line.baseline > i64::from(deck.cards[1].rect.y));
}

#[test]
fn a_stack_with_nothing_to_collapse_comes_back_as_it_was() {
    let one = [note(1, "s", "b")];
    let (list, deck) = lay(&one);
    assert_eq!(list, deck);
    let mut two = [note(1, "s", "b"), note(2, "s", "b")];
    two[0].urgency = Urgency::Critical;
    let (list, deck) = lay(&two);
    assert_eq!(
        list, deck,
        "one normal card and a critical: no sheet to show"
    );
    let (list, deck) = lay(&[]);
    assert_eq!(list, deck);
}

#[test]
fn the_times_are_said_once_in_the_decks_own_order() {
    let mut notes: Vec<_> = (1..=3).map(|id| note(id, "s", "b")).collect();
    notes[0].urgency = Urgency::Critical;
    let (_, deck) = lay(&notes);
    // The critical card is first now: it draws its label, the front card
    // below it (the same "now") does not.
    let time = |card: &crate::view::layout::Card| -> String {
        card.app
            .runs
            .get(1)
            .map(|run| run.text.trim_start_matches(" · ").to_owned())
            .unwrap_or_default()
    };
    assert_eq!(time(&deck.cards[0]), deck.cards[0].time_label);
    assert_eq!(time(&deck.cards[1]), "");
}
