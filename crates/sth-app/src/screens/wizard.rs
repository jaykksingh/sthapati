//! New-home wizard: 5 steps (plot, floors, rooms, budget, style).

use eframe::egui::{self, Align, Layout, Margin, Pos2, RichText, Sense, Stroke, Vec2};

use crate::app::{App, Screen};
use crate::screens::start::simple_title;
use crate::theme::*;

const STEPS: [&str; 5] = ["Plot", "Floors", "Rooms", "Budget", "Style"];
const PLOTS: [&str; 4] = ["20 × 30 ft", "30 × 40 ft", "30 × 50 ft", "40 × 60 ft"];
const FACING: [&str; 4] = ["North", "East", "South", "West"];
const FLOORS: [&str; 3] = ["Ground only", "Ground + 1", "Ground + 2"];
const STYLES: [&str; 3] = ["Modern, flat roof", "Simple, flat roof", "Sloped roof"];

pub fn show(app: &mut App, ui: &mut egui::Ui) {
    simple_title(ui, "New home");
    egui::Panel::bottom("wizard-nav")
        .exact_size(72.0)
        .frame(
            egui::Frame::new()
                .fill(PANEL)
                .inner_margin(Margin::symmetric(32, 0))
                .stroke(Stroke::new(1.0, BORDER)),
        )
        .show(ui, |ui| {
            ui.horizontal_centered(|ui| {
                if secondary_button(ui, "Back").clicked() {
                    if app.wizard.step == 0 {
                        app.screen = Screen::Start;
                    } else {
                        app.wizard.step -= 1;
                    }
                }
                if ui
                    .link("Start from blank")
                    .on_hover_text("Blank plots are coming next")
                    .clicked()
                {
                    app.screen = Screen::Start;
                }
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    let last = app.wizard.step == STEPS.len() - 1;
                    if primary_button(ui, if last { "Show layouts" } else { "Next" }).clicked() {
                        if last {
                            app.screen = Screen::Layouts;
                        } else {
                            app.wizard.step += 1;
                        }
                    }
                });
            });
        });
    egui::CentralPanel::default()
        .frame(
            egui::Frame::new()
                .fill(CANVAS)
                .inner_margin(Margin::same(32)),
        )
        .show(ui, |ui| {
            ui.vertical_centered(|ui| {
                progress(ui, app.wizard.step);
                ui.add_space(16.0);
                card().show(ui, |ui| {
                    ui.set_width(640.0);
                    ui.set_min_height(380.0);
                    ui.with_layout(Layout::top_down(Align::Min), |ui| step(app, ui));
                });
            });
        });
}

fn progress(ui: &mut egui::Ui, current: usize) {
    let (rect, _) = ui.allocate_exact_size(Vec2::new(560.0, 44.0), Sense::hover());
    let p = ui.painter();
    let gap = rect.width() / (STEPS.len() - 1) as f32;
    for i in 0..STEPS.len() - 1 {
        let a = Pos2::new(rect.left() + gap * i as f32, rect.top() + 10.0);
        let b = Pos2::new(a.x + gap, a.y);
        p.line_segment(
            [a, b],
            Stroke::new(2.0, if i < current { ACCENT } else { GRID_MAJOR }),
        );
    }
    for (i, name) in STEPS.iter().enumerate() {
        let c = Pos2::new(rect.left() + gap * i as f32, rect.top() + 10.0);
        let (fill, ring) = if i < current {
            (ACCENT, ACCENT)
        } else if i == current {
            (PANEL, ACCENT)
        } else {
            (PANEL, FIELD_BORDER)
        };
        p.circle(c, 8.0, fill, Stroke::new(2.0, ring));
        p.text(
            c + Vec2::new(0.0, 22.0),
            egui::Align2::CENTER_CENTER,
            format!("{}. {name}", i + 1),
            sans(SMALL),
            if i == current { ACCENT_INK } else { INK_2 },
        );
    }
}

fn choice_row(ui: &mut egui::Ui, value: &mut usize, options: &[&str]) {
    let opts: Vec<(usize, &str)> = options.iter().copied().enumerate().collect();
    segmented(ui, value, &opts);
}

fn counter(ui: &mut egui::Ui, label: &str, v: &mut u32, min: u32, max: u32) {
    ui.horizontal(|ui| {
        ui.add_sized(
            Vec2::new(200.0, 34.0),
            egui::Label::new(RichText::new(label).color(INK)),
        );
        if ui
            .add_enabled(*v > min, egui::Button::new("−").min_size(Vec2::splat(34.0)))
            .clicked()
        {
            *v -= 1;
        }
        ui.add_sized(Vec2::new(32.0, 34.0), egui::Label::new(num(v.to_string())));
        if ui
            .add_enabled(*v < max, egui::Button::new("+").min_size(Vec2::splat(34.0)))
            .clicked()
        {
            *v += 1;
        }
    });
}

fn step(app: &mut App, ui: &mut egui::Ui) {
    let w = &mut app.wizard;
    match w.step {
        0 => {
            heading(ui, "How big is your plot?");
            ui.label(secondary(
                "Choose a common size. Custom sizes in feet or metres come next.",
            ));
            ui.add_space(12.0);
            choice_row(ui, &mut w.plot, &PLOTS);
            ui.add_space(16.0);
            ui.label(
                RichText::new("Which way does the plot face?")
                    .strong()
                    .color(INK),
            );
            choice_row(ui, &mut w.facing, &FACING);
        }
        1 => {
            heading(ui, "How many floors?");
            ui.label(secondary(
                "You can add a floor later. Pillar sizes grow with the number of floors.",
            ));
            ui.add_space(12.0);
            choice_row(ui, &mut w.floors, &FLOORS);
        }
        2 => {
            heading(ui, "Which rooms do you need?");
            ui.label(secondary("Pick a BHK size, then add or remove rooms."));
            ui.add_space(12.0);
            let mut bhk = w.bhk as usize;
            if segmented(
                ui,
                &mut bhk,
                &[(1, "1 BHK"), (2, "2 BHK"), (3, "3 BHK"), (4, "4 BHK")],
            ) {
                w.bhk = bhk as u32;
                w.baths = (w.bhk.max(2) - 1).min(3);
            }
            ui.add_space(12.0);
            counter(ui, "Bedrooms", &mut w.bhk, 1, 4);
            counter(ui, "Bathrooms", &mut w.baths, 1, 4);
            counter(ui, "Pooja room", &mut w.pooja, 0, 1);
            counter(ui, "Study", &mut w.study, 0, 1);
            counter(ui, "Parking", &mut w.parking, 0, 2);
        }
        3 => {
            heading(ui, "What is your budget?");
            ui.label(secondary(
                "An approximate figure is fine. Layouts show their estimated cost.",
            ));
            ui.add_space(16.0);
            ui.add(
                egui::Slider::new(&mut w.budget_lakh, 10.0..=80.0)
                    .step_by(1.0)
                    .suffix(" lakh")
                    .text("About ₹"),
            );
        }
        _ => {
            heading(ui, "Which style do you like?");
            ui.label(secondary("This sets the roof and the look of the 3D view."));
            ui.add_space(12.0);
            choice_row(ui, &mut w.style, &STYLES);
        }
    }
    ui.add_space(20.0);
    ui.label(secondary(format!(
        "So far: {}, facing {}, {}, {} BHK, {} bath{}, about ₹{:.0} lakh.",
        PLOTS[w.plot],
        FACING[w.facing].to_lowercase(),
        FLOORS[w.floors].to_lowercase(),
        w.bhk,
        w.baths,
        if w.baths == 1 { "" } else { "s" },
        w.budget_lakh
    )));
}
