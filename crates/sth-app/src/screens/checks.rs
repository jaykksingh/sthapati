//! Checks ("things to fix"): problems measured on the plan, each with one fix
//! button, and the plan of the selected problem with the clash highlighted.

use eframe::egui::{self, Margin, RichText, Sense, Stroke};
use sth_model::sample;

use crate::app::App;
use crate::house;
use crate::plan_painter::{self, Layers, Marks, View};
use crate::theme::*;

pub fn central(app: &mut App, ui: &mut egui::Ui) {
    let issues = app.issues.clone();
    if app.selected_issue >= issues.len() {
        app.selected_issue = 0;
    }
    egui::Panel::left("issue-list")
        .exact_size(420.0)
        .frame(
            egui::Frame::new()
                .fill(PANEL)
                .inner_margin(Margin::same(16))
                .stroke(Stroke::new(1.0, BORDER)),
        )
        .show(ui, |ui| {
            panel_title(ui, "Things to fix");
            if issues.is_empty() {
                ui.label(RichText::new("Nothing to fix. Every door opens freely.").color(OK_TEXT));
            } else {
                ui.label(secondary(format!(
                    "{} thing{} to fix. Every fix can be undone.",
                    issues.len(),
                    if issues.len() == 1 { "" } else { "s" }
                )));
            }
            ui.add_space(8.0);
            let mut fix = None;
            for (i, is) in issues.iter().enumerate() {
                let selected = i == app.selected_issue;
                let r = egui::Frame::new()
                    .fill(if selected { ACCENT_SOFT } else { PANEL })
                    .stroke(Stroke::new(1.0, if selected { ACCENT } else { BORDER }))
                    .corner_radius(6)
                    .inner_margin(Margin::same(10))
                    .show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        ui.horizontal(|ui| {
                            chip(ui, &format!("{}", i + 1), ERROR, ERROR_BG);
                            ui.label(RichText::new(&is.text).strong().color(INK));
                        });
                        ui.label(
                            secondary(format!("{} floor", house::FLOOR_NAMES[is.floor]))
                                .size(SMALL),
                        );
                        if selected || app.show_details {
                            ui.label(secondary(&is.detail).size(SMALL));
                        }
                        if ui
                            .add(
                                egui::Button::new(
                                    RichText::new(&is.fix_label).strong().color(ACCENT_INK),
                                )
                                .fill(ACCENT_SOFT)
                                .stroke(Stroke::new(1.0, ACCENT))
                                .min_size(egui::Vec2::new(0.0, 34.0)),
                            )
                            .clicked()
                        {
                            fix = Some(is.fix);
                        }
                    })
                    .response
                    .interact(Sense::click());
                if r.clicked() {
                    app.selected_issue = i;
                }
                ui.add_space(6.0);
            }
            if let Some(f) = fix {
                app.apply_fix(f);
            }
            ui.add_space(8.0);
            ui.label(RichText::new("Tips and notes").strong().color(INK));
            ui.label(secondary(
                "Pillar and beam sizes are a first estimate. Ask an engineer to check them.",
            ));
        });
    egui::CentralPanel::default()
        .frame(egui::Frame::new().fill(CANVAS))
        .show(ui, |ui| {
            let floor = issues.get(app.selected_issue).map(|i| i.floor).unwrap_or(0);
            let (rect, _) = ui.allocate_exact_size(ui.available_size(), Sense::hover());
            let view = View::fit(
                rect,
                (-1.0, -1.0, sample::WIDTH + 1.2, sample::DEPTH + 1.2),
                16.0,
            );
            let marks = Marks {
                selected_room: None,
                clashes: issues
                    .iter()
                    .filter(|i| i.floor == floor)
                    .map(|i| (i.door, i.furniture))
                    .collect(),
                openings: false,
            };
            let layers = Layers {
                dims: false,
                ..Layers::default()
            };
            plan_painter::paint_floor(
                &ui.painter_at(rect),
                &view,
                floor,
                &app.edits,
                &layers,
                &marks,
            );
            let p = ui.painter_at(rect);
            p.text(
                rect.left_top() + egui::vec2(16.0, 14.0),
                egui::Align2::LEFT_TOP,
                format!("{} floor", house::FLOOR_NAMES[floor]),
                sans(PANEL_TITLE),
                INK,
            );
        });
}

pub fn inspector(app: &mut App, ui: &mut egui::Ui) {
    panel_title(ui, "Your rules");
    ui.label(secondary("Checks uses these rules on every change."));
    ui.add_space(6.0);
    egui::Grid::new("rules")
        .num_columns(2)
        .spacing([12.0, 8.0])
        .show(ui, |ui| {
            ui.label("A door must not hit furniture");
            ui.label(num("on"));
            ui.end_row();
            ui.label("Space a door needs when opened the other way");
            ui.label(num(format!("{:.0} mm", house::DOOR_CLEARANCE * 1000.0)));
            ui.end_row();
        });
    ui.add_space(8.0);
    ui.checkbox(&mut app.show_details, "Show measurements");
}
