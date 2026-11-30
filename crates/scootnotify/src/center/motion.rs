//! The center's row motion: a row that leaves (dismissed, cleared, put
//! back as a card) slides out toward the panel's near edge, the side of
//! the output it sits on, fading as it goes, and once it is half-way out
//! the rows under it close the gap on the look's spring. Nothing else moves: an arrival appears in
//! place, and a collapse closes its gap without a slide (its rows are not
//! gone, only folded).
//!
//! **Nothing at rest.** [`Motion`] holds an offset per row of the current
//! panel only while something moves, and the rows that left (ghosts) only
//! until they land; once everything has landed it holds no memory and the
//! center draws nothing until the next change. Each frame reads the
//! offsets (a multiply each, no allocation); only [`Motion::retarget`],
//! which runs on a content change, allocates.
//!
//! **Reduced motion.** A look with `motion = "none"` has no timing: the
//! center never retargets, so a dismissed row is simply gone in the next
//! frame and the rows under it are at their place at once. scoot has no
//! separate reduced-motion switch yet; when it lands it reaches here
//! through the same timing.
//!
//! Everything is in logical pixels; the paint maps them through its
//! [`Dev`](crate::view::dev::Dev). Nothing reads a clock: every query
//! takes `now`.

use std::time::Instant;

use scootui::motion::{Settle, Timing};

use super::layout::{Panel, Row, RowKey, RowKind};

/// How far a leaving row travels toward the panel's near edge, logical
/// pixels: far enough to read as going away, short of the panel's edge
/// at the default width.
pub const SLIDE_OUT: f32 = 56.0;
/// At most this many leaving groups of rows are kept: a flood of
/// dismissals snaps the oldest away rather than holding an unbounded
/// number.
pub const MAX_GHOSTS: usize = 8;

/// Rows that left, drawn where they were until they land.
#[derive(Debug)]
pub struct Ghost {
    /// The rows, in the content coordinates of the layout they left
    /// (a group's head row carries its block).
    pub rows: Vec<Row>,
    /// How far below its place each was drawn when it left, logical
    /// pixels (a row still closing an earlier gap).
    pub dy: i32,
    start: Instant,
}

/// The motion state (see the module docs).
#[derive(Debug, Default)]
pub struct Motion {
    /// Per row of the current panel: how far it is drawn below its place,
    /// and, for a group's head row, how far its block's bottom is drawn
    /// below its own; each settles to zero. Empty at rest.
    offsets: Vec<(Settle, Settle)>,
    ghosts: Vec<Ghost>,
}

/// Where a leaving row is drawn at `away` of the way out (0 at its place,
/// 1 gone): its horizontal offset toward `side` (+1 right, -1 left) and its
/// opacity.
pub fn leaving(away: f32, side: f32) -> (i32, u8) {
    let away = away.clamp(0.0, 1.0);
    (
        (side * SLIDE_OUT * away).round() as i32,
        ((1.0 - away) * 255.0).round() as u8,
    )
}

impl Motion {
    /// Whether anything is in flight (a frame is owed).
    pub fn moving(&self) -> bool {
        !self.offsets.is_empty() || !self.ghosts.is_empty()
    }

    /// The rows that are leaving.
    pub fn ghosts(&self) -> &[Ghost] {
        &self.ghosts
    }

    /// Drops everything in flight (a re-theme, a close): rows snap to their
    /// place.
    pub fn clear(&mut self) {
        self.offsets = Vec::new();
        self.ghosts = Vec::new();
    }

    /// How far row `index` of the current panel is drawn below its place at
    /// `now`, logical pixels.
    pub fn row_dy(&self, index: usize, timing: &Timing, now: Instant) -> i32 {
        self.offsets
            .get(index)
            .map_or(0, |(dy, _)| dy.value(timing, now).round() as i32)
    }

    /// How far the block of the group whose head is row `index` reaches below
    /// its own bottom at `now` (past the head row's own offset), logical pixels.
    pub fn block_dy(&self, index: usize, timing: &Timing, now: Instant) -> i32 {
        self.offsets
            .get(index)
            .map_or(0, |(_, bottom)| bottom.value(timing, now).round() as i32)
    }

    /// Where `ghost` is drawn at `now` (see [`leaving`]).
    pub fn ghost_pose(ghost: &Ghost, exit: &Timing, now: Instant, side: f32) -> (i32, u8) {
        leaving(exit.eased(ghost.start, now), side)
    }

