//! Kani harnesses for the pure layout arithmetic in `scoot-core`.
//!
//! The source file is included by path (not copied) so these proofs are about
//! the code that ships:
//!
//! ```text
//!   formal/kani/src/lib.rs  ->  crates/scoot-core/src/layout.rs
//! ```
//!
//! `formal/kani/run.sh` runs this file. `slow.rs` holds the function-property
//! harnesses for `distribute`; they exhaust every input shape and take minutes
//! per column count, so they are opt-in.
//!
//! Column counts are concrete (1, 2, 3) rather than symbolic: a symbolic
//! `Vec` length makes Kani reason about symbolic allocation sizes, which
//! explodes. Concrete lengths keep the proof small while still covering
//! every branch, because the algorithm's branches depend only on the number
//! of entries.

#[path = "../../../crates/scoot-core/src/layout.rs"]
pub mod layout;

#[cfg(kani)]
extern crate kani;

#[cfg(kani)]
mod proofs {
    use super::layout;
    use kani::any;

    /// `column_width` is total: no input can make it overflow. Kani found the
    /// `available + gap` overflow before the saturating fix; this is the
    /// re-check over the whole `i32` domain (and any `f64` proportion).
    #[kani::proof]
    fn column_width_never_panics() {
        let available: i32 = any();
        let gap: i32 = any();
        let proportion: f64 = any();
        let min: i32 = any();
        let _ = layout::column_width(available, gap, proportion, min);
    }

    /// `starts` returns one start per width, keeps them non-decreasing when
    /// widths are non-negative, and its final cursor is the strip length.
    /// `World::fix_view` indexes `starts[focused]`, so the length property is
    /// what keeps that from panicking.
    fn lays_columns_end_to_end(gap: i32, widths: &[i32]) {
        kani::assume(gap >= 0);

        let (starts, strip) = layout::starts(widths.iter().copied(), gap);

        assert_eq!(starts.len(), widths.len());
        for i in 0..widths.len() {
            assert!(starts[i] >= 0, "a start went negative");
            if i > 0 {
                assert!(starts[i] >= starts[i - 1], "starts went backwards");
                assert!(
                    starts[i] >= starts[i - 1].saturating_add(widths[i - 1]),
                    "columns overlap"
                );
            }
        }
        let expected = starts
            .last()
            .map_or(0, |&s| s.saturating_add(widths[widths.len() - 1]));
        assert_eq!(strip, expected, "the strip length is not the last edge");
    }

    #[kani::proof]
    #[kani::unwind(10)]
    fn starts_one_column() {
        lays_columns_end_to_end(any(), &[any::<i32>().max(0)]);
    }

    #[kani::proof]
    #[kani::unwind(10)]
    fn starts_two_columns() {
        lays_columns_end_to_end(any(), &[any::<i32>().max(0), any::<i32>().max(0)]);
    }

    #[kani::proof]
    #[kani::unwind(10)]
    fn starts_three_columns() {
        lays_columns_end_to_end(
            any(),
            &[
                any::<i32>().max(0),
                any::<i32>().max(0),
                any::<i32>().max(0),
            ],
        );
    }

    /// `scroll_into_view` never leaves the scrollable range, and when the
    /// span fits in the view it brings the span fully into view. This is the
    /// property `fix_view` promises: the focused column is visible, and the
    /// strip never scrolls past its end.
    #[kani::proof]
    fn scroll_into_view_clamps_and_reveals() {
        let view: i32 = any();
        let view_len: i32 = any();
        let start: i32 = any();
        let len: i32 = any();
        let strip_len: i32 = any();
        // The layout only ever passes non-negative sizes and a start that
        // `starts` produced; state the same preconditions here.
        kani::assume(view >= 0 && view_len >= 0 && start >= 0 && len >= 0 && len <= view_len);
        kani::assume(strip_len >= start.saturating_add(len));

        let out = layout::scroll_into_view(view, view_len, start, len, strip_len);

        assert!(out >= 0, "scroll went negative");
        assert!(
            out <= (strip_len - view_len).max(0),
            "scroll went past the end of the strip"
        );
        assert!(out <= start, "scroll moved past the span's left edge");
        assert!(
            out.saturating_add(view_len) >= start.saturating_add(len),
            "the focused span is not fully in view"
        );
    }

    /// The same clamp, for a span wider than the view: the span's left edge
    /// is what must be visible (its right edge cannot fit).
    #[kani::proof]
    fn scroll_into_view_reveals_an_oversized_span() {
        let view: i32 = any();
        let view_len: i32 = any();
        let start: i32 = any();
        let len: i32 = any();
        let strip_len: i32 = any();
        kani::assume(view >= 0 && view_len >= 0 && start >= 0 && len >= 0 && len >= view_len);
        kani::assume(strip_len >= start.saturating_add(len));

        let out = layout::scroll_into_view(view, view_len, start, len, strip_len);
        assert!(out >= 0);
        assert!(out <= (strip_len - view_len).max(0));
        assert_eq!(out, start.clamp(0, (strip_len - view_len).max(0)));
    }
}
