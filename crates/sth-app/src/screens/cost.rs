//! Cost (5D): the estimate in lakh with a breakdown chart, editable rates,
//! and the material takeoff by phase, part of the house or floor.

use eframe::egui::{self, Align2, Margin, Pos2, Rect, RichText, Sense, Vec2};
use sth_engineering::GroupBy;

use crate::app::{built_up_m2, group_thousands, sqft, App, CostView};
use crate::engine::{self};
use crate::theme::*;

pub fn central(app: &mut App, ui: &mut egui::Ui) {
    egui::ScrollArea::vertical().show(ui, |ui| {
        egui::Frame::new()
            .inner_margin(Margin::same(24))
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.horizontal(|ui| {
                    let mut v = app.cost_view;
                    if segmented(
                        ui,
                        &mut v,
                        &[
                            (CostView::Estimate, "Estimated cost"),
                            (CostView::Materials, "Materials"),
                        ],
                    ) {
                        app.cost_view = v;
                    }
                });
                ui.add_space(12.0);
                match app.cost_view {
                    CostView::Estimate => estimate(app, ui),
                    CostView::Materials => materials(app, ui),
                }
            });
    });
}

fn not_ready(ui: &mut egui::Ui) {
    ui.label(
        RichText::new("The cost engine is not in this build yet.")
            .strong()
            .color(WARN_CHIP),
    );
}

fn estimate(app: &mut App, ui: &mut egui::Ui) {
    let Some(c) = app.engine.cost.as_ref() else {
        not_ready(ui);
        return;
    };
    let area = built_up_m2();
    ui.label(secondary("Estimated cost"));
    ui.label(
        RichText::new(format!(
            "{} · {} per sq ft",
            engine::lakh(c.total),
            engine::inr(c.per_sqft)
        ))
        .size(28.0)
        .strong()
        .color(INK),
    );
    ui.label(secondary(format!(
        "{} for {:.1} m² ({} sq ft) built-up, {} per m². Includes {} for things not listed.",
        engine::inr(c.total),
        area,
        group_thousands(sqft(area)),
        engine::inr(c.per_m2),
        engine::inr(c.contingency)
    )));
    ui.add_space(12.0);
    card().show(ui, |ui| {
        ui.set_width(ui.available_width());
        panel_title(ui, "Where the money goes");
        let max = c
            .lines
            .iter()
            .map(|l| l.amount_inr)
            .fold(0.0, f64::max)
            .max(1.0);
        bars(
            ui,
            &c.lines
                .iter()
                .map(|l| (l.item.clone(), l.amount_inr, engine::lakh(l.amount_inr)))
                .collect::<Vec<_>>(),
            max,
            ACCENT,
        );
    });
    ui.add_space(12.0);
    card().show(ui, |ui| {
        ui.set_width(ui.available_width());
        panel_title(ui, "Estimate");
        egui::Grid::new("estimate")
            .num_columns(4)
            .striped(true)
            .spacing([24.0, 8.0])
            .show(ui, |ui| {
                for h in ["Item", "Quantity", "Rate", "Amount"] {
                    ui.label(secondary(h).size(12.0).strong());
                }
                ui.end_row();
                for l in &c.lines {
                    ui.label(&l.item);
                    ui.label(num(&l.quantity));
                    ui.label(num(&l.rate));
                    ui.label(num(engine::inr(l.amount_inr)));
                    ui.end_row();
                }
                ui.label("Subtotal");
                ui.label("");
                ui.label("");
                ui.label(num(engine::inr(c.subtotal)));
                ui.end_row();
                ui.label("Things not listed (contingency)");
                ui.label("");
                ui.label("");
                ui.label(num(engine::inr(c.contingency)));
                ui.end_row();
                ui.label(RichText::new("Total").strong());
                ui.label("");
                ui.label("");
                ui.label(num(engine::inr(c.total)).strong());
                ui.end_row();
            });
    });
}

