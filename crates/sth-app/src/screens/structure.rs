//! Structure: pillar, beam and slab sizes in plain words, a floors stepper to
//! see how sizes grow for a taller house, and the engineer note.

use std::collections::BTreeMap;

use eframe::egui::{self, Margin, RichText, Vec2};
use sth_engineering::{ColumnDesign, DesignInputs, StructureResult};

use crate::app::App;
use crate::engine::{self};
use crate::theme::*;

fn not_ready(ui: &mut egui::Ui) {
    ui.add_space(24.0);
    ui.label(
        RichText::new("The structure engine is not in this build yet.")
            .strong()
            .color(WARN_CHIP),
    );
    ui.label(secondary(
        "Pillar, beam and rod sizes appear here once it is.",
    ));
}

pub fn central(app: &mut App, ui: &mut egui::Ui) {
    egui::ScrollArea::vertical().show(ui, |ui| {
        egui::Frame::new().inner_margin(Margin::same(24)).show(ui, |ui| {
            ui.set_width(ui.available_width());
            heading(ui, "Pillars, beams and rods");
            ui.label(secondary("Sizes for the Maple Row House frame, worked out from the loads."));
            ui.add_space(8.0);
            engineer_note(ui);
            ui.add_space(12.0);

            // What-if controls.
            card().show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.horizontal(|ui| {
                    ui.label(RichText::new("How many floors?").strong().color(INK));
                    let st = app.whatif.inputs.storeys;
                    if ui.add_enabled(st > 1, egui::Button::new("−").min_size(Vec2::splat(34.0))).clicked() {
                        set_storeys(app, st - 1);
                    }
                    ui.label(num(format!("{}", app.whatif.inputs.storeys)).size(16.0));
                    if ui.add_enabled(st < 5, egui::Button::new("+").min_size(Vec2::splat(34.0))).clicked() {
                        set_storeys(app, st + 1);
                    }
                    ui.add_space(16.0);
                    ui.label(RichText::new("Roof").strong().color(INK));
                    let mut pitched = app.whatif.inputs.pitched_roof;
                    if segmented(ui, &mut pitched, &[(true, "Sloped, light"), (false, "Flat concrete")]) {
                        app.whatif.inputs.pitched_roof = pitched;
                        app.whatif.mark_dirty();
                    }
                    ui.add_space(16.0);
                    ui.label(RichText::new("Concrete").strong().color(INK));
                    let mut fck = app.whatif.inputs.fck as u32;
                    if segmented(ui, &mut fck, &[(20, "M20"), (25, "M25"), (30, "M30")]) {
                        app.whatif.inputs.fck = fck as f64;
                        app.whatif.mark_dirty();
                    }
                });
                let i = &app.whatif.inputs;
                ui.label(secondary(format!(
                    "Trying {} floor{}. Your plan still has 2 floors; this only changes the sizes shown here.{}",
                    i.storeys,
                    if i.storeys == 1 { "" } else { "s" },
                    if i.seismic_detailing || i.storeys >= 3 { " From 3 floors, pillars are at least 300 mm wide (IS 13920)." } else { "" }
                )));
            });
            ui.add_space(12.0);

            let show_details = app.show_details;
            let Some(s) = app.whatif.structure.as_ref() else {
                not_ready(ui);
                return;
            };
            pillars(ui, s, show_details);
            ui.add_space(12.0);
            beams(ui, s, show_details);
            ui.add_space(12.0);
            card().show(ui, |ui| {
                ui.set_width(ui.available_width());
                term(ui, "Floor slab", "RCC slab");
                ui.label(format!(
                    "{} mm thick, rods {} one way and {} the other way.",
                    s.slab.thickness_mm, s.slab.main, s.slab.distribution
                ));
                if show_details {
                    ui.label(num(format!(
                        "wu {:.2} kN/m², Mx {:.2} kNm/m, Ast,req {:.0} mm²/m",
                        s.slab.wu_kn_m2, s.slab.mx_knm_per_m, s.slab.ast_req_mm2_per_m
                    )));
                }
            });
        });
    });
}

pub fn set_storeys(app: &mut App, n: u32) {
    // Suggested inputs for that height. A light sloped roof chosen for a
    // low house is kept; from 3 floors the suggestion (flat roof) applies.
    let roof = app.whatif.inputs.pitched_roof;
    let suggested = DesignInputs::for_storeys(n);
    app.whatif.inputs = DesignInputs {
        pitched_roof: if n <= 2 { roof } else { suggested.pitched_roof },
        ..suggested
    };
    app.whatif.mark_dirty();
}

fn group_columns(s: &StructureResult) -> BTreeMap<String, Vec<&ColumnDesign>> {
    let mut g: BTreeMap<String, Vec<&ColumnDesign>> = BTreeMap::new();
    for c in &s.columns {
        g.entry(c.plain.clone()).or_default().push(c);
    }
    g
}

