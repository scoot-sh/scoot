//! The minimap's arithmetic: zero, one and many columns, extreme widths,
//! the viewport and the hit test.

use super::*;

const METRICS: Metrics = Metrics {
    inner: 50,
    gap: 2,
    min_block: 3,
    hint: 5,
};

/// Columns of `widths` laid end to end with a 16-pixel gap, as scoot lays
/// them.
fn strip(widths: &[i32]) -> Vec<Column> {
    let mut x = 0;
    widths
        .iter()
        .enumerate()
        .map(|(i, &width)| {
            let column = Column {
                x,
                width,
                windows: 1,
                window: i as u64,
                hue: None,
            };
            x += width + 16;
            column
        })
        .collect()
}

/// Asserts the blocks are ordered, gapped, at least the minimum wide and
/// inside the inner area.
fn assert_sane(plan: &Plan, metrics: Metrics) {
    let mut end = 0;
    for (i, block) in plan.blocks().iter().enumerate() {
        assert!(block.width >= 1, "block {i} is empty: {plan:?}");
        if i > 0 {
            assert!(block.x >= end + metrics.gap, "block {i} overlaps: {plan:?}");
        }
        end = block.x + block.width;
        assert!(end <= metrics.inner, "block {i} spills: {plan:?}");
    }
    assert!(plan.viewport.0 <= plan.viewport.1);
    assert!(plan.viewport.1 <= metrics.inner, "{plan:?}");
}

#[test]
fn no_columns_is_no_blocks_and_the_whole_capsule_as_viewport() {
    let plan = plan(&[], None, 0, 1888, false, METRICS);
    assert!(plan.blocks().is_empty());
    assert_eq!(plan.viewport, (0, 50));
    assert!(!plan.more_left && !plan.more_right);
    assert_eq!(plan.hit(10), None);
}

#[test]
fn one_half_width_column_takes_half_the_capsule() {
    // Two half columns fill 1888 with one 16 gap: 936 each.
    let columns = strip(&[936]);
    let plan = plan(&columns, Some(0), 0, 1888, false, METRICS);
    assert_sane(&plan, METRICS);
    let block = plan.blocks()[0];
    assert_eq!(block.x, 0);
    // Half of the 50 (less nothing: one block), give or take rounding.
    assert!((24..=26).contains(&block.width), "{block:?}");
    // The viewport is the whole screen: the whole capsule.
    assert_eq!(plan.viewport, (0, 50));
}

#[test]
fn columns_that_fill_the_screen_fill_the_capsule() {
    let columns = strip(&[936, 936]);
    let plan = plan(&columns, Some(1), 0, 1888, false, METRICS);
    assert_sane(&plan, METRICS);
    let blocks = plan.blocks();
    assert_eq!(blocks.len(), 2);
    assert_eq!(blocks[0].x, 0);
    assert_eq!(blocks[1].x + blocks[1].width, 50);
    assert_eq!(blocks[0].width, blocks[1].width);
    assert_eq!(plan.viewport, (0, 50));
}

#[test]
fn mixed_widths_keep_their_proportions() {
    // A third, two thirds and a whole screen: the strip is past the view.
    let columns = strip(&[620, 1252, 1888]);
    // Scrolled to the end, as scoot clamps it: strip end less the view.
    let end = columns[2].x + columns[2].width;
    let plan = plan(&columns, Some(2), end - 1888, 1888, false, METRICS);
    assert_sane(&plan, METRICS);
    let w: Vec<u32> = plan.blocks().iter().map(|b| b.width).collect();
    assert!(w[0] < w[1] && w[1] < w[2], "{w:?}");
    // The strip overflows: all of the capsule is used.
    let last = plan.blocks()[2];
    assert_eq!(last.x + last.width, 50);
    // Scrolled to the last column: the viewport sits on its block.
    assert!(plan.viewport.0 >= plan.blocks()[1].x, "{plan:?}");
    assert_eq!(plan.viewport.1, 50);
}

#[test]
fn a_tiny_column_keeps_the_minimum_width() {
    let columns = strip(&[1, 1888]);
    let plan = plan(&columns, Some(0), 0, 1888, false, METRICS);
    assert_sane(&plan, METRICS);
    assert_eq!(plan.blocks()[0].width, 3);
}

#[test]
fn many_columns_compress_then_clip_around_focus_with_hints() {
    // 50 inner, 3 + 2 per block: ten fit at the minimum.
    let ten = strip(&[500; 10]);
    let plan10 = plan(&ten, Some(9), 4000, 1888, false, METRICS);
    assert_sane(&plan10, METRICS);
    assert_eq!(plan10.blocks().len(), 10);
    assert!(!plan10.more_left && !plan10.more_right);

    let many = strip(&[500; 40]);
    for focused in [0, 7, 20, 39] {
        let plan = plan(&many, Some(focused), 0, 1888, false, METRICS);
        assert_sane(&plan, METRICS);
        let shown: Vec<usize> = plan.blocks().iter().map(|b| b.column).collect();
        assert!(shown.contains(&focused), "focus {focused} shown: {shown:?}");
        assert_eq!(plan.more_left, shown[0] > 0, "{shown:?}");
        assert_eq!(plan.more_right, *shown.last().unwrap() < 39, "{shown:?}");
        // The hints' room is left free.
        if plan.more_left {
            assert!(plan.blocks()[0].x >= METRICS.hint);
        }
        if plan.more_right {
            let last = plan.blocks().last().unwrap();
            assert!(last.x + last.width <= METRICS.inner - METRICS.hint);
        }
    }
}