fn materials(app: &mut App, ui: &mut egui::Ui) {
    ui.horizontal(|ui| {
        ui.label(RichText::new("Group by").strong().color(INK));
        let mut g = app.mat_group;
        if segmented(
            ui,
            &mut g,
            &[
                (GroupBy::Phase, "Build phase"),
                (GroupBy::Component, "Part of the house"),
                (GroupBy::Floor, "Floor"),
            ],
        ) {
            app.mat_group = g;
        }
    });
    ui.add_space(8.0);
    let Some(rows) = app.engine.materials(app.mat_group) else {
        not_ready(ui);
        return;
    };
    card().show(ui, |ui| {
        ui.set_width(ui.available_width());
        panel_title(ui, "Materials to buy");
        egui::Grid::new("materials")
            .num_columns(8)
            .striped(true)
            .spacing([20.0, 8.0])
            .show(ui, |ui| {
                for h in [
                    "",
                    "Weeks",
                    "Cement bags",
                    "Sand m³",
                    "Aggregate m³",
                    "Steel kg",
                    "Bricks",
                    "Amount",
                ] {
                    ui.label(secondary(h).size(12.0).strong());
                }
                ui.end_row();
                let mut t = [0.0f64; 6];
                for r in rows {
                    ui.label(&r.group);
                    ui.label(num(&r.weeks));
                    ui.label(num(format!("{:.0}", r.cement_bags)));
                    ui.label(num(format!("{:.1}", r.sand_m3)));
                    ui.label(num(format!("{:.1}", r.aggregate_m3)));
                    ui.label(num(engine::group(r.steel_kg)));
                    ui.label(num(engine::group(r.bricks)));
                    ui.label(num(engine::inr(r.amount_inr)));
                    ui.end_row();
                    for (k, v) in [
                        r.cement_bags,
                        r.sand_m3,
                        r.aggregate_m3,
                        r.steel_kg,
                        r.bricks,
                        r.amount_inr,
                    ]
                    .into_iter()
                    .enumerate()
                    {
                        t[k] += v;
                    }
                }
                ui.label(RichText::new("Total").strong());
                ui.label("");
                ui.label(num(format!("{:.0}", t[0])).strong());
                ui.label(num(format!("{:.1}", t[1])).strong());
                ui.label(num(format!("{:.1}", t[2])).strong());
                ui.label(num(engine::group(t[3])).strong());
                ui.label(num(engine::group(t[4])).strong());
                ui.label(num(engine::inr(t[5])).strong());
                ui.end_row();
            });
    });
    ui.add_space(12.0);
    ui.columns(2, |cols| {
        card().show(&mut cols[0], |ui| {
            ui.set_width(ui.available_width());
            panel_title(ui, "Cement, 50 kg bags");
            let data: Vec<_> = rows
                .iter()
                .map(|r| {
                    (
                        r.group.clone(),
                        r.cement_bags,
                        format!("{:.0}", r.cement_bags),
                    )
                })
                .collect();
            let max = data.iter().map(|d| d.1).fold(0.0, f64::max).max(1.0);
            bars(ui, &data, max, Phase::Structure.colour());
        });
        card().show(&mut cols[1], |ui| {
            ui.set_width(ui.available_width());
            panel_title(ui, "Steel rods, kg");
            let data: Vec<_> = rows
                .iter()
                .map(|r| (r.group.clone(), r.steel_kg, engine::group(r.steel_kg)))
                .collect();
            let max = data.iter().map(|d| d.1).fold(0.0, f64::max).max(1.0);
            bars(ui, &data, max, ACCENT);
        });
    });
    ui.add_space(8.0);
    ui.label(secondary(
        "Material amounts are for buying; labour and finishes are in the estimate.",
    ));
}

/// Horizontal bars with the label on the left and the value at the bar end.
fn bars(ui: &mut egui::Ui, data: &[(String, f64, String)], max: f64, colour: egui::Color32) {
    let row = 26.0;
    let w = ui.available_width();
    let label_w = (w * 0.38).min(260.0);
    let (rect, _) =
        ui.allocate_exact_size(Vec2::new(w, row * data.len() as f32 + 4.0), Sense::hover());
    let p = ui.painter();
    let bar_max = (w - label_w - 110.0).max(40.0);
    for (i, (label, v, text)) in data.iter().enumerate() {
        let y = rect.top() + i as f32 * row + row / 2.0;
        let galley = p.layout(label.clone(), sans(SMALL), INK, label_w - 8.0);
        let gy = y - galley.size().y / 2.0;
        p.galley(Pos2::new(rect.left(), gy), galley, INK);
        let len = (*v / max) as f32 * bar_max;
        let bar = Rect::from_min_size(
            Pos2::new(rect.left() + label_w, y - 8.0),
            Vec2::new(len.max(1.0), 16.0),
        );
        p.rect_filled(bar, 3, colour);
        p.text(
            Pos2::new(bar.right() + 6.0, y),
            Align2::LEFT_CENTER,
            text,
            mono(12.0),
            INK,
        );
    }
}

pub fn inspector(app: &mut App, ui: &mut egui::Ui) {
    panel_title(ui, "Rates");
    ui.label(secondary(
        "Change a rate to match your local market. The estimate updates at once.",
    ));
    ui.add_space(6.0);
    let r = &mut app.engine.rates;
    let mut changed = false;
    egui::Grid::new("rates")
        .num_columns(2)
        .spacing([12.0, 10.0])
        .show(ui, |ui| {
            for (label, v, unit) in [
                ("Cement", &mut r.cement_bag, "₹ per bag"),
                ("Sand", &mut r.sand_m3, "₹ per m³"),
                ("Aggregate", &mut r.aggregate_m3, "₹ per m³"),
                ("Steel rods", &mut r.steel_kg, "₹ per kg"),
                ("Bricks", &mut r.brick, "₹ each"),
            ] {
                ui.label(label);
                ui.horizontal(|ui| {
                    changed |= ui
                        .add(
                            egui::DragValue::new(v)
                                .speed(1.0)
                                .range(0.0..=100_000.0)
                                .max_decimals(1),
                        )
                        .changed();
                    ui.label(secondary(unit).size(SMALL));
                });
                ui.end_row();
            }
        });
    if changed {
        app.engine.mark_dirty();
    }
    ui.add_space(8.0);
    if secondary_button(ui, "Reset rates").clicked() {
        app.engine.rates = Default::default();
        app.engine.mark_dirty();
    }
    ui.add_space(12.0);
    ui.label(secondary("Steel and concrete quantities come from the pillar, beam and slab sizes on the Structure tab."));
}