fn pillars(ui: &mut egui::Ui, s: &StructureResult, details: bool) {
    card().show(ui, |ui| {
        ui.set_width(ui.available_width());
        term(ui, "Pillars", "columns");
        ui.add_space(4.0);
        egui::Grid::new("pillars")
            .num_columns(if details { 7 } else { 4 })
            .striped(true)
            .spacing([18.0, 8.0])
            .show(ui, |ui| {
                for h in ["Pillars", "Size", "Rods", "Rings"] {
                    ui.label(secondary(h).size(12.0).strong());
                }
                if details {
                    for h in ["Load Pu", "Can carry", "Steel"] {
                        ui.label(secondary(h).size(12.0).strong());
                    }
                }
                ui.end_row();
                for cols in group_columns(s).values() {
                    let c = cols[0];
                    let ids: Vec<&str> = cols.iter().map(|c| c.id.as_str()).collect();
                    ui.label(RichText::new(ids.join(", ")).strong().color(INK));
                    ui.label(num(format!("{} × {} mm", c.b_mm, c.d_mm)));
                    ui.label(format!("{} rods of {} mm", c.bars, c.bar_dia_mm));
                    ui.label(format!(
                        "{} mm rings every {} mm",
                        c.tie_dia_mm, c.tie_spacing_mm
                    ));
                    if details {
                        let pu = cols.iter().map(|c| c.pu_kn).fold(0.0, f64::max);
                        ui.label(num(format!("{pu:.0} kN")));
                        ui.label(num(format!("{:.0} kN", c.capacity_kn)));
                        ui.label(num(format!("{:.2} %", c.steel_pct)));
                    }
                    ui.end_row();
                }
            });
        ui.add_space(4.0);
        for c in s.columns.iter().take(1) {
            ui.label(secondary(format!("For example: {}", c.plain)));
        }
    });
}

fn beams(ui: &mut egui::Ui, s: &StructureResult, details: bool) {
    card().show(ui, |ui| {
        ui.set_width(ui.available_width());
        term(ui, "Beams", "beams");
        ui.add_space(4.0);
        egui::Grid::new("beams")
            .num_columns(if details { 7 } else { 5 })
            .striped(true)
            .spacing([18.0, 8.0])
            .show(ui, |ui| {
                for h in ["Beam", "Span", "Size", "Bottom rods", "Rings"] {
                    ui.label(secondary(h).size(12.0).strong());
                }
                if details {
                    for h in ["Moment Mu", "Limit"] {
                        ui.label(secondary(h).size(12.0).strong());
                    }
                }
                ui.end_row();
                for b in &s.beams {
                    ui.label(RichText::new(&b.label).strong().color(INK));
                    ui.label(num(format!("{:.2} m", b.span_m)));
                    ui.label(num(format!("{} × {} mm", b.b_mm, b.d_mm)));
                    ui.label(&b.bottom);
                    ui.label(&b.stirrups);
                    if details {
                        ui.label(num(format!("{:.1} kNm", b.mu_knm)));
                        ui.label(num(format!("{:.1} kNm", b.mu_lim_knm)));
                    }
                    ui.end_row();
                }
            });
    });
}

pub fn inspector(app: &mut App, ui: &mut egui::Ui) {
    panel_title(ui, "Steel and concrete");
    ui.checkbox(&mut app.show_details, "Show details");
    let Some(s) = app.whatif.structure.as_ref() else {
        ui.label(secondary("Not ready in this build."));
        return;
    };
    ui.add_space(6.0);
    term(ui, "Rods, all sizes", "reinforcement");
    ui.label(num(format!("{} kg", engine::group(s.steel_total_kg()))).size(16.0));
    egui::Grid::new("dia").num_columns(2).show(ui, |ui| {
        for (d, kg) in &s.steel_by_dia {
            ui.label(format!("{d} mm rods"));
            ui.label(num(format!("{} kg", engine::group(*kg))));
            ui.end_row();
        }
    });
    ui.add_space(8.0);
    let conc = s.concrete_total_m3();
    term(ui, "Concrete", "RCC");
    ui.label(num(format!(
        "{conc:.2} m³, plus {:.2} m³ plain concrete under footings",
        s.pcc_m3
    )));
    if app.show_details {
        egui::Grid::new("conc")
            .num_columns(2)
            .striped(true)
            .show(ui, |ui| {
                for (el, v) in &s.concrete_m3 {
                    ui.label(el);
                    ui.label(num(format!("{v:.2} m³")));
                    ui.end_row();
                }
            });
    }
    ui.add_space(8.0);
    ui.label(secondary(format!(
        "Footing sizes assume soil that safely carries {:.0} kN/m². Ask for a soil test.",
        app.whatif.inputs.sbc
    )));
}
