//! Suggested layouts: three cards. Layout A is the full sample model; B and C
//! are room sketches on the same plot.

use eframe::egui::{self, Margin, RichText, Sense, Vec2};
use sth_model::RoomKind::{self, *};

use crate::app::{built_up_m2, group_thousands, sqft, App, Screen, Tab};
use crate::engine;
use crate::plan_painter;
use crate::screens::start::simple_title;
use crate::theme::*;

type Sketch = &'static [(f64, f64, f64, f64, Option<RoomKind>)];

const B_G: Sketch = &[
    (0.3, 5.1, 4.4, 8.1, Some(Kitchen)),
    (4.52, 4.6, 9.9, 8.1, Some(Living)),
    (0.3, 0.3, 4.4, 4.98, Some(Study)),
    (4.52, 0.3, 5.6, 4.48, Some(Stair)),
    (5.72, 0.3, 7.6, 1.9, Some(Bath)),
    (7.72, 0.3, 9.9, 1.9, Some(Hall)),
    (5.72, 2.02, 9.9, 4.48, Some(Hall)),
];
const B_F: Sketch = &[
    (0.3, 0.3, 4.4, 4.4, Some(Bed)),
    (0.3, 4.52, 4.4, 8.1, Some(Bed)),
    (4.52, 0.3, 5.6, 4.48, Some(Stair)),
    (4.52, 4.6, 5.6, 8.1, Some(Hall)),
    (5.72, 0.3, 7.7, 2.4, Some(Bath)),
    (7.82, 0.3, 9.9, 2.4, Some(Bath)),
    (5.72, 2.52, 9.9, 6.2, Some(Bed)),
    (5.72, 6.32, 9.9, 8.1, None),
];
const C_G: Sketch = &[
    (0.3, 3.6, 6.2, 8.1, Some(Living)),
    (6.32, 0.3, 9.9, 4.0, Some(Kitchen)),
    (6.32, 4.12, 9.9, 8.1, Some(Study)),
    (0.3, 0.3, 1.4, 3.48, Some(Stair)),
    (1.52, 0.3, 3.3, 1.8, Some(Bath)),
    (3.42, 0.3, 6.2, 1.8, Some(Hall)),
    (1.52, 1.92, 6.2, 3.48, Some(Hall)),
];
const C_F: Sketch = &[
    (0.3, 3.6, 5.0, 8.1, Some(Bed)),
    (6.32, 4.12, 9.9, 8.1, Some(Bed)),
    (6.32, 0.3, 9.9, 4.0, Some(Bed)),
    (1.52, 0.3, 3.8, 1.9, Some(Bath)),
    (3.92, 0.3, 6.2, 1.9, Some(Bath)),
    (1.52, 2.02, 6.2, 3.48, Some(Hall)),
    (0.3, 0.3, 1.4, 3.48, Some(Stair)),
    (5.12, 3.6, 6.2, 8.1, Some(Hall)),
];

