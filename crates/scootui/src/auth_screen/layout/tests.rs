use super::*;

fn editorial_1080() -> Layout {
    layout(1920, 1080, 1, Side::Left, true)
}

#[test]
fn the_clock_size_follows_the_spec() {
    assert_eq!(clock_px(1080.0), 160.0);
    assert_eq!(clock_px(800.0), 120.0);
    assert_eq!(clock_px(1440.0), 200.0);
    assert_eq!(clock_px(300.0), 72.0);
    assert_eq!(clock_px(5000.0), 200.0);
}

/// The spec's table, 1920x1080 at scale 1.
#[test]
fn editorial_at_1080_matches_the_spec_table() {
    let l = editorial_1080();
    assert_eq!(l.side, Side::Left);
    assert!(l.kicker);
    assert_eq!((l.date.rect.x, l.date.rect.y), (152, 497));
    assert_eq!((l.time.rect.x, l.time.rect.y, l.time.em), (152, 532, 160.0));
    let card = l.card.unwrap();
    assert_eq!(
        (card.avatar.x, card.avatar.y, card.avatar.w),
        (152, 756, 40)
    );
    assert_eq!((card.name.rect.x, card.name.rect.y), (204, 764));
    assert_eq!(
        (card.field.x, card.field.y, card.field.w, card.field.h),
        (152, 820, 360, 48)
    );
    assert_eq!((card.message.rect.x, card.message.rect.y), (152, 880));
    assert_eq!(
        (l.column.x, l.column.y, l.column.w, l.column.h),
        (152, 497, 448, 403)
    );
}

#[test]
fn editorial_at_1280x800_and_2560x1440_match_the_spec_table() {
    let small = layout(1280, 800, 1, Side::Left, true);
    let card = small.card.unwrap();
    assert_eq!((small.date.rect.x, small.date.rect.y), (104, 368));
    assert_eq!((small.time.rect.y, small.time.em), (398, 120.0));
    assert_eq!((card.avatar.x, card.avatar.y), (104, 566));
    assert_eq!((card.name.rect.x, card.name.rect.y), (156, 574));
    assert_eq!(
        (card.field.x, card.field.y, card.field.w, card.field.h),
        (104, 630, 320, 44)
    );
    assert_eq!(card.message.rect.y, 686);
    let big = layout(2560, 1440, 1, Side::Left, true);
    let card = big.card.unwrap();
    assert_eq!((big.date.rect.x, big.date.rect.y), (208, 662));
    assert_eq!((big.time.rect.y, big.time.em), (702, 200.0));
    assert_eq!(
        (card.avatar.y, card.field.y, card.message.rect.y),
        (982, 1046, 1106)
    );
}

#[test]
fn hero_at_1080_matches_the_spec() {
    let l = layout(1920, 1080, 1, Side::Center, true);
    assert_eq!(l.side, Side::Center);
    assert!(!l.kicker);
    assert_eq!(l.time.rect.y, 281);
    assert_eq!(l.date.rect.y, 449);
    let card = l.card.unwrap();
    assert_eq!(
        (card.avatar.x, card.avatar.y, card.avatar.w),
        (928, 648, 64)
    );
    assert_eq!(card.name.rect.y, 724);
    assert_eq!((card.field.x, card.field.y), (780, 764));
    assert_eq!(card.message.rect.y, 824);
    assert!(!card.compact);
}

#[test]
fn a_narrow_output_falls_back_to_hero() {
    for (w, h) in [(1080, 1920), (1000, 1000), (1240, 1000)] {
        assert_eq!(
            layout(w, h, 1, Side::Left, true).side,
            Side::Center,
            "{w}x{h}"
        );
    }
    assert_eq!(layout(1250, 1000, 1, Side::Left, true).side, Side::Left);
}

#[test]
fn the_right_side_mirrors_the_column() {
    let left = editorial_1080();
    let right = layout(1920, 1080, 1, Side::Right, true);
    assert_eq!(right.side, Side::Right);
    assert_eq!(right.time.align, Align::End);
    assert_eq!(right.time.rect.right(), 1920 - 152);
    let (lc, rc) = (left.card.unwrap(), right.card.unwrap());
    assert_eq!(rc.field.right(), 1920 - 152);
    assert_eq!(rc.avatar.right(), 1920 - 152);
    assert_eq!(lc.field.y, rc.field.y);
    assert!(rc.name.rect.right() <= rc.avatar.x);
}

#[test]
fn scale_multiplies_every_box() {
    let one = editorial_1080();
    let two = layout(3840, 2160, 2, Side::Left, true);
    assert_eq!(two.time.rect.x, one.time.rect.x * 2);
    assert_eq!(two.time.em, one.time.em * 2.0);
    let (c1, c2) = (one.card.unwrap(), two.card.unwrap());
    assert_eq!(c2.field.w, c1.field.w * 2);
    assert_eq!(c2.message.rect.h, c1.message.rect.h * 2);
    assert_eq!(c2.px, 2);
}

