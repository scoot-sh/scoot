//! Which output shows the card, when there are several.

#[cfg(test)]
mod tests;

/// One output, as [`card_output`] weighs it.
#[derive(Debug, Clone, Copy)]
pub struct CardCandidate<'a> {
    pub global: u32,
    pub name: Option<&'a str>,
    /// Its surface has been configured (it can draw).
    pub configured: bool,
    /// Its panel is on (`zwlr_output_power_v1`; true without it).
    pub lit: bool,
}

/// The output that shows the card: the configured output named `start`
/// (`--output NAME`), whichever output has the keyboard; else the one
/// whose surface has the keyboard (`focus`); else the first
/// configured one. Keys reach the field from any of the surfaces, so the
/// card need not be where the keyboard is.
///
/// The rule runs over the outputs whose panel is on first, so the card
/// never sits on a dark panel while another is lit: a named output that
/// is off gives the card up until it comes back on. With every panel
/// off, it runs over them all.
pub fn card_output<'a>(
    focus: Option<u32>,
    start: Option<&str>,
    outputs: impl Iterator<Item = CardCandidate<'a>> + Clone,
) -> Option<u32> {
    card_output_among(focus, start, outputs.clone().filter(|o| o.lit))
        .or_else(|| card_output_among(focus, start, outputs))
}

/// [`card_output`]'s rule over `outputs`, lit or not.
fn card_output_among<'a>(
    focus: Option<u32>,
    start: Option<&str>,
    outputs: impl Iterator<Item = CardCandidate<'a>> + Clone,
) -> Option<u32> {
    let mut configured = outputs.clone().filter(|o| o.configured);
    if let Some(start) = start
        && let Some(named) = configured.clone().find(|o| o.name == Some(start))
    {
        return Some(named.global);
    }
    if let Some(focus) = focus
        && outputs.clone().any(|o| o.global == focus)
    {
        return Some(focus);
    }
    configured.next().map(|o| o.global)
}
