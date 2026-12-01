use super::InputShape;
use crate::outputs::Size;
use crate::paint::Span;
use crate::render::{BarShape, Chrome, Style};
use scootui::effects::{FillStyle, ShadowStyle};
use scootui::paint::Pad;

fn style(shape: BarShape, radius: u32, shadow: ShadowStyle) -> Style {
    Style {
        theme: Default::default(),
        font_size: 14,
        padding: 8,
        spacing: 0,
        separator: 0,
        radius,
        popup_radius: 0,
        opacity: 255,
        shadow,
        fill: FillStyle::Solid,
        timing: scootui::motion::Timing::NONE,
        shape,
        chrome: Chrome::None,
    }
}

const SIZE: Size = Size {
    width: 1000,
    height: 40,
};

#[test]
fn a_square_shadowless_span_bar_keeps_the_default_region() {
    let none = [Span::default(); 3];
    let shape = InputShape::new(
        &style(BarShape::Span, 0, ShadowStyle::None),
        Pad::ZERO,
        SIZE,
        (1000, 40),
        &none,
    );
    assert!(!shape.explicit);
    let round = InputShape::new(
        &style(BarShape::Span, 8, ShadowStyle::None),
        Pad::ZERO,
        SIZE,
        (1000, 40),
        &none,
    );
    assert!(round.explicit);
    assert_eq!(round.columns, [(0, 1000), (0, 0), (0, 0)]);
}

#[test]
fn capsules_take_input_on_themselves_only() {
    // At 2x: device columns halve, the end rounded up.
    let islands = [
        Span { x: 0, width: 301 },
        Span { x: 900, width: 200 },
        Span::default(),
    ];
    let room = Pad {
        top: 0,
        right: 0,
        bottom: 6,
        left: 0,
    };
    let shape = InputShape::new(
        &style(BarShape::Islands, 0, ShadowStyle::Soft),
        room,
        SIZE,
        (2000, 80),
        &islands,
    );
    assert!(shape.explicit);
    assert_eq!(shape.columns, [(0, 151), (450, 100), (0, 0)]);
    assert_eq!((shape.y, shape.height), (0, 34));
    let mut rects = Vec::new();
    shape.rects(&mut rects);
    assert_eq!(
        rects.len(),
        2,
        "one square rect a capsule, none for the empty one"
    );
    assert_eq!(
        (rects[1].x, rects[1].y, rects[1].width, rects[1].height),
        (450, 0, 100, 34)
    );
    // Rounded: corner rows inside each capsule's own columns.
    let shape = InputShape::new(
        &style(BarShape::Islands, 10, ShadowStyle::None),
        Pad::ZERO,
        SIZE,
        (1000, 40),
        &[Span { x: 100, width: 60 }, Span::default(), Span::default()],
    );
    shape.rects(&mut rects);
    assert!(rects.len() > 1);
    for rect in &rects {
        assert!(rect.x >= 100 && rect.x + rect.width <= 160, "{rect:?}");
    }
}

#[test]
fn nothing_shown_is_an_empty_region_and_odd_sizes_never_panic() {
    let none = [Span::default(); 3];
    let shape = InputShape::new(
        &style(BarShape::Island, 14, ShadowStyle::None),
        Pad::ZERO,
        SIZE,
        (1000, 40),
        &none,
    );
    assert!(shape.explicit, "an empty capsule bar takes no input at all");
    let mut rects = vec![];
    shape.rects(&mut rects);
    assert!(rects.is_empty());
    // A zero-sized buffer, or a capsule past the surface: clamped.
    let far = [
        Span {
            x: u32::MAX - 5,
            width: 5,
        },
        Span::default(),
        Span::default(),
    ];
    for device in [(0, 0), (1, 1), (1000, 40)] {
        let shape = InputShape::new(
            &style(BarShape::Island, 14, ShadowStyle::None),
            Pad::ZERO,
            SIZE,
            device,
            &far,
        );
        for (x, w) in shape.columns {
            assert!(x + w <= SIZE.width);
        }
    }
}