#[test]
fn every_region_stays_on_screen() {
    for &(w, h, s) in &[
        (1920, 1080, 1),
        (1280, 800, 1),
        (800, 600, 1),
        (640, 480, 2),
        (3840, 2160, 2),
        (7680, 4320, 1),
        (320, 200, 1),
    ] {
        for side in [Side::Left, Side::Right, Side::Center] {
            let l = layout(w, h, s, side, true);
            for rect in [l.clock, l.column, l.dynamic(), l.card.unwrap().rect] {
                assert!(
                    rect.right() <= w && rect.bottom() <= h,
                    "{w}x{h}@{s} {side:?}: {rect:?}"
                );
            }
        }
    }
}

#[test]
fn degenerate_outputs_give_empty_boxes_not_panics() {
    for &(w, h, s) in &[
        (0, 0, 1),
        (1, 1, 1),
        (0, 1080, 1),
        (1920, 0, 1),
        (u32::MAX, u32::MAX, 16),
        (5, 5, 0),
    ] {
        let l = layout(w, h, s, Side::Left, true);
        assert!(l.dynamic().right() <= w.max(1) || l.dynamic().is_empty());
    }
}

#[test]
fn the_card_region_holds_the_field_glow_and_the_message() {
    let card = editorial_1080().card.unwrap();
    assert!(card.rect.x <= card.field.x - 8);
    assert!(card.rect.bottom() >= card.field.bottom() + 8);
    assert!(card.rect.bottom() >= card.message.rect.bottom());
    assert!(card.rect.right() >= card.message.rect.right());
}

#[test]
fn the_clock_and_the_card_do_not_overlap() {
    for side in [Side::Left, Side::Right, Side::Center] {
        let l = layout(1920, 1080, 1, side, true);
        let card = l.card.unwrap().rect;
        assert!(l.clock.bottom() <= card.y, "{side:?}");
    }
}

#[test]
fn rect_helpers_saturate() {
    let r = Rect {
        x: u32::MAX - 1,
        y: 3,
        w: 10,
        h: 10,
    };
    assert_eq!(r.right(), u32::MAX);
    assert_eq!(r.clip(100, 100).w, 0);
    assert_eq!(Rect::default().union(r), r);
    assert_eq!(
        Rect {
            x: 2,
            y: 2,
            w: 2,
            h: 2
        }
        .grow(5),
        Rect {
            x: 0,
            y: 0,
            w: 12,
            h: 12
        }
    );
}

#[test]
fn a_wider_clock_face_widens_its_box_on_screen() {
    let mut l = editorial_1080();
    let before = l.time.rect;
    l.fit_clock(before.w - 10);
    assert_eq!(l.time.rect, before, "a narrower face changes nothing");
    l.fit_clock(700);
    assert_eq!((l.time.rect.x, l.time.rect.w), (before.x, 700));
    assert!(l.clock.right() >= l.time.rect.right());
    assert!(l.dynamic().right() >= l.time.rect.right());
    let mut right = layout(1920, 1080, 1, Side::Right, true);
    let edge = right.time.rect.right();
    right.fit_clock(700);
    assert_eq!(
        right.time.rect.right(),
        edge,
        "grows away from the right edge"
    );
    let mut hero = layout(1920, 1080, 1, Side::Center, true);
    hero.fit_clock(5000);
    assert_eq!(
        (hero.time.rect.x, hero.time.rect.w),
        (0, 1920),
        "clipped to the screen"
    );
}

#[test]
fn the_glow_sits_on_the_clock_ink_forty_percent_down_at_1_3_times_its_width() {
    let mut l = editorial_1080();
    l.fit_clock(400);
    let g = l.glow().expect("a glow");
    assert_eq!(
        g.x,
        l.time.rect.x + 200,
        "centered on the ink from the text edge"
    );
    assert_eq!(g.y, l.time.rect.y + (l.time.rect.h * 40 + 50) / 100);
    assert_eq!(g.radius, 520);
    // On the right, it centers on the ink from the right edge.
    let mut right = layout(1920, 1080, 1, Side::Right, true);
    right.fit_clock(400);
    assert_eq!(right.glow().unwrap().x, right.time.rect.right() - 200);
    // Hero centers on the line; at scale 2 everything doubles.
    let mut hero = layout(1080, 1920, 2, Side::Left, true);
    assert_eq!(hero.side, Side::Center);
    hero.fit_clock(800);
    let g = hero.glow().unwrap();
    assert_eq!(g.x, hero.time.rect.x + hero.time.rect.w / 2);
    assert_eq!(g.radius, 1040);
}

