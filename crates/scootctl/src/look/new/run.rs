//! `scoot look new NAME --from-image PATH`: the command's report.

use std::path::Path;

use scoot_look::catalog::discover;
use scoot_look::from_image::{AccentSource, BUSY_LOCAL, BarBand};
use scoot_look::schema::Polarity;

use crate::look::{ImageBase, Look, warn_all};
use crate::output;

/// The busy-bar warning, when the image's bar band is busy and the bar,
/// at `bar_opacity`, lets it show through. An opaque bar hides the image,
/// so a busy band behind it is no warning.
pub(super) fn busy_bar_warning(bar: &BarBand, bar_opacity: f64) -> Option<String> {
    (bar.busy && bar_opacity < 1.0).then(|| {
        format!(
            "the image is busy behind the bar (local lightness spread {:.2}, calm is under {:.2}) \
             and the bar is {:.0} % opaque: crop the image so its top is calmer, or make the bar \
             opaque with `[opacity] bar = 1.0`",
            bar.local,
            BUSY_LOCAL,
            bar_opacity * 100.0
        )
    })
}

/// Generates a user-authored look from an image: the image copied in as its
/// wallpaper, the palette and terminal colors from its pixels. Validated
/// before it is published; a look that does not validate is never
/// published.
pub(in crate::look) fn run_new_from_image(
    look: &Look,
    name: &str,
    image: &Path,
    polarity: Option<Polarity>,
    base: &ImageBase,
) -> Result<(), String> {
    let catalog = discover();
    let made = super::create_from_image(name, image, polarity, base, &catalog)?;
    let validation = &made.validation;
    let mut notes = made.notes.clone();
    notes.extend(validation.notes.iter().cloned());
    let mut warnings = validation.warnings.clone();
    warnings.extend(made.warnings.iter().cloned());
    warnings.extend(busy_bar_warning(&made.generated.bar, made.bar_opacity));
    let valid = made.published;
    let g = &made.generated;
    let print = |line: &str| output::print_line(line).map_err(|error| error.to_string());
    if look.json {
        let mut doc = scoot_look::from_image::to_json(g);
        let extra = serde_json::json!({
            "created": if valid { serde_json::json!(made.dir) } else { serde_json::Value::Null },
            "name": name,
            "image": made.image,
            "extends": made.base,
            "source": image,
            "valid": valid,
            "errors": validation.errors,
            "warnings": warnings,
            "notes": notes,
        });
        if let (Some(doc), serde_json::Value::Object(extra)) = (doc.as_object_mut(), extra) {
            doc.extend(extra);
        }
        print(&serde_json::to_string_pretty(&doc).unwrap_or_default())?;
    } else if valid {
        print(&format!("created: {}", made.dir.display()))?;
        print(&format!(
            "polarity: {} ({})",
            g.polarity.as_str(),
            if g.polarity_from_image {
                "from the image; --dark or --light to choose"
            } else {
                "as asked"
            }
        ))?;
        let source = match g.roles.accent_source {
            AccentSource::Cluster(_) => "from the image",
            AccentSource::Hue(_) => "the image has no color vivid enough: a hue chosen for it",
            AccentSource::Foreground => "the foreground",
        };
        print(&format!(
            "palette: background {}, foreground {}, accent {} ({source})",
            g.roles.background, g.roles.foreground, g.roles.accent
        ))?;
        for warning in &warnings {
            print(&format!("warning: {name}: {warning}"))?;
        }
        if let Some(base) = &made.base {
            print(&format!(
                "extends: {base} (its fonts, bar and shape; --base LOOK for another, --no-base for none)"
            ))?;
        }
        warn_all(&notes);
        output::warn(format_args!(
            "note: edit {}, then `scoot look watch {}` to try it live",
            made.dir.join("look.toml").display(),
            made.dir.display()
        ));
    } else {
        for error in &validation.errors {
            output::warn(format_args!("error: {error}"));
        }
    }
    if valid {
        Ok(())
    } else {
        Err(format!(
            "invalid: {name} (nothing was kept: the generated look did not validate)"
        ))
    }
}
