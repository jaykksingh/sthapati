//! Paints a floor plan of the sample house at 1:100 drafting conventions:
//! filled wall poché, doors with swing arcs, windows, stair, furniture,
//! rooms with name and area, pillars, beams and dimensions.

use eframe::egui::{
    epaint::Mesh, Align2, Color32, CornerRadius, Painter, Pos2, Rect as ERect, Shape, Stroke,
    StrokeKind, Vec2,
};
use sth_model::{polygon_area, sample, Floor, Pt, Rect};

use crate::house::{self, Edits};
use crate::theme::*;

/// Plan-to-screen transform: plan metres, x right, y down (front of the house at the bottom).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct View {
    pub origin: Pos2,
    pub ppm: f32,
}

impl View {
    /// Fit the plan box `(x0, y0, x1, y1)` into `rect` with a margin in pixels.
    pub fn fit(rect: ERect, plan: Rect, margin: f32) -> Self {
        let (w, h) = ((plan.2 - plan.0) as f32, (plan.3 - plan.1) as f32);
        let ppm = ((rect.width() - 2.0 * margin) / w)
            .min((rect.height() - 2.0 * margin) / h)
            .max(1.0);
        let size = Vec2::new(w * ppm, h * ppm);
        let min = rect.center() - size / 2.0;
        View {
            origin: min - Vec2::new(plan.0 as f32 * ppm, plan.1 as f32 * ppm),
            ppm,
        }
    }

    pub fn to_screen(self, p: Pt) -> Pos2 {
        self.origin + Vec2::new(p.0 as f32, p.1 as f32) * self.ppm
    }

    pub fn to_plan(self, p: Pos2) -> Pt {
        let v = (p - self.origin) / self.ppm;
        (v.x as f64, v.y as f64)
    }

    pub fn rect(self, r: Rect) -> ERect {
        ERect::from_two_pos(self.to_screen((r.0, r.1)), self.to_screen((r.2, r.3)))
    }

