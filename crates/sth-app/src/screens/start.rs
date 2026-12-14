//! Start screen: create a new home from a guided start or the sample house.

use eframe::egui::{self, Margin, RichText, Sense, Stroke, Vec2};

use crate::app::{built_up_m2, group_thousands, room_counts, sqft, App, Screen, Tab};
use crate::engine;
use crate::icons::{self, Icon};
use crate::plan_painter;
use crate::theme::*;

/// The plain title bar used by the start, wizard and layout screens.
pub fn simple_title(ui: &mut egui::Ui, subtitle: &str) {
    egui::Panel::top("simple-title")
        .exact_size(TITLE_BAR_H + 8.0)
        .frame(
            egui::Frame::new()
                .fill(CHROME)
                .inner_margin(Margin::symmetric(16, 0))
                .stroke(Stroke::new(1.0, BORDER)),
        )
        .show(ui, |ui| {
            ui.horizontal_centered(|ui| {
                icons::app_mark(ui, 28.0);
                ui.label(RichText::new("Sthapati").size(18.0).strong().color(INK));
                ui.label(secondary(subtitle));
            });
        });
}

pub fn show(app: &mut App, ui: &mut egui::Ui) {
    simple_title(ui, "Design your home, see it in 3D, know the cost");
    egui::Panel::right("recent")
        .exact_size(300.0)
        .frame(
            egui::Frame::new()
                .fill(PANEL)
                .inner_margin(Margin::same(20))
                .stroke(Stroke::new(1.0, BORDER)),
        )
        .show(ui, |ui| {
            panel_title(ui, "Recent homes");
            ui.add_space(8.0);
            let r = egui::Frame::new()
                .fill(CANVAS)
                .stroke(Stroke::new(1.0, BORDER))
                .corner_radius(8)
                .inner_margin(Margin::same(12))
                .show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.label(RichText::new("Maple Row House").strong().color(INK));
                    ui.label(secondary("Sample home · Ground + 1 · 3 BHK"));
                })
                .response
                .interact(Sense::click());
            if r.on_hover_text("Open the sample home").clicked() {
                app.open_editor(Tab::Plan);
            }
            ui.add_space(8.0);
            ui.label(secondary("Homes you save will be listed here."));
            ui.add_space(24.0);
            panel_title(ui, "Good to know");
            ui.add_space(4.0);
            ui.label(secondary(
                "Pillar, beam and rod sizes are a first estimate to IS 456. \
                 They must be checked and signed by a qualified structural engineer.",
            ));
        });
    egui::CentralPanel::default()
        .frame(
            egui::Frame::new()
                .fill(CANVAS)
                .inner_margin(Margin::same(32)),
        )
        .show(ui, |ui| {
            heading(ui, "Create a new home");
            ui.label(secondary(
                "Pick a starting point. You can change everything later.",
            ));
            ui.add_space(20.0);
            let w = ((ui.available_width() - 32.0) / 3.0).clamp(240.0, 360.0);
            ui.horizontal_top(|ui| {
                ui.spacing_mut().item_spacing.x = 16.0;
                card_column(ui, w - 32.0, |ui| {
                    ui.set_min_height(340.0);
                    icons::tile(ui, Icon::Wand, 56.0);
                    ui.add_space(8.0);
                    panel_title(ui, "Guided start");
                    ui.label(secondary(
                        "Answer 5 short questions: plot, floors, rooms, budget and style. \
                         Then pick one of 3 ready layouts.",
                    ));
                    ui.add_space(12.0);
                    if primary_button(ui, "Start with questions").clicked() {
                        app.screen = Screen::Wizard;
                        app.wizard.step = 0;
                    }
                });
                card_column(ui, w - 32.0, |ui| {
                    ui.set_min_height(340.0);
                    let (rect, _) =
                        ui.allocate_exact_size(Vec2::new(w - 32.0, 150.0), Sense::hover());
                    ui.painter().rect_filled(rect, 6, CANVAS);
                    let half = rect.width() / 2.0;
                    plan_painter::paint_thumbnail(
                        ui.painter(),
                        egui::Rect::from_min_size(rect.min, Vec2::new(half, rect.height())),
                        0,
                    );
                    plan_painter::paint_thumbnail(
                        ui.painter(),
                        egui::Rect::from_min_size(
                            rect.min + Vec2::new(half, 0.0),
                            Vec2::new(half, rect.height()),
                        ),
                        1,
                    );
                    ui.add_space(8.0);
                    panel_title(ui, "Maple Row House");
                    let (rooms, beds) = room_counts();
                    let a = built_up_m2();
                    ui.label(secondary(format!(
                        "Sample home · {beds} BHK · {rooms} rooms · {a:.1} m² ({} sq ft)",
                        group_thousands(sqft(a))
                    )));
                    if let Some(c) = &app.engine.cost {
                        ui.label(
                            RichText::new(format!("Estimated cost {}", engine::lakh(c.total)))
                                .color(INK),
                        );
                    }
                    ui.add_space(8.0);
                    if secondary_button(ui, "Open the sample").clicked() {
                        app.open_editor(Tab::Plan);
                    }
                });
                card_column(ui, w - 32.0, |ui| {
                    ui.set_min_height(340.0);
                    icons::tile(ui, Icon::Plus, 56.0);
                    ui.add_space(8.0);
                    panel_title(ui, "Blank plot");
                    ui.label(secondary(
                        "Start with an empty plot and add rooms yourself.",
                    ));
                    ui.add_space(12.0);
                    ui.add_enabled(
                        false,
                        egui::Button::new("Start blank").min_size(Vec2::new(0.0, BUTTON_H)),
                    )
                    .on_disabled_hover_text(
                        "Coming next: start from the guided questions or the sample for now",
                    );
                    ui.add_space(20.0);
                    icons::tile(ui, Icon::Import, 40.0);
                    ui.label(RichText::new("Import a DXF drawing").strong().color(INK));
                    ui.add_enabled(
                        false,
                        egui::Button::new("Import DXF").min_size(Vec2::new(0.0, 34.0)),
                    )
                    .on_disabled_hover_text("DXF import is planned");
                });
            });
        });
}