    /// Moves the motion on to `now`: drops the ghosts that landed, and the
    /// offsets once every one is zero. Returns whether anything still
    /// moves. Allocates nothing (dropping a landed ghost frees its rows).
    pub fn step(&mut self, timing: &Timing, exit: &Timing, now: Instant) -> bool {
        self.ghosts.retain(|ghost| !exit.settled(ghost.start, now));
        if self
            .offsets
            .iter()
            .all(|(dy, bottom)| dy.settled(timing, now) && bottom.settled(timing, now))
        {
            self.offsets = Vec::new();
        }
        if self.ghosts.is_empty() && self.ghosts.capacity() > 0 {
            self.ghosts = Vec::new();
        }
        self.moving()
    }

    /// The layout moved from `old` to `new` at `now`: every row both
    /// hold is drawn where it was and settles to its new place, and the
    /// rows of `old` that `gone` says left the ring become ghosts, drawn
    /// where they were (a row hidden by a collapse is not gone: it just
    /// stops being drawn). Takes `old`'s rows. Allocates: content change
    /// only.
    pub fn retarget(
        &mut self,
        old: &mut Panel,
        new: &Panel,
        timing: &Timing,
        now: Instant,
        gone: impl Fn(RowKey<'_>) -> bool,
    ) {
        let old_rows = std::mem::take(&mut old.rows);
        // Where each old row was drawn, this instant.
        let drawn: Vec<(i64, i64)> = old_rows
            .iter()
            .enumerate()
            .map(|(index, row)| {
                let dy = i64::from(self.row_dy(index, timing, now));
                let bottom = match &row.kind {
                    RowKind::Group(group) => {
                        i64::from(group.block.y)
                            + i64::from(group.block.height)
                            + dy
                            + i64::from(self.block_dy(index, timing, now))
                    }
                    _ => 0,
                };
                (i64::from(row.rect.y) + dy, bottom)
            })
            .collect();
        let left = |row: &Row| {
            row.key().is_some_and(|key| {
                gone(key)
                    && !new
                        .rows
                        .iter()
                        .any(|candidate| candidate.key() == Some(key))
            })
        };
        // A row leaving goes first: the gap closes once it is half-way out
        // (and faint), so the rows under it never run into it.
        let close_at = if old_rows.iter().any(&left) {
            now.checked_add(timing.duration() / 2).unwrap_or(now)
        } else {
            now
        };
        let mut offsets = Vec::with_capacity(new.rows.len());
        let mut any = false;
        for row in &new.rows {
            let found = row.key().and_then(|key| {
                old_rows
                    .iter()
                    .position(|candidate| candidate.key() == Some(key))
            });
            let (dy, bottom) = match (found, &row.kind) {
                (Some(at), kind) => {
                    let (was_y, was_bottom) = drawn[at];
                    let dy = was_y - i64::from(row.rect.y);
                    let bottom = match kind {
                        RowKind::Group(group) => {
                            let now_bottom =
                                i64::from(group.block.y) + i64::from(group.block.height) + dy;
                            was_bottom - now_bottom
                        }
                        _ => 0,
                    };
                    (dy, bottom)
                }
                (None, _) => (0, 0),
            };
            any |= dy != 0 || bottom != 0;
            offsets.push((
                Settle::new(dy as f32, close_at),
                Settle::new(bottom as f32, close_at),
            ));
        }
        // The rows that left the ring, in runs: a group's head and its
        // rows leave together, as one ghost.
        let mut run: Vec<Row> = Vec::new();
        let mut run_dy = 0i32;
        let mut ghosts = std::mem::take(&mut self.ghosts);
        for (index, row) in old_rows.into_iter().enumerate() {
            let left = row.key().is_some_and(|key| {
                gone(key)
                    && !new
                        .rows
                        .iter()
                        .any(|candidate| candidate.key() == Some(key))
            });
            if left {
                if run.is_empty() {
                    run_dy = (drawn[index].0 - i64::from(row.rect.y)) as i32;
                }
                run.push(row);
            } else if !run.is_empty() {
                ghosts.push(Ghost {
                    rows: std::mem::take(&mut run),
                    dy: run_dy,
                    start: now,
                });
            }
        }
        if !run.is_empty() {
            ghosts.push(Ghost {
                rows: run,
                dy: run_dy,
                start: now,
            });
        }
        if ghosts.len() > MAX_GHOSTS {
            let excess = ghosts.len() - MAX_GHOSTS;
            ghosts.drain(..excess);
        }
        self.ghosts = ghosts;
        self.offsets = if any { offsets } else { Vec::new() };
    }
}

#[cfg(test)]
mod tests;
