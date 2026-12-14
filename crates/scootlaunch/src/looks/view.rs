//! The picker's state as an agent reads it ([`super::ipc::View`]).

use scootui::region::Rect;
use scootui::surface::GAP;

use super::app::App;
use super::ipc::{ChoiceView, LookView, View, WallpaperView};

/// `rect` from the pane into the surface's coordinates.
fn surface_rect(rect: Rect) -> [i64; 4] {
    [
        i64::from(rect.x) + i64::from(GAP),
        i64::from(rect.y),
        i64::from(rect.width),
        i64::from(rect.height),
    ]
}

const NONE: [i64; 4] = [0, 0, 0, 0];

pub fn view(app: &App) -> View {
    let model = &app.model;
    let geometry = app.geometry;
    let looks = model.looks();
    let focus = model.focus();
    let original = model.original();
    let looks_view = model
        .shown()
        .iter()
        .enumerate()
        .filter_map(|(i, &index)| {
            let look = looks.get(index)?;
            let rect = geometry.and_then(|g| g.column(i));
            Some(LookView {
                name: look.name.clone(),
                title: look.title.clone(),
                dark: look.dark,
                focused: focus == Some(i),
                current: original.look.as_deref() == Some(look.name.as_str()),
                rect: rect.map_or(NONE, surface_rect),
                visible: rect.is_some(),
            })
        })
        .collect();
    let wallpapers = (0..model.wallpaper_count())
        .filter_map(|k| {
            let look = model.wallpaper_look(k)?;
            let rect = geometry.and_then(|g| g.row(focus?, g.first_row, k));
            Some(WallpaperView {
                from: look.name.clone(),
                own: k == 0,
                focused: k == model.wall(),
                rect: rect.map_or(NONE, surface_rect),
                visible: rect.is_some(),
            })
        })
        .collect();
    let choice = model.choice().map(|c| ChoiceView {
        look: Some(c.look.to_owned()),
        wallpaper: c.wallpaper.map(str::to_owned),
    });
    View {
        ok: true,
        open: app.exit.is_none(),
        shown: app.shown,
        keyboard: app.seat.has_focus(),
        output: app.output().and_then(|o| o.name.clone()),
        size: app.configured.map(|(w, h)| [w, h]),
        margin: [GAP, 0, 0, 0],
        pane: geometry.map_or(NONE, |g| {
            surface_rect(Rect {
                x: 0,
                y: 0,
                width: g.width,
                height: g.height,
            })
        }),
        query: model.query().to_owned(),
        live: app.live_preview,
        focus: choice,
        original: ChoiceView {
            look: original.look.clone(),
            wallpaper: original.wallpaper.clone(),
        },
        applied: app.debounce.applied.as_ref().map(|want| ChoiceView {
            look: Some(want.look.clone()),
            wallpaper: want.wallpaper.clone(),
        }),
        previewing: app.debounce.pending() || app.runner.running.is_some(),
        error: app.error.clone(),
        thumbs_pending: app.thumbs.pending(),
        // A focus move, a filter or a size change leaves a frame to draw:
        // until it is committed the screen still shows the old one.
        thumbs_drawn: app.shown && !app.dirty && app.thumbs.drawn(),
        looks: looks_view,
        wallpapers,
        field: geometry.map_or(NONE, |g| surface_rect(g.field())),
    }
}
