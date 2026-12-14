//! Build plan (4D): the 14-week plan as a Gantt chart and the house at the
//! chosen week (built, in progress, not started).

use eframe::egui::{self, Align2, Margin, Pos2, Rect, Sense, Shape, Stroke, Vec2};

use crate::app::App;
use crate::iso3d::{self, State, TASKS, WEEKS};
use crate::theme::*;

pub fn central(app: &mut App, ui: &mut egui::Ui) {
    let gantt_h = 56.0 + 30.0 * TASKS.len() as f32;
    egui::Panel::bottom("gantt")
        .exact_size(gantt_h)
        .frame(
            egui::Frame::new()
                .fill(PANEL)
                .inner_margin(Margin::same(12))
                .stroke(Stroke::new(1.0, BORDER)),
        )
        .show(ui, |ui| gantt(app, ui));
    egui::CentralPanel::default()
        .frame(egui::Frame::new().fill(CANVAS))
        .show(ui, |ui| {
            egui::Frame::new()
                .fill(CHROME)
                .inner_margin(Margin::symmetric(12, 6))
                .show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.horizontal(|ui| {
                        ui.label(secondary("Week"));
                        ui.add(egui::Slider::new(&mut app.week, 1..=WEEKS).prefix("W"));
                        ui.separator();
                        legend(ui, "Built", Some(WALL_FACE), None);
                        legend(ui, "In progress", Some(Phase::Structure.colour()), None);
                        legend(ui, "Not started", None, Some(GHOST_LINE));
                    });
                });
            let (rect, _) = ui.allocate_exact_size(ui.available_size(), Sense::hover());
            let opt = iso3d::Options {
                first_floor: true,
                roof: true,
                week: Some(app.week),
                yaw_flip: false,
            };
            iso3d::paint_house(&ui.painter_at(rect), rect, &opt);
        });
}

fn legend(
    ui: &mut egui::Ui,
    text: &str,
    fill: Option<egui::Color32>,
    dashed: Option<egui::Color32>,
) {
    let (r, _) = ui.allocate_exact_size(Vec2::new(14.0, 14.0), Sense::hover());
    if let Some(f) = fill {
        ui.painter().rect(
            r,
            2,
            f,
            Stroke::new(1.0, WALL_SHADE),
            egui::StrokeKind::Inside,
        );
    }
    if let Some(c) = dashed {
        let pts = [
            r.left_top(),
            r.right_top(),
            r.right_bottom(),
            r.left_bottom(),
            r.left_top(),
        ];
        ui.painter()
            .extend(Shape::dashed_line(&pts, Stroke::new(1.0, c), 3.0, 2.0));
    }
    ui.label(text);
}

fn gantt(app: &mut App, ui: &mut egui::Ui) {
    let (rect, resp) = ui.allocate_exact_size(ui.available_size(), Sense::click());
    let p = ui.painter_at(rect);
    let label_w = 280.0;
    let status_w = 100.0;
    let x0 = rect.left() + label_w + status_w;
    let col = (rect.right() - x0) / WEEKS as f32;
    let row = 30.0;
    let top = rect.top() + 24.0;
    for w in 1..=WEEKS {
        let cx = x0 + col * (w as f32 - 0.5);
        let c = if w == app.week { ACCENT_INK } else { INK_2 };
        p.text(
            Pos2::new(cx, rect.top() + 8.0),
            Align2::CENTER_CENTER,
            format!("W{w}"),
            mono(11.0),
            c,
        );
    }
    p.text(
        Pos2::new(rect.left() + 8.0, rect.top() + 8.0),
        Align2::LEFT_CENTER,
        "Task",
        sans(12.0),
        INK_2,
    );
    for (i, (name, phase, a, b)) in TASKS.iter().enumerate() {
        let y = top + row * i as f32;
        let st = iso3d::task_state(i, Some(app.week));
        let colour = phase.colour();
        p.rect_filled(
            Rect::from_min_size(Pos2::new(rect.left() + 8.0, y + 10.0), Vec2::splat(10.0)),
            2,
            colour,
        );
        p.text(
            Pos2::new(rect.left() + 26.0, y + 15.0),
            Align2::LEFT_CENTER,
            *name,
            sans(BODY),
            INK,
        );
        let (status, sc) = match st {
            State::Built => ("Done", OK_TEXT),
            State::InProgress(_) => ("In progress", ACCENT_INK),
            State::NotStarted => ("Not started", INK_2),
        };
        p.text(
            Pos2::new(rect.left() + label_w, y + 15.0),
            Align2::LEFT_CENTER,
            status,
            sans(12.0),
            sc,
        );
        let bar = Rect::from_min_max(
            Pos2::new(x0 + col * (*a as f32 - 1.0) + 1.0, y + 4.0),
            Pos2::new(x0 + col * *b as f32 - 2.0, y + 26.0),
        );
        let range = if a == b {
            format!("W{a}")
        } else {
            format!("W{a}–W{b}")
        };
        match st {
            State::NotStarted => {
                p.rect_filled(bar, 4, colour.gamma_multiply(0.22));
                let pts = [
                    bar.left_top(),
                    bar.right_top(),
                    bar.right_bottom(),
                    bar.left_bottom(),
                    bar.left_top(),
                ];
                p.extend(Shape::dashed_line(&pts, Stroke::new(1.0, colour), 4.0, 3.0));
                p.text(
                    bar.left_center() + Vec2::new(6.0, 0.0),
                    Align2::LEFT_CENTER,
                    range,
                    mono(11.0),
                    INK,
                );
            }
            _ => {
                p.rect_filled(bar, 4, colour);
                if st != State::Built {
                    p.rect_stroke(bar, 4, Stroke::new(2.0, INK), egui::StrokeKind::Outside);
                }
                p.text(
                    bar.left_center() + Vec2::new(6.0, 0.0),
                    Align2::LEFT_CENTER,
                    range,
                    mono(11.0),
                    phase.label_colour(),
                );
            }
        }
    }
    // Today marker.
    let tx = x0 + col * (app.week as f32 - 0.5);
    p.line_segment(
        [
            Pos2::new(tx, rect.top() + 16.0),
            Pos2::new(tx, rect.bottom()),
        ],
        Stroke::new(2.0, ACCENT),
    );
    if resp.clicked() {
        if let Some(pos) = resp.interact_pointer_pos() {
            if pos.x > x0 {
                app.week = (((pos.x - x0) / col).floor() as u32 + 1).clamp(1, WEEKS);
            }
        }
    }
}

pub fn inspector(app: &mut App, ui: &mut egui::Ui) {
    panel_title(ui, "Build plan");
    ui.label(secondary(format!(
        "Week {} of {WEEKS}. Click a week on the chart or move the slider.",
        app.week
    )));
    ui.add_space(8.0);
    for (i, (name, phase, a, b)) in TASKS.iter().enumerate() {
        if iso3d::task_state(i, Some(app.week)) != State::Built && *a <= app.week && app.week <= *b
        {
            ui.label(egui::RichText::new(*name).strong().color(INK));
            ui.label(secondary(format!("{} · weeks {a} to {b}", phase.name())));
        }
    }
}
