//! 3D view: the house as an isometric model with floors, roof and turn controls.

use eframe::egui::{self, Margin, Sense};

use crate::app::App;
use crate::iso3d;
use crate::theme::*;

pub fn central(app: &mut App, ui: &mut egui::Ui) {
    egui::Frame::new()
        .fill(CHROME)
        .inner_margin(Margin::symmetric(12, 6))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                ui.label(secondary("Show"));
                let mut first = app.view3d.first_floor;
                if segmented(
                    ui,
                    &mut first,
                    &[(false, "Ground floor"), (true, "Whole house")],
                ) {
                    app.view3d.first_floor = first;
                }
                ui.separator();
                ui.checkbox(&mut app.view3d.roof, "Roof");
                ui.separator();
                let mut flip = app.view3d.yaw_flip;
                if segmented(
                    ui,
                    &mut flip,
                    &[
                        (false, "From the front right"),
                        (true, "From the front left"),
                    ],
                ) {
                    app.view3d.yaw_flip = flip;
                }
            });
        });
    let (rect, _) = ui.allocate_exact_size(ui.available_size(), Sense::hover());
    let opt = iso3d::Options {
        week: None,
        ..app.view3d
    };
    iso3d::paint_house(&ui.painter_at(rect), rect, &opt);
}

pub fn inspector(app: &mut App, ui: &mut egui::Ui) {
    panel_title(ui, "3D view");
    ui.label(secondary(
        "Floors use the room colours. Turn the roof off to look inside the upper floor.",
    ));
    ui.add_space(8.0);
    ui.label("Walls are drawn at their real thickness: 300 mm outside, 115 mm inside.");
    ui.label(secondary("Windows and doors show on the faces you see."));
    ui.add_space(8.0);
    ui.checkbox(&mut app.view3d.roof, "Roof");
}
