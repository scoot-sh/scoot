//! How a dmenu row draws a tab: as spaces to the next tab stop.
//!
//! The stdin line itself is never changed: it is what a pick prints and
//! what the matcher ranks. Only the drawn copy expands its tabs, the way
//! fuzzel, rofi and wofi draw them.

/// Columns between tab stops, as fuzzel's default `tabs` and a terminal.
pub const TAB_STOP: usize = 8;

/// Writes `line` into `out` (cleared first) with each tab expanded to
/// spaces up to the next [`TAB_STOP`] column (columns count characters),
/// stopping at the last character that fits in `cap` bytes. Reuses
/// `out`: once it holds `cap` bytes of capacity, nothing allocates.
pub fn expand_into(line: &str, cap: usize, out: &mut String) {
    out.clear();
    let mut column = 0usize;
    for char in line.chars() {
        if char == '\t' {
            let spaces = TAB_STOP - column % TAB_STOP;
            let room = cap.saturating_sub(out.len());
            for _ in 0..spaces.min(room) {
                out.push(' ');
            }
            if spaces > room {
                return;
            }
            column += spaces;
        } else {
            if out.len() + char.len_utf8() > cap {
                return;
            }
            out.push(char);
            column += 1;
        }
    }
}

/// The byte of [`expand_into`]'s output (same `cap`) that byte `at` of
/// `line` lands on: a highlight span over the line moves onto the drawn
/// text this way. An offset inside a character rounds up to the next
/// one; past the drawn text it is the drawn text's end. Always a
/// character boundary of the output, never a panic.
pub fn display_offset(line: &str, at: usize, cap: usize) -> usize {
    let mut column = 0usize;
    let mut drawn = 0usize;
    for (start, char) in line.char_indices() {
        if start >= at {
            return drawn;
        }
        let (width, columns) = if char == '\t' {
            let spaces = TAB_STOP - column % TAB_STOP;
            (spaces, spaces)
        } else {
            (char.len_utf8(), 1)
        };
        if drawn + width > cap {
            // The cut: a tab fills to the cap with spaces (one byte
            // each), anything else stops before it.
            return if char == '\t' { cap } else { drawn };
        }
        drawn += width;
        column += columns;
    }
    drawn
}

#[cfg(test)]
mod tests;
