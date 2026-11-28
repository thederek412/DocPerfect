//! The grey CDE/Motif window frame that surrounds the character screen.
//!
//! The program runs without native decorations and paints this frame itself,
//! so it looks the same on every computer. The proportions follow the
//! original 976 x 588 terminal window: a 26-pixel title bar, 6-pixel side
//! borders and a 24-pixel deep bevel at the foot.

use crate::model::Style;
use crate::theme;
use eframe::egui::{
    Align2, Color32, FontId, Painter, Pos2, Rect, Stroke, Vec2,
};

pub const BORDER: f32 = 6.0;
pub const TITLE_H: f32 = 26.0;
pub const PAD: f32 = 2.0;

const FACE: Color32 = Color32::from_rgb(213, 214, 213);
const BRIGHT: Color32 = Color32::from_rgb(255, 255, 255);
const SHADOW: Color32 = Color32::from_rgb(138, 138, 138);
const EDGE: Color32 = Color32::from_rgb(169, 169, 169);
const BLACK: Color32 = Color32::BLACK;

pub fn content_rect(screen: Rect) -> Rect {
    Rect::from_min_max(
        Pos2::new(screen.left() + BORDER, screen.top() + TITLE_H),
        Pos2::new(screen.right() - BORDER, screen.bottom() - BORDER),
    )
}

pub fn title_rect(screen: Rect) -> Rect {
    Rect::from_min_max(
        Pos2::new(screen.left() + 1.0, screen.top() + 1.0),
        Pos2::new(screen.right() - 1.0, screen.top() + TITLE_H - 2.0),
    )
}

pub fn max_button_rect(screen: Rect) -> Rect {
    Rect::from_min_size(
        Pos2::new(screen.right() - 20.0, screen.top() + 2.0),
        Vec2::new(16.0, 20.0),
    )
}

pub fn menu_button_rect(screen: Rect) -> Rect {
    Rect::from_min_size(
        Pos2::new(screen.left() + 2.0, screen.top() + 2.0),
        Vec2::new(16.0, 20.0),
    )
}

/// Edge strips used for resizing a borderless window.
pub fn resize_rects(screen: Rect) -> Vec<(Rect, eframe::egui::ResizeDirection)> {
    use eframe::egui::ResizeDirection as D;
    let g = 6.0;
    let left = Rect::from_min_max(screen.min, Pos2::new(screen.left() + g, screen.bottom() - g));
    let right = Rect::from_min_max(
        Pos2::new(screen.right() - g, screen.top() + g),
        Pos2::new(screen.right(), screen.bottom() - g),
    );
    let top = Rect::from_min_max(
        Pos2::new(screen.left() + g, screen.top()),
        Pos2::new(screen.right() - g, screen.top() + g),
    );
    let bottom = Rect::from_min_max(
        Pos2::new(screen.left() + g, screen.bottom() - g),
        Pos2::new(screen.right() - g, screen.bottom()),
    );
    let nw = Rect::from_min_size(screen.min, Vec2::splat(g));
    let ne = Rect::from_min_size(Pos2::new(screen.right() - g, screen.top()), Vec2::splat(g));
    let sw = Rect::from_min_size(Pos2::new(screen.left(), screen.bottom() - g), Vec2::splat(g));
    let se = Rect::from_min_size(Pos2::new(screen.right() - g, screen.bottom() - g), Vec2::splat(g));
    vec![
        (left, D::West),
        (right, D::East),
        (top, D::North),
        (bottom, D::South),
        (nw, D::NorthWest),
        (ne, D::NorthEast),
        (sw, D::SouthWest),
        (se, D::SouthEast),
    ]
}

