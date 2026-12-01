//! The picker's state: which looks the filter shows, which one is focused
//! and which wallpaper it wears, and what the picker opened on. Pure: no
//! Wayland, no I/O, and no allocation per key once open (the shown list
//! keeps its capacity, the wallpaper list is index arithmetic).
//!
//! The model is the design lab's (`lab/src/scene/picker/model.ts`): looks
//! are columns, and the focused column's wallpapers are its own first,
//! then every other look's in catalog order. Moving between looks resets
//! the wallpaper to the look's own; neither axis wraps.

use super::catalog::PickLook;

#[cfg(test)]
pub(crate) mod tests;

/// The longest filter, in characters: past it typing is ignored.
pub const QUERY_MAX: usize = 64;

/// What the picker opened on: Esc puts exactly this back.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Original {
    /// The recorded look (`None`: no look applied yet).
    pub look: Option<String>,
    /// The look whose wallpaper it wore (`None`: its own).
    pub wallpaper: Option<String>,
}

/// A look and the wallpaper it wears: what a preview applies and Enter
/// keeps. `wallpaper` is `None` for the look's own.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Choice<'a> {
    pub look: &'a str,
    pub wallpaper: Option<&'a str>,
}

#[derive(Debug)]
pub struct Model {
    looks: Vec<PickLook>,
    query: String,
    /// Indices into `looks` the filter shows, in catalog order.
    shown: Vec<usize>,
    /// Index into `shown`.
    focus: usize,
    /// Index into the focused look's wallpapers (0: its own).
    wall: usize,
    original: Original,
}

/// Whether `query` is a subsequence of `text`, ignoring case: "agl" finds
/// "Afterglow". Allocates nothing.
fn subsequence(text: &str, query: &str) -> bool {
    let mut wanted = query.chars().flat_map(char::to_lowercase).peekable();
    for c in text.chars().flat_map(char::to_lowercase) {
        match wanted.peek() {
            Some(&w) if w == c => {
                wanted.next();
            }
            Some(_) => {}
            None => return true,
        }
    }
    wanted.peek().is_none()
}

/// Whether `look` matches `query`: by name or title; an empty or blank
/// query matches everything.
pub fn matches(look: &PickLook, query: &str) -> bool {
    let query = query.trim();
    query.is_empty() || subsequence(&look.name, query) || subsequence(&look.title, query)
}

impl Model {
    /// The picker over `looks`, focused on what is applied (`original`),
    /// or the first look when nothing is or it is gone.
    pub fn new(looks: Vec<PickLook>, original: Original) -> Self {
        let mut model = Self {
            shown: Vec::with_capacity(looks.len()),
            looks,
            query: String::with_capacity(QUERY_MAX * 4),
            focus: 0,
            wall: 0,
            original,
        };
        model.refilter(None);
        if let Some(name) = model.original.look.clone() {
            let _ = model.focus_look(&name);
            if let Some(from) = model.original.wallpaper.clone() {
                let _ = model.focus_wallpaper(&from);
            }
        }
        model
    }

    pub fn looks(&self) -> &[PickLook] {
        &self.looks
    }

    pub fn query(&self) -> &str {
        &self.query
    }

    pub fn original(&self) -> &Original {
        &self.original
    }

    /// The looks the filter shows, as indices into [`Model::looks`].
    pub fn shown(&self) -> &[usize] {
        &self.shown
    }

    /// The focused column (an index into [`Model::shown`]), `None` when
    /// nothing matches.
    pub fn focus(&self) -> Option<usize> {
        (!self.shown.is_empty()).then_some(self.focus)
    }

    /// The focused look, if any matches.
    pub fn focused(&self) -> Option<&PickLook> {
        self.focused_index().and_then(|i| self.looks.get(i))
    }

    fn focused_index(&self) -> Option<usize> {
        self.shown.get(self.focus).copied()
    }

    /// How many wallpapers the focused look can wear: every look's.
    pub fn wallpaper_count(&self) -> usize {
        if self.shown.is_empty() {
            0
        } else {
            self.looks.len()
        }
    }

    /// The focused wallpaper (an index into the focused look's list: 0 is
    /// its own).
    pub fn wall(&self) -> usize {
        self.wall
    }

