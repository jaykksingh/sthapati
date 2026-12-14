//! Plan editor: the floor plan canvas with pan and zoom, room selection, and
//! the Draw a wall tool backed by the kernel (auto-join, undo and redo).

use eframe::egui::{self, Align2, Margin, Pos2, RichText, Sense, Shape, Stroke, Vec2};
use sth_kernel::JoinKind;
use sth_model::{polygon_area, sample, Pt};

use crate::app::{sqft, App, Focus, Tool};
use crate::house;
use crate::plan_painter::{self, Marks, View};
use crate::theme::{self, *};

const SNAP_STEP: f64 = 0.05;

fn snap(p: Pt, from: Option<Pt>) -> Pt {
    let mut q = (
        (p.0 / SNAP_STEP).round() * SNAP_STEP,
        (p.1 / SNAP_STEP).round() * SNAP_STEP,
    );
    if let Some(a) = from {
        // Lock to horizontal or vertical when close to it.
        let (dx, dy) = (q.0 - a.0, q.1 - a.1);
        if dy.abs() < dx.abs() * 0.15 {
            q.1 = a.1;
        } else if dx.abs() < dy.abs() * 0.15 {
            q.0 = a.0;
        }
    }
    q
}

pub fn central(app: &mut App, ui: &mut egui::Ui) {
    // Canvas tool strip.
    egui::Frame::new()
        .fill(CHROME)
        .inner_margin(Margin::symmetric(12, 6))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                let ready = app.kernel_ready();
                let mut tool = app.plan.tool;
                if ready {
                    if segmented(
                        ui,
                        &mut tool,
                        &[(Tool::Select, "Select"), (Tool::DrawWall, "Draw a wall")],
                    ) {
                        app.plan.tool = tool;
                        app.plan.wall_start = None;
                    }
                } else {
                    segmented(ui, &mut tool, &[(Tool::Select, "Select")]);
                    ui.add_enabled(false, egui::Button::new("Draw a wall"))
                        .on_disabled_hover_text("The wall engine is not in this build yet");
                }
                ui.separator();
                ui.label(secondary("Floor"));
                let mut f = app.plan.floor;
                if segmented(ui, &mut f, &[(0, "Ground"), (1, "First")]) {
                    app.plan.floor = f;
                    app.plan.selected_room = None;
                    app.plan.wall_start = None;
                }
                ui.separator();
                ui.checkbox(&mut app.plan.layers.furniture, "Furniture");
                ui.checkbox(&mut app.plan.layers.structure, "Pillars and beams");
                ui.checkbox(&mut app.plan.layers.dims, "Sizes");
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui.button("Fit to screen").clicked() {
                        app.plan.view = None;
                    }
                });
            });
        });

    let (rect, resp) = ui.allocate_exact_size(ui.available_size(), Sense::click_and_drag());
    let fit = View::fit(
        rect,
        (-1.2, -1.2, sample::WIDTH + 1.4, sample::DEPTH + 1.4),
        16.0,
    );
    let mut view = app.plan.view.unwrap_or(fit);

    // Zoom with the wheel or pinch, pan by dragging (Select) or with the middle button.
    if resp.hovered() {
        let (scroll, zoom, pos) =
            ui.input(|i| (i.smooth_scroll_delta, i.zoom_delta(), i.pointer.hover_pos()));
        if let Some(pos) = pos {
            let factor = zoom * (scroll.y / 400.0).exp();
            if (factor - 1.0).abs() > 1e-4 {
                view.zoom_at(pos, factor);
                app.plan.view = Some(view);
            }
        }
    }
    let middle = ui.input(|i| i.pointer.middle_down());
    if resp.dragged() && (app.plan.tool == Tool::Select || middle) {
        view.origin += resp.drag_delta();
        app.plan.view = Some(view);
    }

    let hover = resp.hover_pos().map(|p| view.to_plan(p));
    app.plan.hover = hover;

    if resp.clicked() {
        if let Some(p) = resp.interact_pointer_pos().map(|p| view.to_plan(p)) {
            match app.plan.tool {
                Tool::Select => {
                    let fl = house::floor(app.plan.floor);
                    app.plan.selected_room = fl
                        .rooms
                        .iter()
                        .find(|r| plan_painter::point_in_polygon(p, r.poly))
                        .map(|r| r.id);
                    app.plan.focus = Focus::Rooms;
                }
                Tool::DrawWall => {
                    let q = snap(p, app.plan.wall_start);
                    match app.plan.wall_start {
                        None => app.plan.wall_start = Some(q),
                        Some(a) => {
                            if (q.0 - a.0).hypot(q.1 - a.1) >= 0.2 {
                                app.add_wall(a, q);
                                app.plan.wall_start = None;
                            } else {
                                app.plan.message = Some((
                                    "Too short: a wall needs at least 0.20 m.".into(),
                                    ERROR,
                                ));
                            }
                        }
                    }
                }
            }
        }
    }
    if resp.secondary_clicked() {
        app.plan.wall_start = None;
    }

    let painter = ui.painter_at(rect);
    let marks = Marks {
        selected_room: app.plan.selected_room,
        clashes: Vec::new(),
        openings: app.plan.focus == Focus::Openings,
    };
    plan_painter::paint_floor(
        &painter,
        &view,
        app.plan.floor,
        &app.edits,
        &app.plan.layers,
        &marks,
    );

    // Walls the user drew, and where they joined.
    let floor = app.plan.floor;
    for w in app.user_walls(floor) {
        let (a, b) = (view.to_screen(w.a), view.to_screen(w.b));
        painter.line_segment(
            [a, b],
            Stroke::new((w.thickness as f32 * view.ppm).max(2.0), WALL_INTERNAL),
        );
    }
    for j in &app.plan.last_joins {
        let c = view.to_screen(j.at);
        painter.circle(c, 5.0, JOIN_OK, Stroke::new(2.0, PANEL));
        let kind = match j.kind {
            JoinKind::L => "Corner join",
            JoinKind::T => "T join",
            JoinKind::X => "Cross join",
            JoinKind::Merge => "Merged",
        };
        painter.text(
            c + Vec2::new(8.0, -8.0),
            Align2::LEFT_BOTTOM,
            kind,
            sans(12.0),
            OK_TEXT,
        );
    }

    // Wall preview with length and snap marker.
    if app.plan.tool == Tool::DrawWall {
        if let Some(h) = hover {
            let q = snap(h, app.plan.wall_start);
            let sq = view.to_screen(q);
            painter.rect_stroke(
                egui::Rect::from_center_size(sq, Vec2::splat(8.0)),
                0,
                Stroke::new(1.5, SNAP),
                egui::StrokeKind::Middle,
            );
            if let Some(a) = app.plan.wall_start {
                let sa = view.to_screen(a);
                painter.extend(Shape::dashed_line(
                    &[sa, sq],
                    Stroke::new(1.5, SNAP),
                    4.0,
                    3.0,
                ));
                painter.line_segment(
                    [sa, sq],
                    Stroke::new(
                        (sample::T_INT as f32 * view.ppm).max(2.0),
                        WALL_INTERNAL.gamma_multiply(0.5),
                    ),
                );
                let len = (q.0 - a.0).hypot(q.1 - a.1);
                let mid = Pos2::new((sa.x + sq.x) / 2.0, (sa.y + sq.y) / 2.0);
                let galley = painter.layout_no_wrap(format!("{len:.2} m"), mono(13.0), SNAP);
                let pos = mid + Vec2::new(-galley.size().x / 2.0, -22.0);
                painter.rect_filled(
                    egui::Rect::from_min_size(pos, galley.size()).expand(3.0),
                    4,
                    PANEL,
                );
                painter.galley(pos, galley, SNAP);
            }
        }
    }

    // Hint chip, top left of the canvas.
    let hint = match (&app.plan.message, app.plan.tool) {
        (Some((m, c)), _) => Some((m.clone(), *c)),
        (None, Tool::DrawWall) => Some((
            "Click to start a wall, click again to end it. Walls join by themselves.".to_string(),
            INK,
        )),
        _ => None,
    };
    if let Some((text, colour)) = hint {
        let pos = rect.left_top() + Vec2::new(12.0, 12.0);
        let galley = painter.layout_no_wrap(text, sans(BODY), colour);
        let bg = egui::Rect::from_min_size(pos, galley.size()).expand2(Vec2::new(10.0, 6.0));
        painter.rect(
            bg,
            6,
            PANEL,
            Stroke::new(1.0, BORDER),
            egui::StrokeKind::Inside,
        );
        painter.galley(pos, galley, colour);
    }

    app.plan.view = Some(view);
}

