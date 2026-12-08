//! Opt-in Kani harnesses: the full `distribute` contract, proved over every
//! input shape for a given column count.
//!
//! These are slow (minutes per harness) because the symbolic `i32` division
//! and the `Vec` bookkeeping give CBMC a large formula, but they are the
//! strongest evidence that the water-filling rewrite preserves the old
//! contract. Run one at a time:
//!
//! ```text
//!   KANI=$(dirname "$(command -v kani-driver)")
//!   "$KANI/kani-driver" slow.rs --harness proofs::distribute_fills_two_windows
//! ```
//!
//! The unbounded version of the same contract is in
//! `formal/lean/ScootLayout.lean`; the exhaustive differential test in
//! `crates/scoot-core/src/layout.rs` compares the two implementations over a
//! million shapes.

#[path = "../../../crates/scoot-core/src/layout.rs"]
pub mod layout;

#[cfg(kani)]
extern crate kani;

#[cfg(kani)]
mod proofs {
    use super::layout;
    use kani::any;

    /// The clamp every caller's minimum goes through, in `i64` so the
    /// harness itself cannot overflow while stating the precondition.
    fn clamped(mins: &[i32], total: i32) -> Vec<i64> {
        let cap = (i64::from(total) - (mins.len() as i64 - 1)).max(1);
        mins.iter()
            .map(|&m| i64::from(m).clamp(1, cap))
            .collect()
    }

    fn fills_a_column(total: i32, mins: &[i32]) {
        let wanted = clamped(mins, total);
        let fit: i64 = wanted.iter().sum();
        kani::assume(fit <= i64::from(total));

        let out = layout::distribute(total, mins);

        assert_eq!(out.len(), mins.len());
        let got: i64 = out.iter().map(|&h| i64::from(h)).sum();
        assert_eq!(got, i64::from(total), "distribute must not lose a pixel");
        for (size, &floor) in out.iter().zip(&wanted) {
            assert!(*size >= 1, "a window may never get a zero-height slot");
            assert!(
                i64::from(*size) >= floor,
                "a window fell below its minimum"
            );
        }
    }

    #[kani::proof]
    #[kani::unwind(10)]
    fn distribute_fills_one_window() {
        let total: i32 = any();
        fills_a_column(total, &[any()]);
    }

    #[kani::proof]
    #[kani::unwind(10)]
    fn distribute_fills_two_windows() {
        let total: i32 = any();
        fills_a_column(total, &[any(), any()]);
    }

    #[kani::proof]
    #[kani::unwind(10)]
    fn distribute_fills_three_windows() {
        let total: i32 = any();
        fills_a_column(total, &[any(), any(), any()]);
    }
}