    /// Zoom by `factor` keeping the plan point under `at` fixed.
    pub fn zoom_at(&mut self, at: Pos2, factor: f32) {
        let new = (self.ppm * factor).clamp(8.0, 600.0);
        let f = new / self.ppm;
        self.origin = at + (self.origin - at) * f;
        self.ppm = new;
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Layers {
    pub grid: bool,
    pub furniture: bool,
    pub structure: bool,
    pub dims: bool,
    pub labels: bool,
}

impl Default for Layers {
    fn default() -> Self {
        Self {
            grid: true,
            furniture: true,
            structure: false,
            dims: true,
            labels: true,
        }
    }
}

/// What to draw on top of the plan.
#[derive(Debug, Clone, Default)]
pub struct Marks<'a> {
    pub selected_room: Option<&'a str>,
    /// (door id, furniture id) pairs drawn as clashes.
    pub clashes: Vec<(&'a str, &'a str)>,
    /// Openings to emphasise (Doors and windows tool).
    pub openings: bool,
}

/// Fill any simple polygon (ear clipping), for rooms that are not convex.
pub fn fill_polygon(painter: &Painter, pts: &[Pos2], fill: Color32) {
    if pts.len() < 3 {
        return;
    }
    let mut idx: Vec<usize> = (0..pts.len()).collect();
    let area: f32 = (0..pts.len())
        .map(|i| {
            let (a, b) = (pts[i], pts[(i + 1) % pts.len()]);
            a.x * b.y - b.x * a.y
        })
        .sum();
    if area < 0.0 {
        idx.reverse();
    }
    let mut mesh = Mesh::default();
    for p in pts {
        mesh.colored_vertex(*p, fill);
    }
    let cross = |o: Pos2, a: Pos2, b: Pos2| (a.x - o.x) * (b.y - o.y) - (a.y - o.y) * (b.x - o.x);
    let mut guard = 0;
    while idx.len() > 3 && guard < 10_000 {
        guard += 1;
        let n = idx.len();
        let mut clipped = false;
        for i in 0..n {
            let (ia, ib, ic) = (idx[(i + n - 1) % n], idx[i], idx[(i + 1) % n]);
            let (a, b, c) = (pts[ia], pts[ib], pts[ic]);
            if cross(a, b, c) <= 0.0 {
                continue;
            }
            let inside = idx.iter().any(|&j| {
                j != ia
                    && j != ib
                    && j != ic
                    && cross(a, b, pts[j]) > 0.0
                    && cross(b, c, pts[j]) > 0.0
                    && cross(c, a, pts[j]) > 0.0
            });
            if !inside {
                mesh.add_triangle(ia as u32, ib as u32, ic as u32);
                idx.remove(i);
                clipped = true;
                break;
            }
        }
        if !clipped {
            break;
        }
    }
    if idx.len() == 3 {
        mesh.add_triangle(idx[0] as u32, idx[1] as u32, idx[2] as u32);
    }
    painter.add(Shape::mesh(mesh));
}

pub fn point_in_polygon(p: Pt, poly: &[Pt]) -> bool {
    let mut inside = false;
    let n = poly.len();
    let mut j = n - 1;
    for i in 0..n {
        let (xi, yi) = poly[i];
        let (xj, yj) = poly[j];
        if (yi > p.1) != (yj > p.1) && p.0 < (xj - xi) * (p.1 - yi) / (yj - yi) + xi {
            inside = !inside;
        }
        j = i;
    }
    inside
}

pub fn centroid(poly: &[Pt]) -> Pt {
    let n = poly.len() as f64;
    let (sx, sy) = poly.iter().fold((0.0, 0.0), |(a, b), p| (a + p.0, b + p.1));
    (sx / n, sy / n)
}

fn label_size(view: &View, base: f32) -> f32 {
    (base * view.ppm / 52.0).clamp(9.0, base * 1.3)
}

fn dashed(painter: &Painter, a: Pos2, b: Pos2, stroke: Stroke, dash: f32, gap: f32) {
    painter.extend(Shape::dashed_line(&[a, b], stroke, dash, gap));
}

/// Paint one floor of the sample house.
pub fn paint_floor(
    painter: &Painter,
    view: &View,
    floor_index: usize,
    edits: &Edits,
    layers: &Layers,
    marks: &Marks,
) {
    let fl = house::floor(floor_index);
    let clip = painter.clip_rect();
    painter.rect_filled(clip, CornerRadius::ZERO, CANVAS);

    if layers.grid {
        paint_grid(painter, view, clip);
    }

    // Rooms.
    for room in fl.rooms {
        let pts: Vec<Pos2> = room.poly.iter().map(|p| view.to_screen(*p)).collect();
        let fill = if room.void {
            PANEL
        } else if marks.selected_room == Some(room.id) {
            ACCENT_SOFT
        } else {
            room_fill(room.kind)
        };
        fill_polygon(painter, &pts, fill);
        if marks.selected_room == Some(room.id) {
            painter.add(Shape::closed_line(pts.clone(), Stroke::new(2.0, ACCENT)));
        }
    }

    paint_walls(painter, view, &fl);
    paint_openings(painter, view, &fl, edits, marks.openings);
    if floor_index == 0 {
        paint_stair(painter, view);
    }

    if layers.furniture {
        for f in fl.furniture {
            paint_furniture(painter, view, f.kind, edits.furniture_rect(f));
        }
    }

    // Room labels last among the plan fills so they stay readable.
    if layers.labels {
        for room in fl.rooms {
            let mut lp = centroid(room.poly);
            let st = sample::STAIR;
            let stair_y1 = st.y_bottom + st.risers.saturating_sub(1) as f64 * st.going;
            if floor_index == 0
                && room.kind != sth_model::RoomKind::Stair
                && lp.0 > st.x0 - 0.3
                && lp.0 < st.x1 + 0.3
                && lp.1 > st.y_bottom
                && lp.1 < stair_y1 + 0.3
            {
                let y1 = room.poly.iter().map(|p| p.1).fold(f64::MIN, f64::max);
                lp.1 = (stair_y1 + y1) / 2.0;
            }
            let c = view.to_screen(lp);
            let name = if room.void {
                "Open to below"
            } else {
                room.name
            };
            let name_size = label_size(view, 12.0);
            painter.text(
                c - Vec2::new(0.0, name_size * 0.6),
                Align2::CENTER_CENTER,
                name,
                sans(name_size),
                INK,
            );
            if !room.void {
                painter.text(
                    c + Vec2::new(0.0, name_size * 0.6),
                    Align2::CENTER_CENTER,
                    format!("{:.1} m²", polygon_area(room.poly)),
                    mono(label_size(view, 11.0)),
                    INK_2,
                );
            }
        }
    }

    if layers.structure {
        paint_structure(painter, view);
    }
    if layers.dims {
        paint_dims(painter, view);
    }

    for (door_id, furn_id) in &marks.clashes {
        if let Some(d) = fl.doors.iter().find(|d| d.id == *door_id) {
            if let Some(s) = house::swing(&fl, d, edits.door_side(d)) {
                let pts: Vec<Pos2> = s.sector(24).iter().map(|p| view.to_screen(*p)).collect();
                fill_polygon(painter, &pts, ERROR.gamma_multiply(0.25));
                painter.add(Shape::closed_line(pts, Stroke::new(1.5, ERROR)));
            }
        }
        if let Some(f) = fl.furniture.iter().find(|f| f.id == *furn_id) {
            painter.rect_stroke(
                view.rect(edits.furniture_rect(f)).expand(2.0),
                CornerRadius::same(2),
                Stroke::new(2.0, ERROR),
                StrokeKind::Outside,
            );
        }
    }

    paint_scale_bar(painter, view, clip);
}

fn paint_grid(painter: &Painter, view: &View, clip: ERect) {
    let (x0, y0) = view.to_plan(clip.min);
    let (x1, y1) = view.to_plan(clip.max);
    let minor = view.ppm >= 60.0;
    let step = if minor { 0.1 } else { 1.0 };
    let mut i = (x0 / step).floor() as i64;
    while (i as f64) * step <= x1 {
        let x = i as f64 * step;
        let major = i.rem_euclid(if minor { 10 } else { 1 }) == 0;
        let c = if major { GRID_MAJOR } else { GRID_MINOR };
        let sx = view.to_screen((x, 0.0)).x;
        painter.line_segment(
            [Pos2::new(sx, clip.top()), Pos2::new(sx, clip.bottom())],
            Stroke::new(1.0, c),
        );
        i += 1;
    }
    let mut j = (y0 / step).floor() as i64;
    while (j as f64) * step <= y1 {
        let y = j as f64 * step;
        let major = j.rem_euclid(if minor { 10 } else { 1 }) == 0;
        let c = if major { GRID_MAJOR } else { GRID_MINOR };
        let sy = view.to_screen((0.0, y)).y;
        painter.line_segment(
            [Pos2::new(clip.left(), sy), Pos2::new(clip.right(), sy)],
            Stroke::new(1.0, c),
        );
        j += 1;
    }
}

fn paint_walls(painter: &Painter, view: &View, fl: &Floor) {
    // Internal first, external on top: joints read as one solid mass.
    for w in fl.walls.iter().filter(|w| !w.external) {
        painter.rect_filled(view.rect(w.rect), CornerRadius::ZERO, WALL_INTERNAL);
    }
    for w in fl.walls.iter().filter(|w| w.external) {
        painter.rect_filled(view.rect(w.rect), CornerRadius::ZERO, WALL);
    }
}

/// The part of a host wall an opening cuts away.
fn opening_rect(w: &sth_model::Wall, along: f64, width: f64) -> Rect {
    let (x0, y0, x1, y1) = w.rect;
    if house::horizontal(w) {
        (along - width / 2.0, y0, along + width / 2.0, y1)
    } else {
        (x0, along - width / 2.0, x1, along + width / 2.0)
    }
}

fn paint_openings(painter: &Painter, view: &View, fl: &Floor, edits: &Edits, emphasise: bool) {
    let thin = Stroke::new(1.0, INK);
    for win in fl.windows {
        let Some(w) = house::wall_of(fl, win.wall) else {
            continue;
        };
        let r = opening_rect(&w, win.along, win.width);
        let sr = view.rect(r);
        painter.rect_filled(sr, CornerRadius::ZERO, PANEL);
        let col = if emphasise { ACCENT } else { INK };
        if house::horizontal(&w) {
            let (a, b) = (sr.center().y - 1.5, sr.center().y + 1.5);
            for y in [a, b] {
                painter.line_segment(
                    [Pos2::new(sr.left(), y), Pos2::new(sr.right(), y)],
                    Stroke::new(1.0, col),
                );
            }
            painter.rect_stroke(sr, CornerRadius::ZERO, thin, StrokeKind::Inside);
        } else {
            let (a, b) = (sr.center().x - 1.5, sr.center().x + 1.5);
            for x in [a, b] {
                painter.line_segment(
                    [Pos2::new(x, sr.top()), Pos2::new(x, sr.bottom())],
                    Stroke::new(1.0, col),
                );
            }
            painter.rect_stroke(sr, CornerRadius::ZERO, thin, StrokeKind::Inside);
        }
    }
    for d in fl.doors {
        let Some(w) = house::wall_of(fl, d.wall) else {
            continue;
        };
        let r = opening_rect(&w, d.along, d.width);
        painter.rect_filled(view.rect(r), CornerRadius::ZERO, CANVAS);
        let col = if emphasise { ACCENT } else { INK };
        if edits.is_sliding(d) {
            // Two leaves sliding along the wall face.
            let sr = view.rect(r);
            if house::horizontal(&w) {
                let y = sr.center().y;
                painter.line_segment(
                    [
                        Pos2::new(sr.left(), y - 2.0),
                        Pos2::new(sr.center().x + 4.0, y - 2.0),
                    ],
                    Stroke::new(2.0, col),
                );
                painter.line_segment(
                    [
                        Pos2::new(sr.center().x - 4.0, y + 2.0),
                        Pos2::new(sr.right(), y + 2.0),
                    ],
                    Stroke::new(2.0, col),
                );
            } else {
                let x = sr.center().x;
                painter.line_segment(
                    [
                        Pos2::new(x - 2.0, sr.top()),
                        Pos2::new(x - 2.0, sr.center().y + 4.0),
                    ],
                    Stroke::new(2.0, col),
                );
                painter.line_segment(
                    [
                        Pos2::new(x + 2.0, sr.center().y - 4.0),
                        Pos2::new(x + 2.0, sr.bottom()),
                    ],
                    Stroke::new(2.0, col),
                );
            }
            continue;
        }
        let Some(s) = house::swing(fl, d, edits.door_side(d)) else {
            continue;
        };
        let hinge = view.to_screen(s.hinge);
        let leaf_end = view.to_screen(s.at(0.0, s.r));
        painter.line_segment([hinge, leaf_end], Stroke::new(2.0, col));
        let arc: Vec<Pos2> = s
            .sector(20)
            .into_iter()
            .skip(1)
            .map(|p| view.to_screen(p))
            .collect();
        painter.add(Shape::line(arc, Stroke::new(1.0, col)));
    }
}

fn paint_stair(painter: &Painter, view: &View) {
    let st = sample::STAIR;
    let treads = st.risers.saturating_sub(1);
    let y1 = st.y_bottom + treads as f64 * st.going;
    let r = view.rect((st.x0, st.y_bottom, st.x1, y1));
    painter.rect_filled(r, CornerRadius::ZERO, PANEL);
    painter.rect_stroke(
        r,
        CornerRadius::ZERO,
        Stroke::new(1.0, INK),
        StrokeKind::Inside,
    );
    for k in 1..treads {
        let y = view.to_screen((0.0, st.y_bottom + k as f64 * st.going)).y;
        painter.line_segment(
            [Pos2::new(r.left(), y), Pos2::new(r.right(), y)],
            Stroke::new(1.0, INK_2),
        );
    }
    // Walking line with an arrow pointing up the flight.
    let x = r.center().x;
    painter.line_segment(
        [Pos2::new(x, r.bottom() - 4.0), Pos2::new(x, r.top() + 6.0)],
        Stroke::new(1.0, INK),
    );
    painter.line_segment(
        [
            Pos2::new(x, r.top() + 6.0),
            Pos2::new(x - 4.0, r.top() + 12.0),
        ],
        Stroke::new(1.0, INK),
    );
    painter.line_segment(
        [
            Pos2::new(x, r.top() + 6.0),
            Pos2::new(x + 4.0, r.top() + 12.0),
        ],
        Stroke::new(1.0, INK),
    );
    painter.text(
        Pos2::new(x, r.bottom() - 10.0),
        Align2::CENTER_BOTTOM,
        "UP",
        sans(label_size(view, 10.0)),
        INK,
    );
}

fn paint_furniture(painter: &Painter, view: &View, kind: &str, rect: Rect) {
    let r = view.rect(rect);
    let line = Stroke::new(1.0, INK_2);
    painter.rect(r, CornerRadius::same(2), PANEL, line, StrokeKind::Inside);
    match kind {
        "bed" => {
            // Pillows at the head end (the end nearest the back wall).
            let h = (r.height() * 0.14).min(r.width() * 0.3);
            let p = ERect::from_min_max(
                r.min + Vec2::splat(3.0),
                Pos2::new(r.max.x - 3.0, r.min.y + h + 3.0),
            );
            painter.rect_stroke(p, CornerRadius::same(2), line, StrokeKind::Inside);
            painter.line_segment(
                [
                    Pos2::new(r.min.x, r.min.y + r.height() * 0.35),
                    Pos2::new(r.max.x, r.min.y + r.height() * 0.35),
                ],
                line,
            );
        }
        "basin" | "wc" => {
            painter.circle_stroke(r.center(), r.width().min(r.height()) * 0.32, line);
        }
        "sofa" => {
            let inset = r.shrink(r.width().min(r.height()) * 0.22);
            painter.rect_stroke(inset, CornerRadius::same(2), line, StrokeKind::Inside);
        }
        "dining" | "table" => {
            painter.rect_stroke(
                r.shrink(3.0),
                CornerRadius::same(2),
                line,
                StrokeKind::Inside,
            );
        }
        "bath" | "shower" => {
            painter.rect_stroke(
                r.shrink(3.0),
                CornerRadius::same(6),
                line,
                StrokeKind::Inside,
            );
        }
        "wardrobe" | "unit" | "counter" => {
            painter.line_segment([r.left_top(), r.right_bottom()], Stroke::new(0.5, INK_2));
        }
        _ => {}
    }
}

fn paint_structure(painter: &Painter, view: &View) {
    // Structure grid lines with bubbles: A–D across, 1–3 down.
    let grid = Stroke::new(1.0, INK_2);
    let (w, d) = (sample::WIDTH, sample::DEPTH);
    for (i, x) in sample::GRID_X.iter().enumerate() {
        let a = view.to_screen((*x, -0.9));
        let b = view.to_screen((*x, d + 0.3));
        dashed(painter, a, b, grid, 6.0, 4.0);
        painter.circle(a, 10.0, PANEL, grid);
        painter.text(
            a,
            Align2::CENTER_CENTER,
            ((b'A' + i as u8) as char).to_string(),
            sans(12.0),
            INK,
        );
    }
    for (j, y) in sample::GRID_Y.iter().enumerate() {
        let a = view.to_screen((-0.9, *y));
        let b = view.to_screen((w + 0.3, *y));
        dashed(painter, a, b, grid, 6.0, 4.0);
        painter.circle(a, 10.0, PANEL, grid);
        painter.text(
            a,
            Align2::CENTER_CENTER,
            (j + 1).to_string(),
            sans(12.0),
            INK,
        );
    }
    for b in sample::BEAMS {
        let (pa, pb) = (view.to_screen(b.a), view.to_screen(b.b));
        let heavy = b.depth_mm >= 500;
        let stroke = Stroke::new(if heavy { 3.0 } else { 1.5 }, ACCENT_INK);
        if b.secondary {
            dashed(painter, pa, pb, stroke, 10.0, 4.0);
        } else {
            dashed(painter, pa, pb, stroke, 14.0, 4.0);
        }
    }
    for c in sample::COLUMNS {
        let r = view.rect((
            c.x - c.bx / 2.0,
            c.y - c.by / 2.0,
            c.x + c.bx / 2.0,
            c.y + c.by / 2.0,
        ));
        let r = if r.width() < 6.0 {
            ERect::from_center_size(r.center(), Vec2::splat(6.0))
        } else {
            r
        };
        painter.rect_filled(r, CornerRadius::ZERO, INK);
        painter.text(
            r.right_top() + Vec2::new(3.0, -2.0),
            Align2::LEFT_BOTTOM,
            c.id,
            sans(label_size(view, 11.0)),
            INK,
        );
    }
}

fn paint_dims(painter: &Painter, view: &View) {
    let (w, d) = (sample::WIDTH, sample::DEPTH);
    let s = Stroke::new(1.0, INK_2);
    let tick = |p: Pos2| {
        painter.line_segment(
            [p + Vec2::new(-4.0, 4.0), p + Vec2::new(4.0, -4.0)],
            Stroke::new(1.5, INK_2),
        );
    };
    // Overall width below the plan.
    let y = d + 0.6;
    let (a, b) = (view.to_screen((0.0, y)), view.to_screen((w, y)));
    painter.line_segment([a, b], s);
    tick(a);
    tick(b);
    painter.text(
        Pos2::new((a.x + b.x) / 2.0, a.y - 3.0),
        Align2::CENTER_BOTTOM,
        format!("{w:.2} m"),
        mono(12.0),
        INK_2,
    );
    // Overall depth to the right.
    let x = w + 0.6;
    let (a, b) = (view.to_screen((x, 0.0)), view.to_screen((x, d)));
    painter.line_segment([a, b], s);
    tick(a);
    tick(b);
    painter.text(
        Pos2::new(a.x + 6.0, (a.y + b.y) / 2.0),
        Align2::LEFT_CENTER,
        format!("{d:.2} m"),
        mono(12.0),
        INK_2,
    );
}

fn paint_scale_bar(painter: &Painter, view: &View, clip: ERect) {
    let base = Pos2::new(clip.left() + 16.0, clip.bottom() - 18.0);
    let marks = [0.0f32, 1.0, 2.0, 5.0];
    for (i, w) in marks.windows(2).enumerate() {
        let r = ERect::from_min_max(
            base + Vec2::new(w[0] * view.ppm, -6.0),
            base + Vec2::new(w[1] * view.ppm, 0.0),
        );
        let fill = if i % 2 == 0 { INK } else { PANEL };
        painter.rect(
            r,
            CornerRadius::ZERO,
            fill,
            Stroke::new(1.0, INK),
            StrokeKind::Inside,
        );
    }
    for m in marks {
        painter.text(
            base + Vec2::new(m * view.ppm, 3.0),
            Align2::CENTER_TOP,
            format!("{m:.0}"),
            mono(11.0),
            INK_2,
        );
    }
    painter.text(
        base + Vec2::new(5.0 * view.ppm + 8.0, -3.0),
        Align2::LEFT_CENTER,
        "m",
        mono(11.0),
        INK_2,
    );
}

/// A small plan thumbnail for layout cards: walls and room fills only.
pub fn paint_thumbnail(painter: &Painter, rect: ERect, floor_index: usize) {
    let fl = house::floor(floor_index);
    let view = View::fit(rect, (0.0, 0.0, sample::WIDTH, sample::DEPTH), 6.0);
    for room in fl.rooms {
        let pts: Vec<Pos2> = room.poly.iter().map(|p| view.to_screen(*p)).collect();
        fill_polygon(
            painter,
            &pts,
            if room.void {
                PANEL
            } else {
                room_fill(room.kind)
            },
        );
    }
    paint_walls(painter, &view, &fl);
}

/// Thumbnail from plain room rectangles `(x0, y0, x1, y1, kind)` for sketch layouts.
pub fn paint_rect_thumbnail(
    painter: &Painter,
    rect: ERect,
    rooms: &[(f64, f64, f64, f64, Option<sth_model::RoomKind>)],
) {
    let view = View::fit(rect, (0.0, 0.0, sample::WIDTH, sample::DEPTH), 6.0);
    let t = sample::T_EXT;
    painter.rect_filled(
        view.rect((0.0, 0.0, sample::WIDTH, sample::DEPTH)),
        CornerRadius::ZERO,
        WALL,
    );
    painter.rect_filled(
        view.rect((t, t, sample::WIDTH - t, sample::DEPTH - t)),
        CornerRadius::ZERO,
        WALL_INTERNAL,
    );
    for &(x0, y0, x1, y1, kind) in rooms {
        let fill = kind.map(room_fill).unwrap_or(PANEL);
        painter.rect_filled(view.rect((x0, y0, x1, y1)), CornerRadius::ZERO, fill);
    }
}