    /// The look whose wallpaper sits at `k` in the focused look's list:
    /// the look itself first, then every other in catalog order.
    pub fn wallpaper_look(&self, k: usize) -> Option<&PickLook> {
        let f = self.focused_index()?;
        let at = if k == 0 {
            f
        } else if k - 1 < f {
            k - 1
        } else {
            k
        };
        self.looks.get(at)
    }

    /// What the focus would apply.
    pub fn choice(&self) -> Option<Choice<'_>> {
        let look = self.focused()?;
        let wallpaper = (self.wall > 0)
            .then(|| self.wallpaper_look(self.wall))
            .flatten()
            .map(|worn| worn.name.as_str());
        Some(Choice {
            look: &look.name,
            wallpaper,
        })
    }

    /// Rebuilds the shown list for the query, keeping the focus on `keep`
    /// (a look index) while it still matches, else the first match; the
    /// wallpaper goes back to the look's own when the focused look changes.
    fn refilter(&mut self, keep: Option<usize>) {
        self.shown.clear();
        for (i, look) in self.looks.iter().enumerate() {
            if matches(look, &self.query) {
                self.shown.push(i);
            }
        }
        match keep.and_then(|look| self.shown.iter().position(|&i| i == look)) {
            Some(at) => self.focus = at,
            None => {
                self.focus = 0;
                self.wall = 0;
            }
        }
    }

    /// Types `c` into the filter. `false` when it changed nothing (the
    /// filter is full, or `c` is a control character).
    pub fn type_char(&mut self, c: char) -> bool {
        if c.is_control() || self.query.chars().count() >= QUERY_MAX {
            return false;
        }
        let keep = self.focused_index();
        self.query.push(c);
        self.refilter(keep);
        true
    }

    /// Deletes the filter's last character. `false` when it was empty.
    pub fn backspace(&mut self) -> bool {
        let keep = self.focused_index();
        if self.query.pop().is_none() {
            return false;
        }
        self.refilter(keep);
        true
    }

    /// Replaces the filter (`query` agent request): at most
    /// [`QUERY_MAX`] characters, control characters dropped.
    pub fn set_query(&mut self, query: &str) {
        let keep = self.focused_index();
        self.query.clear();
        for c in query.chars().filter(|c| !c.is_control()).take(QUERY_MAX) {
            self.query.push(c);
        }
        self.refilter(keep);
    }

    /// Moves between looks by `dx` columns, clamped. `true` when the focus
    /// moved.
    pub fn move_look(&mut self, dx: i32) -> bool {
        if self.shown.is_empty() {
            return false;
        }
        let last = self.shown.len() - 1;
        let to = (self.focus as i64 + i64::from(dx)).clamp(0, last as i64) as usize;
        if to == self.focus {
            return false;
        }
        self.focus = to;
        self.wall = 0;
        true
    }

    /// Moves through the focused look's wallpapers by `dy`, clamped.
    pub fn move_wall(&mut self, dy: i32) -> bool {
        let n = self.wallpaper_count();
        if n == 0 {
            return false;
        }
        let to = (self.wall as i64 + i64::from(dy)).clamp(0, (n - 1) as i64) as usize;
        if to == self.wall {
            return false;
        }
        self.wall = to;
        true
    }

    /// Focuses the shown look named `name`, its own wallpaper.
    pub fn focus_look(&mut self, name: &str) -> Result<(), String> {
        let at = self
            .shown
            .iter()
            .position(|&i| self.looks.get(i).is_some_and(|look| look.name == name))
            .ok_or_else(|| format!("no look named `{name}` is shown"))?;
        if at != self.focus {
            self.wall = 0;
        }
        self.focus = at;
        Ok(())
    }

    /// Focuses the wallpaper of the look named `from` (`own`, or the
    /// focused look's own name, is its own).
    pub fn focus_wallpaper(&mut self, from: &str) -> Result<(), String> {
        let n = self.wallpaper_count();
        if n == 0 {
            return Err("no look is focused".to_owned());
        }
        if from == "own" {
            self.wall = 0;
            return Ok(());
        }
        let at = (0..n)
            .find(|&k| self.wallpaper_look(k).is_some_and(|look| look.name == from))
            .ok_or_else(|| format!("no look named `{from}` has a wallpaper to wear"))?;
        self.wall = at;
        Ok(())
    }
}
