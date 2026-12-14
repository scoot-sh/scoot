//! The user picker's login line, cut to fit its row without losing what
//! tells it apart: the lab's `login-line.ts`, pinned by the shared
//! `lab/tests/fixtures/user-rows.json`.
//!
//! A flagged row (its name or login looks like another's) shows its login
//! [`reveal`](crate::bound_text::reveal_into)ed under the name. Where that
//! line is too wide, a plain end cut can draw two flagged logins alike
//! (they differ only past it), so the cut keeps, for each row, its
//! *points*: every place its login first differs from another flagged
//! login (the [`MAX_POINTS`] earliest), and its first escape. The cut line
//! is at most [`LINE_CHARS`] characters, its final `…` included:
//!
//! - the first [`HEAD_CHARS`] characters;
//! - then, point by point from the first, [`BEFORE_CHARS`] before it and
//!   the point itself, while the line still fits; the first point that
//!   does not fit ends the points;
//! - after the last point kept, as much as still fits;
//! - every other run is one `…` (a lone one-character run is kept: the
//!   `…` would hide nothing). A login's own `…` is revealed, so a `…` on
//!   the line is always a cut.
//!
//! Every choice up to a point depends only on the login up to it, and two
//! flagged logins share every point before the first place they differ,
//! which is a point of both. So their lines match up to that place, and
//! differ there when either keeps it. When neither does (too many points
//! or escapes before it), or a line too wide in pixels is cut again at
//! its end, two lines can match: the picker checks the lines it will draw
//! ([`UserPicker::fit_login_lines`](super::UserPicker::fit_login_lines))
//! and, when two are the same, lists nobody, leaving the typed name.
//!
//! Run once when the list arrives, never per frame. Finding the points is
//! O(n log n) time and O(n) memory in the flagged rows.

use crate::bound_text::{reveal_char, revealed};
use crate::surface::auth::USER_NAME_MAX;

/// The login line's size, in px (the paint's `SUB_SIZE`).
pub(super) const LINE_SIZE: u32 = 12;
/// The most characters a cut line has, its `…` included: the narrowest
/// row's width in ems of the line's size, so any glyph up to one em fits.
pub(super) const LINE_CHARS: usize = (USER_NAME_MAX / LINE_SIZE) as usize;
/// The characters a cut line starts with.
pub(super) const HEAD_CHARS: usize = 6;
/// The characters kept before each point.
pub(super) const BEFORE_CHARS: usize = 2;
/// The most points a row keeps: its earliest. More could not fit.
pub(super) const MAX_POINTS: usize = 8;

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

/// For each index of `values`, the up to [`MAX_POINTS`] smallest values met
/// walking out from it (toward the start when `left`, else toward the
/// end), ascending: the running minima's smallest. They are the first
/// nodes, from the root, of the index's chain of nearest strictly smaller
/// values; a monotonic stack finds each parent and a node extends its
/// parent's list, so the whole is linear.
fn smallest_minima(values: &[usize], left: bool) -> Vec<([usize; MAX_POINTS], usize)> {
    let m = values.len();
    let mut out = vec![([0; MAX_POINTS], 0); m];
    let mut stack: Vec<usize> = Vec::new();
    for step in 0..m {
        let i = if left { step } else { m - 1 - step };
        while stack.last().is_some_and(|&top| values[top] >= values[i]) {
            stack.pop();
        }
        let (mut least, mut len) = stack.last().map_or(([0; MAX_POINTS], 0), |&p| out[p]);
        if len < MAX_POINTS {
            least[len] = values[i];
            len += 1;
        }
        out[i] = (least, len);
        stack.push(i);
    }
    out
}

/// Each login's points (character indices, ascending, at most
/// [`MAX_POINTS`]): where it first differs from each other login, and its
/// first revealed character; `[0]` when there is neither.
pub(super) fn points(logins: &[&str]) -> Vec<Vec<usize>> {
    let n = logins.len();
    // Sorted, a login's first difference from another is the least of the
    // neighbours' shared runs between them: the running minima walking out
    // from it, whose smallest each side gives.
    let mut order: Vec<usize> = (0..n).collect();
    order.sort_by(|&a, &b| logins[a].cmp(logins[b]));
    let shared: Vec<usize> = order
        .windows(2)
        .map(|w| shared_chars(logins[w[0]], logins[w[1]]))
        .collect();
    let before = smallest_minima(&shared, true);
    let after = smallest_minima(&shared, false);
    let mut out = vec![Vec::new(); n];
    for (rank, &row) in order.iter().enumerate() {
        let found = &mut out[row];
        if let Some(&(least, len)) = rank.checked_sub(1).and_then(|k| before.get(k)) {
            found.extend_from_slice(&least[..len]);
        }
        if let Some(&(least, len)) = after.get(rank) {
            found.extend_from_slice(&least[..len]);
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

/// The characters a line keeping `keep` draws up to its last kept
/// character: the kept characters and one `…` per run left out before it.
fn body_chars(keep: &[bool], widths: &[usize]) -> usize {
    let mut chars = 0;
    let mut gap = false;
    for (&k, &w) in keep.iter().zip(widths) {
        if k {
            chars += w + usize::from(gap);
            gap = false;
        } else {
            gap = true;
        }
    }
    chars
}

/// The cut line of `login` (a bounded head of it; `more` when the login
/// goes on past it) keeping `points` (ascending), into `out` (cleared
/// first): at most [`LINE_CHARS`] characters. A login whose whole line is
/// within that is that line.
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
    // Room is always left for a final `…`, so whether a point fits depends
    // only on the login up to it.
    let room = LINE_CHARS - 1;
    let mut last = None;
    let mut trial = keep.clone();
    for &p in points {
        let p = p.min(n);
        let (mut j, mut chars) = (p, 0);
        while j > 0 && chars + widths[j - 1] <= BEFORE_CHARS {
            j -= 1;
            chars += widths[j];
            trial[j] = true;
        }
        if p < n {
            trial[p] = true;
        }
        if body_chars(&trial, &widths) > room {
            break;
        }
        keep.copy_from_slice(&trial);
        last = Some(p);
    }
    // After the last point kept (or the head), as much as still fits.
    let mut t = last.map_or_else(|| keep.iter().take_while(|&&k| k).count(), |p| p + 1);
    while t < n {
        if !keep[t] {
            keep[t] = true;
            let end = t + 1 == n && !more;
            if body_chars(&keep, &widths) + usize::from(!end) > LINE_CHARS {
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

/// `line` cut at its end to `room` as `measure` measures it, into a new
/// string: whole when it fits, else the longest run of whole characters
/// and escapes (never half of one) that fits with a final `…`; empty when
/// not even `…` fits.
pub(super) fn end_cut(line: &str, room: u32, measure: &mut impl FnMut(&str) -> u32) -> String {
    if measure(line) <= room {
        return line.to_owned();
    }
    // Where a whole character or escape starts: a `‹` on a login line
    // always opens an escape (a literal one is revealed).
    let mut starts: Vec<usize> = Vec::new();
    let mut inside = false;
    for (i, c) in line.char_indices() {
        if !inside {
            starts.push(i);
        }
        inside = match c {
            '\u{2039}' => true,
            '\u{203a}' => false,
            _ => inside,
        };
    }
    let mut out = String::new();
    for &at in starts.iter().rev() {
        out.clear();
        out.push_str(line[..at].trim_end_matches(ELLIPSIS));
        out.push(ELLIPSIS);
        if measure(&out) <= room {
            return out;
        }
    }
    String::new()
}