#[test]
fn no_ink_or_no_time_line_means_no_glow() {
    let mut l = editorial_1080();
    l.fit_clock(0);
    assert_eq!(l.glow(), None);
    let empty = layout(0, 0, 1, Side::Left, true);
    assert_eq!(empty.glow(), None);
    // Before a face is measured the lab's estimate sizes it.
    assert!(editorial_1080().glow().is_some());
}

#[test]
fn the_time_ink_is_the_measured_width_placed_by_the_lines_alignment() {
    let mut l = editorial_1080();
    l.fit_clock(400);
    let t = l.time.rect;
    assert_eq!(l.time_ink(), Rect { w: 400, ..t });
    let mut right = layout(1920, 1080, 1, Side::Right, true);
    right.fit_clock(400);
    let t = right.time.rect;
    assert_eq!(
        right.time_ink(),
        Rect {
            x: t.right() - 400,
            w: 400,
            ..t
        }
    );
    let mut hero = layout(1080, 1920, 1, Side::Left, true);
    hero.fit_clock(300);
    let t = hero.time.rect;
    assert_eq!(
        hero.time_ink(),
        Rect {
            x: t.x + (t.w - 300) / 2,
            w: 300,
            ..t
        }
    );
    // An ink wider than the line is the line.
    l.clock_ink = 10_000;
    assert_eq!(l.time_ink(), l.time.rect);
}

#[test]
fn a_box_aligned_out_to_the_scale_holds_the_box_and_stays_on_the_surface() {
    let r = Rect {
        x: 5,
        y: 7,
        w: 10,
        h: 3,
    };
    assert_eq!(
        r.align_out(2, 100, 100),
        Rect {
            x: 4,
            y: 6,
            w: 12,
            h: 4
        }
    );
    assert_eq!(r.align_out(1, 100, 100), r);
    // Cut at the surface's edge (a multiple of the scale for a real
    // buffer), never past it.
    assert_eq!(
        r.align_out(4, 14, 9),
        Rect {
            x: 4,
            y: 4,
            w: 10,
            h: 5
        }
    );
    assert!(r.align_out(2, 0, 0).is_empty());
    assert!(Rect::default().align_out(2, 100, 100).is_empty());
}

#[test]
fn a_layout_within_its_band_moves_every_box_by_the_bands_origin() {
    let l = layout(3840, 2160, 2, Side::Left, true);
    let band = l.dynamic().align_out(2, 3840, 2160);
    let local = l.within(band);
    let moved = |r: Rect| Rect {
        x: r.x - band.x,
        y: r.y - band.y,
        ..r
    };
    assert_eq!((local.width, local.height), (band.w, band.h));
    assert_eq!(local.clock, moved(l.clock));
    assert_eq!(local.time.rect, moved(l.time.rect));
    assert_eq!(local.date.rect, moved(l.date.rect));
    let (card, local_card) = (l.card.unwrap(), local.card.unwrap());
    assert_eq!(local_card.rect, moved(card.rect));
    assert_eq!(local_card.avatar, moved(card.avatar));
    assert_eq!(local_card.name.rect, moved(card.name.rect));
    assert_eq!(local_card.field, moved(card.field));
    assert_eq!(local_card.message.rect, moved(card.message.rect));
    assert_eq!(local_card.px, card.px);
    assert_eq!(local.time.em, l.time.em);
    // Every dynamic box lies inside the band.
    assert!(local.dynamic().right() <= band.w && local.dynamic().bottom() <= band.h);
}

/// The message row's two lines, which must show on every output.
fn foot(l: &Layout, s: f32) -> u32 {
    l.card.unwrap().message.rect.y + dev(MESSAGE_LINE * MESSAGE_ROWS, s)
}

#[test]
fn a_fitted_layout_with_room_is_the_lock_screens() {
    for (w, h, scale) in [
        (1920, 1080, 1),
        (1280, 800, 1),
        (3840, 2160, 2),
        (800, 1280, 1),
    ] {
        let (mut fit, s) = fitted(w, h, scale, 1.0, Side::Left);
        let lock = layout(w, h, scale, Side::Left, true);
        // But for the room a label takes, which the card repaints too.
        let (card, locks) = (fit.card.as_mut().unwrap(), lock.card.unwrap());
        assert_eq!(card.rect.bottom(), locks.rect.bottom());
        assert_eq!(card.rect.y + dev(LABEL_RISE, s), locks.rect.y);
        card.rect = locks.rect;
        assert_eq!((fit, s), (lock, scale as f32), "{w}x{h}@{scale}");
    }
}

