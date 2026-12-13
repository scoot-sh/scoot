//! A dmenu pick through the panel: what Enter and a click print is the
//! stdin line byte for byte, tab included, whatever the row drew (cliphist
//! `decode` reads its `id<TAB>` back off that line).

use crate::dmenu::{DmenuUi, lines};
use crate::layout::Layout;
use crate::look::Look;
use crate::panel::{App, Exit, LaunchCtx, Model};
use crate::stage::Effects;

const KEY_RETURN: u32 = 0xff0d;

fn app(model: DmenuUi) -> App {
    let look = Look::default();
    let layout = Layout::dmenu(look.font_size_px);
    App::new(
        None,
        Model::Dmenu(model),
        300,
        layout.height(6),
        layout,
        6,
        LaunchCtx {
            state_home: None,
            home: None,
            display_set: false,
        },
        None,
        "",
        String::new(),
        Vec::new(),
        Effects::off(),
    )
}

#[test]
fn enter_on_a_cliphist_row_prints_the_line_with_its_tab() {
    let input = b"4\tthree-third\n3\ttwo-second\n";
    let mut app = app(DmenuUi::open(lines::split_input(input), 6, true, false));
    app.apply_press(KEY_RETURN, "\r");
    match &app.exit {
        Some(Exit::Print(text)) => assert_eq!(text.as_bytes(), b"4\tthree-third\n"),
        _ => panic!("Enter on a row prints its line"),
    }
}
