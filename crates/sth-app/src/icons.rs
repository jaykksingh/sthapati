//! Line icons on a 24 grid (1.5 px stroke, round ends) and the labelled
//! Simple-mode toolbar button.

use eframe::egui::{
    self, Align2, Color32, CornerRadius, Painter, Pos2, Rect, Sense, Shape, Stroke, StrokeKind,
    Vec2,
};

use crate::theme::*;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Icon {
    Room,
    DoorWin,
    Sofa,
    Stair,
    Cube,
    Coins,
    Help,
    Wand,
    House,
    Plus,
    Import,
}

/// Paint `icon` in a 24-unit box at `rect`.
pub fn paint(p: &Painter, rect: Rect, icon: Icon, colour: Color32) {
    let s = rect.width() / 24.0;
    let at = |x: f32, y: f32| rect.min + Vec2::new(x, y) * s;
    let st = Stroke::new(1.5, colour);
    let line = |pts: &[(f32, f32)]| {
        p.add(Shape::line(
            pts.iter().map(|&(x, y)| at(x, y)).collect(),
            st,
        ));
    };
    match icon {
        Icon::Room => {
            line(&[
                (4.0, 4.0),
                (20.0, 4.0),
                (20.0, 20.0),
                (4.0, 20.0),
                (4.0, 4.0),
            ]);
            line(&[(12.0, 4.0), (12.0, 11.0)]);
            line(&[(12.0, 15.0), (12.0, 20.0)]);
            line(&[(4.0, 12.0), (12.0, 12.0)]);
        }
        Icon::DoorWin => {
            line(&[(3.0, 20.0), (3.0, 4.0), (11.0, 4.0), (11.0, 20.0)]);
            p.circle_filled(at(9.0, 12.5), 1.0 * s, colour);
            line(&[
                (14.0, 6.0),
                (21.0, 6.0),
                (21.0, 15.0),
                (14.0, 15.0),
                (14.0, 6.0),
            ]);
            line(&[(17.5, 6.0), (17.5, 15.0)]);
            line(&[(1.5, 20.0), (22.5, 20.0)]);
        }
        Icon::Sofa => {
            line(&[(5.0, 11.0), (5.0, 7.0), (19.0, 7.0), (19.0, 11.0)]);
            line(&[
                (3.0, 11.0),
                (21.0, 11.0),
                (21.0, 17.0),
                (3.0, 17.0),
                (3.0, 11.0),
            ]);
            line(&[(5.0, 17.0), (5.0, 19.0)]);
            line(&[(19.0, 17.0), (19.0, 19.0)]);
        }
        Icon::Stair => {
            line(&[
                (3.0, 20.0),
                (3.0, 16.0),
                (8.0, 16.0),
                (8.0, 12.0),
                (13.0, 12.0),
                (13.0, 8.0),
                (18.0, 8.0),
                (18.0, 4.0),
                (21.0, 4.0),
            ]);
            line(&[(3.0, 20.0), (21.0, 20.0)]);
        }
        Icon::Cube => {
            line(&[
                (12.0, 3.0),
                (20.0, 7.5),
                (20.0, 16.5),
                (12.0, 21.0),
                (4.0, 16.5),
                (4.0, 7.5),
                (12.0, 3.0),
            ]);
            line(&[(4.0, 7.5), (12.0, 12.0), (20.0, 7.5)]);
            line(&[(12.0, 12.0), (12.0, 21.0)]);
        }
        Icon::Coins => {
            p.circle_stroke(at(9.0, 9.0), 5.5 * s, st);
            p.circle_stroke(at(15.0, 15.0), 5.5 * s, st);
            p.text(
                at(9.0, 9.0),
                Align2::CENTER_CENTER,
                "₹",
                sans(8.0 * s),
                colour,
            );
        }
        Icon::Help => {
            p.circle_stroke(at(12.0, 12.0), 9.0 * s, st);
            p.text(
                at(12.0, 12.5),
                Align2::CENTER_CENTER,
                "?",
                sans(13.0 * s),
                colour,
            );
        }
        Icon::Wand => {
            line(&[(4.0, 20.0), (15.0, 9.0)]);
            line(&[(17.0, 3.0), (17.0, 7.0)]);
            line(&[(15.0, 5.0), (19.0, 5.0)]);
            line(&[(20.0, 10.0), (20.0, 13.0)]);
            line(&[(18.5, 11.5), (21.5, 11.5)]);
        }
        Icon::House => {
            line(&[(3.0, 11.0), (12.0, 3.5), (21.0, 11.0)]);
            line(&[(5.5, 9.5), (5.5, 20.0), (18.5, 20.0), (18.5, 9.5)]);
            line(&[(10.0, 20.0), (10.0, 14.0), (14.0, 14.0), (14.0, 20.0)]);
        }
        Icon::Plus => {
            line(&[
                (4.0, 4.0),
                (20.0, 4.0),
                (20.0, 20.0),
                (4.0, 20.0),
                (4.0, 4.0),
            ]);
            line(&[(12.0, 8.0), (12.0, 16.0)]);
            line(&[(8.0, 12.0), (16.0, 12.0)]);
        }
        Icon::Import => {
            line(&[(12.0, 3.0), (12.0, 15.0)]);
            line(&[(7.5, 10.5), (12.0, 15.0), (16.5, 10.5)]);
            line(&[(4.0, 15.0), (4.0, 20.0), (20.0, 20.0), (20.0, 15.0)]);
        }
    }
}

/// The app mark: a house outline on an accent tile.
pub fn app_mark(ui: &mut egui::Ui, size: f32) {
    let (rect, _) = ui.allocate_exact_size(Vec2::splat(size), Sense::hover());
    let p = ui.painter();
    p.rect_filled(rect, CornerRadius::same(6), ACCENT);
    paint(p, rect.shrink(size * 0.14), Icon::House, Color32::WHITE);
}

/// Simple toolbar button: 88 × 64, icon above a label that wraps to two lines.
pub fn big_tool_button(ui: &mut egui::Ui, icon: Icon, label: &str, active: bool) -> egui::Response {
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(88.0, 64.0), Sense::click());
    let p = ui.painter();
    let (fill, fg) = if active {
        (ACCENT, Color32::WHITE)
    } else if resp.hovered() {
        (ACCENT_SOFT, INK)
    } else {
        (Color32::TRANSPARENT, INK)
    };
    p.rect_filled(rect, CornerRadius::same(8), fill);
    if resp.has_focus() {
        p.rect_stroke(
            rect.expand(2.0),
            CornerRadius::same(10),
            Stroke::new(2.0, ACCENT),
            StrokeKind::Outside,
        );
    }
    let ir = Rect::from_center_size(
        Pos2::new(rect.center().x, rect.top() + 18.0),
        Vec2::splat(22.0),
    );
    paint(p, ir, icon, fg);
    let galley = ui.painter().layout(
        label.to_string(),
        egui::FontId::proportional(13.0),
        fg,
        rect.width() - 8.0,
    );
    let pos = Pos2::new(rect.center().x - galley.size().x / 2.0, rect.top() + 32.0);
    p.galley(pos, galley, fg);
    resp.on_hover_text(label)
}

/// A large card icon on an accent-soft tile.
pub fn tile(ui: &mut egui::Ui, icon: Icon, size: f32) {
    let (rect, _) = ui.allocate_exact_size(Vec2::splat(size), Sense::hover());
    let p = ui.painter();
    p.rect_filled(rect, CornerRadius::same(8), ACCENT_SOFT);
    paint(p, rect.shrink(size * 0.2), icon, ACCENT_INK);
}