#[test]
fn a_truncated_strip_says_there_is_more() {
    let columns = strip(&[500; 3]);
    let plan = plan(&columns, Some(0), 0, 1888, true, METRICS);
    assert_sane(&plan, METRICS);
    assert!(plan.more_right);
}

#[test]
fn extreme_and_hostile_values_never_panic_or_spill() {
    let hostile = [
        vec![
            Column {
                x: i32::MIN,
                width: i32::MIN,
                windows: 0,
                window: 0,
                hue: None,
            },
            Column {
                x: i32::MAX,
                width: i32::MAX,
                windows: u32::MAX,
                window: u64::MAX,
                hue: None,
            },
        ],
        strip(&[i32::MAX / 4, i32::MAX / 4, i32::MAX / 4]),
        strip(&[0, -5, 0]),
        strip(&[1; MAX_BLOCKS * 3]),
    ];
    let metrics = [
        METRICS,
        Metrics {
            inner: 0,
            ..METRICS
        },
        Metrics {
            inner: 1,
            ..METRICS
        },
        Metrics {
            inner: 7,
            ..METRICS
        },
        Metrics {
            inner: u32::MAX / 2,
            gap: 1,
            min_block: 1,
            hint: 2,
        },
        Metrics {
            inner: 40,
            gap: 0,
            min_block: 0,
            hint: 0,
        },
    ];
    for columns in &hostile {
        for metrics in metrics {
            for focused in [None, Some(0), Some(columns.len() - 1), Some(usize::MAX)] {
                for (view_x, view_width) in [(0, 1888), (i32::MIN, i32::MAX), (i32::MAX, 0)] {
                    let plan = plan(columns, focused, view_x, view_width, false, metrics);
                    assert_sane(&plan, metrics);
                    let _ = plan.hit(0);
                    let _ = plan.hit(u32::MAX);
                }
            }
        }
    }
}

#[test]
fn the_hit_test_names_the_block_or_the_nearest() {
    let columns = strip(&[936, 936]);
    let plan = plan(&columns, Some(1), 0, 1888, false, METRICS);
    let blocks = plan.blocks();
    assert_eq!(plan.hit(blocks[0].x), Some(0));
    assert_eq!(plan.hit(blocks[0].x + blocks[0].width - 1), Some(0));
    assert_eq!(plan.hit(blocks[1].x), Some(1));
    assert_eq!(plan.hit(49), Some(1));
    // In the gap: the nearer block.
    let gap_start = blocks[0].x + blocks[0].width;
    assert_eq!(plan.hit(gap_start), Some(0));
    assert_eq!(plan.hit(blocks[1].x - 1), Some(1));
    assert_eq!(plan.hit(u32::MAX), Some(1));
}

#[test]
fn the_viewport_follows_the_scroll() {
    let columns = strip(&[936, 936, 936, 936]);
    let home = plan(&columns, Some(0), 0, 1888, false, METRICS);
    let away = plan(&columns, Some(3), 2 * 952, 1888, false, METRICS);
    assert_sane(&home, METRICS);
    assert_sane(&away, METRICS);
    assert_eq!(home.viewport.0, 0);
    assert!(home.viewport.1 < 50 && home.viewport.1 > 20, "{home:?}");
    assert!(away.viewport.0 > 20, "{away:?}");
    assert_eq!(away.viewport.1, 50);
}

/// One plan pinned whole, from `plan-fixture.json`: the design lab's port
/// (`lab/src/scene/layout.ts`, `minimap`) checks the same file in
/// `lab/tests/signature.test.ts`, so the two cannot drift apart.
#[test]
fn the_plan_is_pinned_for_the_lab() {
    let fixture: serde_json::Value =
        serde_json::from_str(include_str!("plan-fixture.json")).expect("the fixture parses");
    let int = |v: &serde_json::Value| v.as_i64().expect("a whole number");
    let metrics = Metrics {
        inner: int(&fixture["metrics"]["inner"]) as u32,
        gap: int(&fixture["metrics"]["gap"]) as u32,
        min_block: int(&fixture["metrics"]["min_block"]) as u32,
        hint: int(&fixture["metrics"]["hint"]) as u32,
    };
    let gap = int(&fixture["gap"]) as i32;
    let mut x = 0;
    let columns: Vec<Column> = fixture["widths"]
        .as_array()
        .expect("widths")
        .iter()
        .enumerate()
        .map(|(i, w)| {
            let width = int(w) as i32;
            let column = Column {
                x,
                width,
                windows: 1,
                window: i as u64,
                hue: None,
            };
            x += width + gap;
            column
        })
        .collect();
    let view_width = int(&fixture["view_width"]) as i32;
    let end = columns.last().map_or(0, |c| c.x + c.width);
    let focused = Some(int(&fixture["focused"]) as usize);
    let plan = plan(
        &columns,
        focused,
        end - view_width,
        view_width,
        false,
        metrics,
    );
    let blocks: Vec<(u32, u32)> = plan.blocks().iter().map(|b| (b.x, b.width)).collect();
    let want: Vec<(u32, u32)> = fixture["blocks"]
        .as_array()
        .expect("blocks")
        .iter()
        .map(|b| (int(&b[0]) as u32, int(&b[1]) as u32))
        .collect();
    assert_eq!(blocks, want);
    let viewport = &fixture["viewport"];
    assert_eq!(
        plan.viewport,
        (int(&viewport[0]) as u32, int(&viewport[1]) as u32)
    );
}