#[test]
fn a_fitted_layout_keeps_the_field_and_its_message_on_small_screens() {
    for (w, h, scale) in [
        (640, 480, 1),
        (800, 480, 1),
        (800, 600, 1),
        (1024, 600, 1),
        (480, 640, 1),
        (1280, 720, 2),
        (1366, 768, 2),
        (1920, 1080, 3),
    ] {
        for side in [Side::Left, Side::Right, Side::Center] {
            for text_scale in [1.0, 1.25, 1.5, 2.0] {
                let (l, s) = fitted(w, h, scale, text_scale, side);
                let at = format!("{w}x{h}@{scale} x{text_scale} {side:?}");
                assert!(
                    s >= scale as f32,
                    "{at}: never smaller than the output's scale"
                );
                assert!(foot(&l, s) <= h, "{at}: the message row shows");
                let field = l.card.unwrap().field;
                assert!(field.right() <= w && field.bottom() <= h, "{at}: {field:?}");
                assert!(l.clock.bottom() <= l.card.unwrap().avatar.y, "{at}");
                // With a label the user row moves up, within the card.
                let (card, above) = (l.card.unwrap(), l.with_label(s).card.unwrap());
                assert!(l.clock.bottom() <= above.avatar.y, "{at}");
                assert!(above.avatar.y <= card.avatar.y, "{at}");
                assert!(card.rect.y <= above.avatar.y, "{at}");
                assert_eq!((above.field, above.message), (card.field, card.message));
                // And just as far when the card is laid out in its own band.
                let by = card.rect.y;
                let own = l.within(card.rect).with_label(s);
                assert_eq!(own.card.unwrap().avatar.y + by, above.avatar.y, "{at}");
                if (w, h, scale) == (800, 600, 1) && text_scale == 1.0 {
                    assert_eq!(above.avatar.y + 8, card.avatar.y, "{at}: there is room");
                }
            }
        }
    }
}

#[test]
fn an_output_too_small_for_its_own_scale_is_drawn_at_a_smaller_one() {
    for (w, h, scale) in [(640, 480, 3), (800, 480, 2), (800, 600, 4)] {
        for side in [Side::Left, Side::Right, Side::Center] {
            for text_scale in [1.0, 2.0] {
                let (l, s) = fitted(w, h, scale, text_scale, side);
                let at = format!("{w}x{h}@{scale} x{text_scale} {side:?}");
                assert!((1.0..scale as f32).contains(&s), "{at}: {s}");
                let field = l.card.unwrap().field;
                assert!(field.right() <= w && foot(&l, s) <= h, "{at}: {field:?}");
                assert!(l.clock.bottom() <= l.card.unwrap().avatar.y, "{at}");
            }
        }
    }
    // Nothing is drawn smaller than 1, whether it fits or not.
    assert_eq!(fitted(320, 240, 1, 2.0, Side::Left).1, 1.0);
    assert_eq!(fitted(320, 240, 3, 1.0, Side::Left).1, 1.0);
}

#[test]
fn a_text_scale_enlarges_everything_where_it_fits_and_junk_is_one() {
    let (l, s) = fitted(1920, 1080, 1, 1.5, Side::Left);
    assert_eq!(s, 1.5);
    // 360 or 320 logical px of field (720 logical px tall: the small one).
    assert_eq!(l.card.unwrap().field.w, 480);
    for junk in [f32::NAN, f32::INFINITY, 0.0, -3.0] {
        assert_eq!(fitted(1920, 1080, 1, junk, Side::Left).1, 1.0, "{junk}");
    }
    assert_eq!(fitted(7680, 4320, 1, 9.0, Side::Left).1, 2.0, "at most 2");
}

#[test]
fn degenerate_outputs_fit_without_panicking() {
    for (w, h) in [(0, 0), (1, 1), (10, 4000), (4000, 10), (u32::MAX, u32::MAX)] {
        for side in [Side::Left, Side::Center] {
            let (l, s) = fitted(w, h, 16, 2.0, side);
            assert!(s.is_finite() && l.clock.right() <= w && l.clock.bottom() <= h);
        }
    }
}

#[test]
fn a_card_that_names_nobody_starts_its_line_where_the_avatar_was() {
    for side in [Side::Left, Side::Right, Side::Center] {
        let with = layout(1920, 1080, 1, side, true);
        let without = with.without_avatar();
        let (a, b) = (with.card.unwrap(), without.card.unwrap());
        assert!(b.avatar.is_empty());
        assert_eq!((b.field, b.message, b.rect), (a.field, a.message, a.rect));
        match side {
            Side::Left => assert_eq!(b.name.rect.x, a.avatar.x),
            Side::Right => assert_eq!(b.name.rect.right(), a.avatar.right()),
            Side::Center => assert_eq!(b.name, a.name),
        }
    }
}