pub fn show(app: &mut App, ui: &mut egui::Ui) {
    simple_title(ui, "New home");
    egui::CentralPanel::default()
        .frame(egui::Frame::new().fill(CANVAS).inner_margin(Margin::same(28)))
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                heading(ui, "Three layouts for your plot");
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if secondary_button(ui, "Back to questions").clicked() {
                        app.screen = Screen::Wizard;
                    }
                });
            });
            ui.label(secondary(
                "Layout A is a complete model you can open now. Layouts B and C are room sketches; \
                 turning sketches into full models is the next step.",
            ));
            ui.add_space(16.0);
            let a = built_up_m2();
            let cost_a = app
                .engine
                .cost
                .as_ref()
                .map(|c| engine::lakh(c.total))
                .unwrap_or_else(|| "cost not ready".into());
            ui.columns(3, |cols| {
                let used = layout_card(
                    &mut cols[0],
                    "Layout A",
                    "Hall in the middle, kitchen at the back",
                    Thumb::Model,
                    "3 bedrooms · 2 bathrooms (1 attached) + WC · study · kitchen-dining · living",
                    Some(&format!("{a:.1} m² ({} sq ft)", group_thousands(sqft(a)))),
                    Some(&cost_a),
                    &[("Best match for your rooms", ACCENT_INK, ACCENT_SOFT)],
                    true,
                );
                if used {
                    app.open_editor(Tab::Plan);
                }
                layout_card(
                    &mut cols[1],
                    "Layout B",
                    "Kitchen in the south-east, open terrace upstairs",
                    Thumb::Sketch(B_G, B_F),
                    "3 bedrooms · 2 bathrooms (1 attached) · study · kitchen-dining · living · terrace",
                    None,
                    None,
                    &[("Vastu: kitchen in south-east", WARN_CHIP, WARN_BG), ("Sketch", INK_2, GRID_MINOR)],
                    false,
                );
                layout_card(
                    &mut cols[2],
                    "Layout C",
                    "Wide living room, balcony over the entrance",
                    Thumb::Sketch(C_G, C_F),
                    "3 bedrooms · 2 bathrooms (1 attached) · study · kitchen-dining · living · balcony",
                    None,
                    None,
                    &[("Sketch", INK_2, GRID_MINOR)],
                    false,
                );
            });
            ui.add_space(12.0);
            ui.label(secondary("Vastu tips are optional and never rules."));
        });
}

enum Thumb {
    Model,
    Sketch(Sketch, Sketch),
}

#[allow(clippy::too_many_arguments)]
fn layout_card(
    ui: &mut egui::Ui,
    name: &str,
    sub: &str,
    thumb: Thumb,
    rooms: &str,
    area: Option<&str>,
    cost: Option<&str>,
    chips: &[(&str, egui::Color32, egui::Color32)],
    ready: bool,
) -> bool {
    let mut used = false;
    let width = ui.available_width() - 34.0;
    card_column(ui, width, |ui| {
        panel_title(ui, name);
        ui.label(secondary(sub));
        ui.add_space(6.0);
        let w = ui.available_width();
        let (rect, _) = ui.allocate_exact_size(Vec2::new(w, w * 0.42), Sense::hover());
        let half =
            egui::Rect::from_min_size(rect.min, Vec2::new(rect.width() / 2.0, rect.height()));
        let right = half.translate(Vec2::new(rect.width() / 2.0, 0.0));
        match thumb {
            Thumb::Model => {
                plan_painter::paint_thumbnail(ui.painter(), half, 0);
                plan_painter::paint_thumbnail(ui.painter(), right, 1);
            }
            Thumb::Sketch(g, f) => {
                plan_painter::paint_rect_thumbnail(ui.painter(), half, g);
                plan_painter::paint_rect_thumbnail(ui.painter(), right, f);
            }
        }
        ui.horizontal(|ui| {
            ui.add_sized(
                Vec2::new(w / 2.0 - 8.0, 16.0),
                egui::Label::new(secondary("Ground floor").size(SMALL)),
            );
            ui.label(secondary("First floor").size(SMALL));
        });
        ui.horizontal_wrapped(|ui| {
            for (t, fg, bg) in chips {
                chip(ui, t, *fg, *bg);
            }
        });
        ui.label(RichText::new(rooms).color(INK));
        ui.add_space(4.0);
        match (area, cost) {
            (Some(area), Some(cost)) => {
                egui::Grid::new(name)
                    .num_columns(2)
                    .spacing([12.0, 4.0])
                    .show(ui, |ui| {
                        ui.label(secondary("Built-up area"));
                        ui.label(num(area));
                        ui.end_row();
                        ui.label(secondary("Estimated cost"));
                        ui.label(num(cost));
                        ui.end_row();
                    });
            }
            _ => {
                ui.label(secondary(
                    "Area and cost appear when this sketch becomes a full model.",
                ));
            }
        }
        ui.add_space(8.0);
        if ready {
            used = primary_button(ui, "Use this layout").clicked();
        } else {
            ui.add_enabled(
                false,
                egui::Button::new("Use this layout").min_size(Vec2::new(0.0, BUTTON_H)),
            )
            .on_disabled_hover_text("This layout is a sketch; full models for it are coming next");
        }
    });
    used
}