pub fn draw(painter: &Painter, screen: Rect, title: &str) {
    let w = screen.width();
    let h = screen.height();
    let at = |x: f32, y: f32| screen.min + Vec2::new(x, y);
    let rect = |x0: f32, y0: f32, x1: f32, y1: f32| {
        Rect::from_min_max(at(x0, y0), at(x1, y1))
    };

    painter.rect_filled(screen, 0.0, BLACK);

    // Title bar face and its raised outer edge.
    painter.rect_filled(rect(1.0, 1.0, w - 1.0, 24.0), 0.0, FACE);
    painter.rect_filled(rect(1.0, 1.0, w - 1.0, 2.0), 0.0, BRIGHT);
    painter.rect_filled(rect(1.0, 23.0, w - 1.0, 24.0), 0.0, FACE);

    // The fine horizontal corrugation of a CDE title bar.
    let stripe_l = 23.0;
    let stripe_r = w - 46.0;
    for i in 0..8 {
        let y = 4.0 + (i as f32) * 2.0;
        painter.rect_filled(rect(stripe_l, y, stripe_r, y + 1.0), 0.0, BRIGHT);
        painter.rect_filled(rect(stripe_l, y + 1.0, stripe_r, y + 2.0), 0.0, SHADOW);
    }
    painter.rect_filled(rect(1.0, 24.0, w - 1.0, 25.0), 0.0, EDGE);
    painter.rect_filled(rect(1.0, 25.0, w - 1.0, 26.0), 0.0, BLACK);

    // Plain label plate in the middle, with the window name. The original
    // window manager placed it a little left of the true centre.
    let cx = w * 0.5 - 11.0;
    let title_font = FontId::new(
        18.0,
        theme::mono_family(Style {
            bold: true,
            ..Style::default()
        }),
    );
    let title_width = painter
        .layout_no_wrap(title.to_owned(), title_font.clone(), BLACK)
        .size()
        .x;
    let half = (title_width * 0.5 + 8.0).max(13.5);
    let plate = rect(cx - half, 4.0, cx + half, 20.0);
    painter.rect_filled(plate, 0.0, FACE);
    painter.text(
        plate.center() + Vec2::new(0.0, 2.0),
        Align2::CENTER_CENTER,
        title,
        title_font,
        BLACK,
    );

    // Window-menu button at the left and maximise/restore at the right.
    draw_button(painter, menu_button_rect(screen));
    let mb = max_button_rect(screen);
    draw_button(painter, mb);
    // The restore symbol: two overlapping little panes.
    let ix = mb.left() + 4.0;
    let iy = mb.top() + 5.0;
    painter.rect_filled(
        Rect::from_min_size(Pos2::new(ix, iy), Vec2::new(9.0, 9.0)),
        0.0,
        BLACK,
    );
    painter.rect_filled(
        Rect::from_min_size(Pos2::new(ix + 1.0, iy + 1.0), Vec2::new(7.0, 7.0)),
        0.0,
        FACE,
    );
    painter.rect_filled(
        Rect::from_min_size(Pos2::new(ix + 4.0, iy + 4.0), Vec2::new(7.0, 7.0)),
        0.0,
        BLACK,
    );
    painter.rect_filled(
        Rect::from_min_size(Pos2::new(ix + 5.0, iy + 5.0), Vec2::new(5.0, 5.0)),
        0.0,
        FACE,
    );

    // Side and bottom borders, light on the inside, shadow on the outside.
    let body_top = 25.0;
    let body_bottom = h - BORDER;
    painter.rect_filled(rect(0.0, 0.0, 1.0, h), 0.0, BLACK);
    painter.rect_filled(rect(1.0, body_top, 2.0, body_bottom), 0.0, BRIGHT);
    painter.rect_filled(rect(2.0, body_top, 4.0, body_bottom), 0.0, FACE);
    painter.rect_filled(rect(4.0, body_top, 5.0, body_bottom), 0.0, EDGE);
    painter.rect_filled(rect(5.0, body_top, 6.0, body_bottom), 0.0, BLACK);

    painter.rect_filled(rect(w - 1.0, 0.0, w, h), 0.0, BLACK);
    painter.rect_filled(rect(w - 6.0, body_top, w - 5.0, body_bottom), 0.0, BLACK);
    painter.rect_filled(rect(w - 5.0, body_top, w - 4.0, body_bottom), 0.0, BRIGHT);
    painter.rect_filled(rect(w - 4.0, body_top, w - 2.0, body_bottom), 0.0, FACE);
    painter.rect_filled(rect(w - 2.0, body_top, w - 1.0, body_bottom), 0.0, EDGE);

    let by = h - BORDER;
    painter.rect_filled(rect(0.0, by, w, by + 1.0), 0.0, BLACK);
    painter.rect_filled(rect(1.0, by + 1.0, w - 1.0, by + 2.0), 0.0, BRIGHT);
    painter.rect_filled(rect(1.0, by + 2.0, w - 1.0, by + 4.0), 0.0, FACE);
    painter.rect_filled(rect(1.0, by + 4.0, w - 1.0, by + 5.0), 0.0, EDGE);
    painter.rect_filled(rect(0.0, h - 1.0, w, h), 0.0, BLACK);

    // A hairline around the whole viewport keeps the window crisp.
    painter.rect_stroke(
        screen,
        0.0,
        Stroke::new(1.0_f32, BLACK),
        eframe::egui::StrokeKind::Inside,
    );
}

fn draw_button(painter: &Painter, r: Rect) {
    painter.rect_filled(r, 0.0, FACE);
    painter.rect_filled(
        Rect::from_min_max(r.min, Pos2::new(r.right(), r.top() + 1.0)),
        0.0,
        BRIGHT,
    );
    painter.rect_filled(
        Rect::from_min_max(r.min, Pos2::new(r.left() + 1.0, r.bottom())),
        0.0,
        BRIGHT,
    );
    painter.rect_filled(
        Rect::from_min_max(Pos2::new(r.left(), r.bottom() - 1.0), r.max),
        0.0,
        SHADOW,
    );
    painter.rect_filled(
        Rect::from_min_max(Pos2::new(r.right() - 1.0, r.top()), r.max),
        0.0,
        SHADOW,
    );
    let bevel = r.shrink(3.0);
    painter.rect_filled(bevel, 0.0, BLACK);
    let inner = bevel.shrink(1.0);
    painter.rect_filled(inner, 0.0, Color32::from_rgb(190, 190, 190));
    let steps = 8;
    for i in 0..steps {
        let t = i as f32 / (steps - 1) as f32;
        let shade = (236.0 - 58.0 * t) as u8;
        let y0 = inner.top() + inner.height() * i as f32 / steps as f32;
        let y1 = inner.top() + inner.height() * (i + 1) as f32 / steps as f32;
        painter.rect_filled(
            Rect::from_min_max(Pos2::new(inner.left(), y0), Pos2::new(inner.right(), y1)),
            0.0,
            Color32::from_gray(shade),
        );
    }
    painter.line_segment(
        [inner.left_top(), inner.right_top()],
        Stroke::new(1.0_f32, Color32::from_gray(170)),
    );
    painter.line_segment(
        [inner.left_top(), inner.left_bottom()],
        Stroke::new(1.0_f32, Color32::from_gray(176)),
    );
}