pub fn inspector(app: &mut App, ui: &mut egui::Ui) {
    ui.spacing_mut().item_spacing.y = 6.0;
    let fl = house::floor(app.plan.floor);
    if app.plan.tool == Tool::DrawWall {
        panel_title(ui, "Draw a wall");
        ui.label(secondary(
            "Click to start, click again to end. Right-click or Esc stops.",
        ));
        ui.add_space(6.0);
        theme_term_join(ui);
        ui.add_space(8.0);
        if let Some((m, c)) = &app.plan.message {
            ui.label(RichText::new(m).color(*c));
        }
        if !app.plan.last_joins.is_empty() {
            ui.label(RichText::new("Last wall").strong().color(INK));
            for j in &app.plan.last_joins {
                ui.label(num(format!(
                    "{:?} join at x {:.2} m, y {:.2} m",
                    j.kind, j.at.0, j.at.1
                )));
            }
        }
        let floor = app.plan.floor;
        if let Some(n) = app.detected_rooms(floor) {
            ui.add_space(6.0);
            ui.label(RichText::new(format!("Rooms the walls enclose: {n}")).color(INK));
        }
        return;
    }
    match app.plan.focus {
        Focus::Rooms => match app
            .plan
            .selected_room
            .and_then(|id| fl.rooms.iter().find(|r| r.id == id))
        {
            Some(room) => {
                panel_title(ui, room.name);
                let a = polygon_area(room.poly);
                ui.label(secondary(format!(
                    "{} floor",
                    house::FLOOR_NAMES[app.plan.floor]
                )));
                ui.add_space(6.0);
                theme::term(ui, "Carpet area", "net floor area");
                ui.label(num(format!("{a:.1} m²  ({:.0} sq ft)", sqft(a))));
                let (x0, y0, x1, y1) = bbox(room.poly);
                ui.label(RichText::new("Size").strong().color(INK));
                ui.label(num(format!("{:.2} × {:.2} m", x1 - x0, y1 - y0)));
                let furn: Vec<_> = fl.furniture.iter().filter(|f| f.room == room.id).collect();
                if !furn.is_empty() {
                    ui.label(RichText::new("Furniture").strong().color(INK));
                    for f in furn {
                        ui.label(format!("{} ({})", f.name, f.id));
                    }
                }
                ui.add_space(8.0);
                ui.add_enabled(
                    false,
                    egui::Button::new("Make room bigger").min_size(Vec2::new(0.0, 34.0)),
                )
                .on_disabled_hover_text("Dragging room edges is coming next");
            }
            None => {
                panel_title(ui, "Maple Row House");
                ui.label(secondary("Ground + 1 · 3 BHK · plot 10.20 × 8.40 m"));
                ui.add_space(6.0);
                ui.label("Click a room to see its size.");
                ui.add_space(8.0);
                ui.label(
                    RichText::new(format!(
                        "Rooms on the {} floor",
                        house::FLOOR_NAMES[app.plan.floor].to_lowercase()
                    ))
                    .strong()
                    .color(INK),
                );
                egui::Grid::new("rooms")
                    .num_columns(2)
                    .striped(true)
                    .show(ui, |ui| {
                        let mut total = 0.0;
                        for r in fl.rooms.iter().filter(|r| !r.void) {
                            let a = polygon_area(r.poly);
                            total += a;
                            if ui.selectable_label(false, r.name).clicked() {
                                app.plan.selected_room = Some(r.id);
                            }
                            ui.label(num(format!("{a:.1} m²")));
                            ui.end_row();
                        }
                        ui.label(RichText::new("Total").strong());
                        ui.label(num(format!("{total:.1} m²")).strong());
                        ui.end_row();
                    });
            }
        },
        Focus::Openings => {
            panel_title(ui, "Doors and windows");
            ui.label(secondary("Openings sit in walls and move with them."));
            for d in fl.doors {
                let how = if app.edits.is_sliding(d) {
                    ", sliding"
                } else {
                    ""
                };
                ui.label(num(format!("{} · {:.2} × 2.10 m{how}", d.id, d.width)));
                ui.label(secondary(format!("{} door", d.name)).size(SMALL));
            }
            ui.separator();
            for w in fl.windows {
                ui.label(num(format!("{} · {:.2} m, sill 0.90 m", w.id, w.width)));
            }
        }
        Focus::Furniture => {
            panel_title(ui, "Furniture");
            ui.label(secondary(
                "Pieces on this floor. Checks warns when a door hits one.",
            ));
            for f in fl.furniture {
                let (x0, y0, x1, y1) = app.edits.furniture_rect(f);
                ui.label(format!("{} ({})", f.name, f.id));
                ui.label(num(format!("{:.2} × {:.2} m", x1 - x0, y1 - y0)).size(SMALL));
            }
        }
        Focus::Stairs => {
            let st = sample::STAIR;
            panel_title(ui, "Stair");
            ui.label(secondary("Straight flight from the hall to the landing."));
            egui::Grid::new("stair").num_columns(2).show(ui, |ui| {
                ui.label("Steps");
                ui.label(num(format!("{} risers", st.risers)));
                ui.end_row();
                ui.label("Step height");
                ui.label(num(format!("{:.0} mm", st.riser * 1000.0)));
                ui.end_row();
                ui.label("Step depth");
                ui.label(num(format!("{:.0} mm", st.going * 1000.0)));
                ui.end_row();
                ui.label("Width");
                ui.label(num(format!("{:.2} m", st.x1 - st.x0)));
                ui.end_row();
            });
        }
    }
}

fn theme_term_join(ui: &mut egui::Ui) {
    theme::term(
        ui,
        "Walls join by themselves",
        &format!(
            "auto-join within {:.0} mm",
            sth_kernel::JOIN_TOLERANCE * 1000.0
        ),
    );
}

fn bbox(poly: &[Pt]) -> (f64, f64, f64, f64) {
    poly.iter().fold(
        (f64::MAX, f64::MAX, f64::MIN, f64::MIN),
        |(a, b, c, d), &(x, y)| (a.min(x), b.min(y), c.max(x), d.max(y)),
    )
}
