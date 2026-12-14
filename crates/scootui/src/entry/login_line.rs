//! The user picker's login line, cut to fit its row without losing what
//! tells it apart: the lab's `login-line.ts`, pinned by the shared
//! `lab/tests/fixtures/user-rows.json`.
//!
//! A flagged row (its name or login looks like another's) shows its login
//! [`reveal`](crate::bound_text::reveal_into)ed under the name. Where that
//! line is too wide, a plain end cut can draw two flagged logins alike
//! (they differ only past it), so the cut keeps, for each row, its
//! *points*: every place its login first differs from another flagged
//! login (the four earliest), and its first escape. Around them:
//!
//! - the first [`HEAD_CHARS`] characters;
//! - [`BEFORE_CHARS`] before each point, the point, and [`AFTER_CHARS`]
//!   after it; after the last point, as much as keeps the line within
//!   [`LINE_CHARS`];
//! - every other run is one `…` (a lone one-character run is kept: the
//!   `…` would hide nothing). A login's own `…` is revealed, so a `…` on
//!   the line is always a cut.
//!
//! Every choice before a point depends only on the login before it, and
//! two flagged logins share every point before the first place they
//! differ, which is a point of both. So their lines are the same up to
//! that place and differ there: no two flagged rows draw the same line.
//! (When [`MAX_POINTS`] points come first, both lose it alike: a group of
//! up to four flagged rows never does.) Up to three one-character points
//! keep the line within [`LINE_CHARS`], which fits the row for any glyph
//! up to one em; more points, escapes among them, or wider glyphs fall
//! back on the paint's end cut.
//!
//! Run once when the list arrives, never per frame.

use crate::bound_text::{reveal_char, revealed};
use crate::surface::auth::USER_NAME_MAX;

/// The login line's size, in px (the paint's `SUB_SIZE`).
pub(super) const LINE_SIZE: u32 = 12;
/// The most characters a cut line aims at: the narrowest row's width in
/// ems of the line's size, so any glyph up to one em fits.
pub(super) const LINE_CHARS: usize = (USER_NAME_MAX / LINE_SIZE) as usize;
/// The characters a cut line starts with.
pub(super) const HEAD_CHARS: usize = 6;
/// The characters kept before each point.
pub(super) const BEFORE_CHARS: usize = 2;
/// The characters kept after each point but the last.
pub(super) const AFTER_CHARS: usize = 1;
/// The most points a row keeps: its earliest.
pub(super) const MAX_POINTS: usize = 4;

const ELLIPSIS: char = '\u{2026}';

/// How many characters [`reveal_char`] writes for `c`.
fn revealed_chars(c: char) -> usize {
    if !revealed(c) {
        return 1;
    }
    let digits = match c as u32 {
        0..=0xffff => 4,
        0x1_0000..=0xf_ffff => 5,
        _ => 6,
    };
    digits + 4
}

/// How many leading characters `a` and `b` share.
pub(super) fn shared_chars(a: &str, b: &str) -> usize {
    a.chars().zip(b.chars()).take_while(|(x, y)| x == y).count()
}

/// Each login's points (character indices, ascending, at most
/// [`MAX_POINTS`]): where it first differs from each other login, and its
/// first revealed character; `[0]` when there is neither.
pub(super) fn points(logins: &[&str]) -> Vec<Vec<usize>> {
    let n = logins.len();
    // Sorted, a login's first difference from another is the least of the
    // neighbours' shared runs between them: walk out from each until it
    // reaches 0.
    let mut order: Vec<usize> = (0..n).collect();
    order.sort_by(|&a, &b| logins[a].cmp(logins[b]));
    let shared: Vec<usize> = order
        .windows(2)
        .map(|w| shared_chars(logins[w[0]], logins[w[1]]))
        .collect();
    let mut out = vec![Vec::new(); n];
    for (rank, &row) in order.iter().enumerate() {
        let found = &mut out[row];
        let mut least = usize::MAX;
        for &s in shared[..rank].iter().rev() {
            least = least.min(s);
            found.push(least);
            if least == 0 {
                break;
            }
        }
        least = usize::MAX;
        for &s in &shared[rank..] {
            least = least.min(s);
            found.push(least);
            if least == 0 {
                break;
            }
        }
        if let Some(escape) = logins[row].chars().position(revealed) {
            found.push(escape);
        }
        found.sort_unstable();
        found.dedup();
        found.truncate(MAX_POINTS);
        if found.is_empty() {
            found.push(0);
        }
    }
    out
}

/// The cut line of `login` (a bounded head of it; `more` when the login
/// goes on past it) keeping `points`, into `out` (cleared first). A login
/// whose whole line is within [`LINE_CHARS`] is that line.
pub(super) fn cut_into(login: &str, more: bool, points: &[usize], out: &mut String) {
    out.clear();
    let widths: Vec<usize> = login.chars().map(revealed_chars).collect();
    let n = widths.len();
    if !more && widths.iter().sum::<usize>() <= LINE_CHARS {
        login.chars().for_each(|c| reveal_char(c, out));
        return;
    }
    let mut keep = vec![false; n];
    let mut chars = 0;
    for (k, &w) in keep.iter_mut().zip(&widths) {
        chars += w;
        if chars > HEAD_CHARS {
            break;
        }
        *k = true;
    }
    let last = points.last().copied().unwrap_or(0).min(n);
    for &p in points {
        let p = p.min(n);
        let (mut j, mut chars) = (p, 0);
        while j > 0 && chars + widths[j - 1] <= BEFORE_CHARS {
            j -= 1;
            chars += widths[j];
            keep[j] = true;
        }
        if p == n {
            continue;
        }
        keep[p] = true;
        if p != last {
            let (mut k, mut chars) = (p + 1, 0);
            while k < n && chars + widths[k] <= AFTER_CHARS {
                chars += widths[k];
                keep[k] = true;
                k += 1;
            }
        }
    }
    // After the last point, as much as the line holds: only past every
    // point, so nothing before a point depends on it.
    let mut t = last + 1;
    while t < n {
        if !keep[t] {
            keep[t] = true;
            if line_chars(&keep, &widths, more) > LINE_CHARS {
                keep[t] = false;
                break;
            }
        }
        t += 1;
    }
    // A one-character run is drawn: its `…` would hide nothing.
    for i in 0..n {
        let alone = !keep[i]
            && widths[i] == 1
            && (i == 0 || keep[i - 1])
            && (i + 1 == n || keep[i + 1])
            && (i + 1 < n || !more);
        if alone {
            keep[i] = true;
        }
    }
    let mut gap = false;
    for (c, &k) in login.chars().zip(&keep) {
        if k {
            reveal_char(c, out);
            gap = false;
        } else if !gap {
            out.push(ELLIPSIS);
            gap = true;
        }
    }
    if more && !gap {
        out.push(ELLIPSIS);
    }
}

/// The characters a cut line keeping `keep` draws: the kept characters
/// and one `…` per run left out.
fn line_chars(keep: &[bool], widths: &[usize], more: bool) -> usize {
    let mut chars = 0;
    let mut gap = false;
    for (&k, &w) in keep.iter().zip(widths) {
        if k {
            chars += w;
            gap = false;
        } else if !gap {
            chars += 1;
            gap = true;
        }
    }
    chars + usize::from(more && !gap)
}
