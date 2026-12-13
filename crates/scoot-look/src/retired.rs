//! Looks retired from the shipped catalog, each with the shipped look that
//! replaced it.
//!
//! A retired name keeps working wherever a user could have written it
//! down: `scoot look apply`, `scoot msg look-apply`, `look auto`'s light
//! and dark looks, a user look's `extends`, `look new --from` and
//! `--base`. Each of those resolves the name through [`migrate`]: a look
//! the catalog still holds under that name always wins (a user's own
//! `hearth` is theirs), and only a name the catalog lacks follows its
//! replacement, with [`note`] said once to the user. The Nix modules carry
//! the same table (`nix/lib/look-shipped.nix`); change both together (a
//! test compares them).

/// `(retired, replacement)`, every replacement a shipped look. The six
/// looks built on agent-generated wallpapers (frostline to sumi) were
/// deleted for human-made art only; all six were dark, so each goes to the
/// default look, as do the names they had replaced.
pub const RETIRED: &[(&str, &str)] = &[
    ("frostline", "afterglow"),
    ("ginger-night", "afterglow"),
    ("graphite", "afterglow"),
    ("hearth", "afterglow"),
    ("matte-ink", "afterglow"),
    ("moonrise", "afterglow"),
    ("music-desk", "linen"),
    ("nocturne", "afterglow"),
    ("radial-burst", "afterglow"),
    ("sumi", "afterglow"),
    ("vinyl-sunset", "afterglow"),
];

/// The shipped look that replaced `name`, if `name` was retired.
pub fn replacement(name: &str) -> Option<&'static str> {
    RETIRED
        .iter()
        .find(|(retired, _)| *retired == name)
        .map(|(_, new)| *new)
}

/// The name to look up for `name`, given what the catalog holds: `name`
/// itself when the catalog has it or it was never retired, else its
/// replacement when the catalog has that. `None` means no rename (look up
/// `name` as given, which refuses as unknown when it is missing).
pub fn migrate(name: &str, has: impl Fn(&str) -> bool) -> Option<&'static str> {
    if has(name) {
        return None;
    }
    replacement(name).filter(|new| has(new))
}

/// The one line said when a retired name resolves to its replacement.
pub fn note(retired: &str, replacement: &str) -> String {
    format!(
        "`{retired}` is retired from scoot's shipped looks: using `{replacement}`, which replaced it \
         (name `{replacement}` to stop this note)"
    )
}

/// The refusal for a chain that comes back to itself through a retired
/// name: a look named like a replacement (`afterglow`) that extends a look it
/// replaced (`hearth`), which now means itself.
pub fn cycle_message(chain: &[String], retired: &str, replacement: &str) -> String {
    format!(
        "extends cycle: {} -> {retired} (`{retired}` is retired and now means `{replacement}`, \
         this look itself): rename this look, or extend another look",
        chain.join(" -> ")
    )
}

#[cfg(test)]
mod tests;
