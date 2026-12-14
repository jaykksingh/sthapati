//! A light isometric 3D view of the sample house, painted with the egui
//! painter: wall solids with directional shading, room floors, glass, a
//! pitched roof, and the build-plan (4D) states built / in progress / not started.

use eframe::egui::{
    Align2, Color32, CornerRadius, Painter, Pos2, Rect as ERect, Shape, Stroke, Vec2,
};
use sth_model::sample;

use crate::house;
use crate::plan_painter::fill_polygon;
use crate::theme::*;

const COS30: f32 = 0.866_025_4;
const SIN30: f32 = 0.5;

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum State {
    Built,
    InProgress(Phase),
    NotStarted,
}

#[derive(Debug, Clone, Copy)]
struct Decal {
    /// Along-wall start and end (plan coordinate), sill and head heights above the floor.
    a: f64,
    b: f64,
    z0: f64,
    z1: f64,
    colour: Color32,
}

#[derive(Debug, Clone)]
struct Solid {
    x0: f64,
    y0: f64,
    x1: f64,
    y1: f64,
    z0: f64,
    z1: f64,
    top: Color32,
    face: Color32,
    shade: Color32,
    state: State,
    /// Openings on the +y face (horizontal walls) or the +x face (vertical walls).
    decals: Vec<Decal>,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Options {
    pub first_floor: bool,
    pub roof: bool,
    /// Build-plan week (1..=14); `None` shows the finished house.
    pub week: Option<u32>,
    pub yaw_flip: bool,
}

impl Default for Options {
    fn default() -> Self {
        Self {
            first_floor: true,
            roof: false,
            week: None,
            yaw_flip: false,
        }
    }
}

/// Build-plan tasks: name, phase, first week, last week.
pub const TASKS: &[(&str, Phase, u32, u32)] = &[
    ("Digging and foundation", Phase::Site, 1, 2),
    ("Ground floor pillars and walls", Phase::Structure, 3, 5),
    ("First floor slab (upstairs floor)", Phase::Structure, 6, 6),
    ("First floor pillars and walls", Phase::Structure, 7, 8),
    ("Roof", Phase::Roof, 9, 10),
    ("Windows and doors", Phase::Envelope, 11, 11),
    ("Wiring and plumbing", Phase::Services, 11, 12),
    ("Plaster, floors and paint", Phase::Finishes, 12, 14),
];
pub const WEEKS: u32 = 14;

pub fn task_state(task: usize, week: Option<u32>) -> State {
    let Some(w) = week else { return State::Built };
    let (_, phase, a, b) = TASKS[task];
    if w > b {
        State::Built
    } else if w >= a {
        State::InProgress(phase)
    } else {
        State::NotStarted
    }
}

struct Proj {
    origin: Pos2,
    s: f32,
    flip: bool,
}

impl Proj {
    fn p(&self, x: f64, y: f64, z: f64) -> Pos2 {
        let (x, y) = if self.flip {
            (sample::WIDTH - x, y)
        } else {
            (x, y)
        };
        let (x, y, z) = (x as f32, y as f32, z as f32);
        // With the flip the x axis is mirrored, so swap the screen direction too.
        let sx = if self.flip {
            (y - x) * COS30
        } else {
            (x - y) * COS30
        };
        self.origin + Vec2::new(sx, (x + y) * SIN30 - z) * self.s
    }
}

fn wall_solids(floor_index: usize, z: f64, state: State, out: &mut Vec<Solid>) {
    let fl = house::floor(floor_index);
    for w in fl.walls {
        let (x0, y0, x1, y1) = w.rect;
        let mut decals = Vec::new();
        let horizontal = house::horizontal(w);
        // Openings are shown on the faces the viewer sees: the front and the east side.
        let faces_viewer = (horizontal && y1 >= sample::DEPTH - 1e-6)
            || (!horizontal && x1 >= sample::WIDTH - 1e-6);
        if faces_viewer {
            for win in fl.windows.iter().filter(|o| o.wall == w.id) {
                decals.push(Decal {
                    a: win.along - win.width / 2.0,
                    b: win.along + win.width / 2.0,
                    z0: 0.9,
                    z1: 2.1,
                    colour: GLASS,
                });
            }
            for d in fl.doors.iter().filter(|o| o.wall == w.id) {
                decals.push(Decal {
                    a: d.along - d.width / 2.0,
                    b: d.along + d.width / 2.0,
                    z0: 0.0,
                    z1: 2.1,
                    colour: WALL,
                });
            }
        }
        out.push(Solid {
            x0,
            y0,
            x1,
            y1,
            z0: z,
            z1: z + sample::WALL_H,
            top: if w.external { WALL } else { WALL_INTERNAL },
            face: WALL_FACE,
            shade: WALL_SHADE,
            state,
            decals,
        });
    }
}

/// Is `a` behind `b` as seen from the front-east (+x, +y, above)?
fn behind(a: &Solid, b: &Solid, flip: bool) -> bool {
    let e = 1e-6;
    let x_behind = if flip {
        a.x0 >= b.x1 - e
    } else {
        a.x1 <= b.x0 + e
    };
    x_behind || a.y1 <= b.y0 + e || a.z1 <= b.z0 + e
}

fn depth_sort(mut items: Vec<Solid>, flip: bool) -> Vec<Solid> {
    // Simple topological order: repeatedly take a solid that nothing remaining is behind... reversed.
    let mut out = Vec::with_capacity(items.len());
    while !items.is_empty() {
        let n = items.len();
        let pick = (0..n)
            .find(|&i| {
                (0..n).all(|j| {
                    j == i
                        || !behind(&items[j], &items[i], flip)
                        || behind(&items[i], &items[j], flip)
                })
            })
            .unwrap_or(0);
        out.push(items.remove(pick));
    }
    out
}

fn ghost_fill() -> Color32 {
    Color32::from_rgba_unmultiplied(255, 255, 255, 46)
}

fn colours(s: &Solid) -> (Color32, Color32, Color32) {
    match s.state {
        State::Built => (s.top, s.face, s.shade),
        State::InProgress(ph) => {
            let c = ph.colour();
            (c, shade(c, 0.92), shade(c, 0.78))
        }
        State::NotStarted => (ghost_fill(), ghost_fill(), ghost_fill()),
    }
}

fn paint_solid(painter: &Painter, pr: &Proj, s: &Solid) {
    let (top, face, shade) = colours(s);
    let ghost = s.state == State::NotStarted;
    let p = |x, y, z| pr.p(x, y, z);
    let east_x = if pr.flip { s.x0 } else { s.x1 };
    // Front (+y) face.
    let front = [
        p(s.x0, s.y1, s.z0),
        p(s.x1, s.y1, s.z0),
        p(s.x1, s.y1, s.z1),
        p(s.x0, s.y1, s.z1),
    ];
    // Side face (east, or west when flipped).
    let side = [
        p(east_x, s.y0, s.z0),
        p(east_x, s.y1, s.z0),
        p(east_x, s.y1, s.z1),
        p(east_x, s.y0, s.z1),
    ];
    let topf = [
        p(s.x0, s.y0, s.z1),
        p(s.x1, s.y0, s.z1),
        p(s.x1, s.y1, s.z1),
        p(s.x0, s.y1, s.z1),
    ];
    let outline = if ghost {
        Stroke::NONE
    } else {
        Stroke::new(0.6, WALL.gamma_multiply(0.5))
    };
    painter.add(Shape::convex_polygon(front.to_vec(), face, outline));
    painter.add(Shape::convex_polygon(side.to_vec(), shade, outline));
    painter.add(Shape::convex_polygon(topf.to_vec(), top, outline));
    if !ghost && s.state == State::Built {
        let horizontal = (s.x1 - s.x0) >= (s.y1 - s.y0);
        for d in &s.decals {
            let q: Vec<Pos2> = if horizontal {
                vec![
                    p(d.a, s.y1, s.z0 + d.z0),
                    p(d.b, s.y1, s.z0 + d.z0),
                    p(d.b, s.y1, s.z0 + d.z1),
                    p(d.a, s.y1, s.z0 + d.z1),
                ]
            } else {
                vec![
                    p(east_x, d.a, s.z0 + d.z0),
                    p(east_x, d.b, s.z0 + d.z0),
                    p(east_x, d.b, s.z0 + d.z1),
                    p(east_x, d.a, s.z0 + d.z1),
                ]
            };
            painter.add(Shape::convex_polygon(q, d.colour, Stroke::new(1.0, WALL)));
        }
    }
}

fn paint_ghost_outline(painter: &Painter, pr: &Proj, s: &Solid) {
    let p = |x, y, z| pr.p(x, y, z);
    let pts = [
        p(s.x0, s.y1, s.z0),
        p(s.x1, s.y1, s.z0),
        p(s.x1, s.y0, s.z0),
        p(s.x1, s.y0, s.z1),
        p(s.x0, s.y0, s.z1),
        p(s.x0, s.y1, s.z1),
        p(s.x0, s.y1, s.z0),
    ];
    painter.extend(Shape::dashed_line(
        &pts,
        Stroke::new(1.0, GHOST_LINE),
        4.0,
        3.0,
    ));
    painter.extend(Shape::dashed_line(
        &[
            p(s.x0, s.y1, s.z1),
            p(s.x1, s.y1, s.z1),
            p(s.x1, s.y0, s.z1),
        ],
        Stroke::new(1.0, GHOST_LINE),
        4.0,
        3.0,
    ));
    painter.extend(Shape::dashed_line(
        &[p(s.x1, s.y1, s.z0), p(s.x1, s.y1, s.z1)],
        Stroke::new(1.0, GHOST_LINE),
        4.0,
        3.0,
    ));
}

fn floor_polys(painter: &Painter, pr: &Proj, floor_index: usize, z: f64, state: State) {
    let fl = house::floor(floor_index);
    for room in fl.rooms.iter().filter(|r| !r.void) {
        let pts: Vec<Pos2> = room.poly.iter().map(|&(x, y)| pr.p(x, y, z)).collect();
        let c = match state {
            State::Built => room_fill(room.kind),
            State::InProgress(ph) => ph.colour().gamma_multiply(0.35),
            State::NotStarted => continue,
        };
        fill_polygon(painter, &pts, c);
    }
}

/// Paint the house into `rect`. Returns nothing; all drawing goes to `painter`.
pub fn paint_house(painter: &Painter, rect: ERect, opt: &Options) {
    painter.rect_filled(rect, CornerRadius::ZERO, CANVAS);
    let (w, d) = (sample::WIDTH, sample::DEPTH);
    let top_z = 2.0 * sample::STOREY + if opt.roof { 3.4 } else { 0.0 };
    // Fit: projected extent of the bounding box.
    let span_x = (w + d) as f32 * COS30;
    let span_y = (w + d) as f32 * SIN30 + top_z as f32 + 1.0;
    let s = ((rect.width() - 80.0) / span_x).min((rect.height() - 80.0) / span_y);
    let probe = Proj {
        origin: Pos2::ZERO,
        s,
        flip: opt.yaw_flip,
    };
    let corners = [
        probe.p(0.0, 0.0, 0.0),
        probe.p(w, 0.0, 0.0),
        probe.p(0.0, d, 0.0),
        probe.p(w, d, 0.0),
        probe.p(0.0, 0.0, top_z),
        probe.p(w, d, top_z),
        probe.p(w, 0.0, top_z),
        probe.p(0.0, d, top_z),
    ];
    let bb = ERect::from_points(&corners);
    let pr = Proj {
        origin: rect.center() - bb.center().to_vec2(),
        s,
        flip: opt.yaw_flip,
    };

    // Ground and plinth.
    let g = 1.5;
    let ground = vec![
        pr.p(-g, -g, -0.45),
        pr.p(w + g, -g, -0.45),
        pr.p(w + g, d + g, -0.45),
        pr.p(-g, d + g, -0.45),
    ];
    painter.add(Shape::convex_polygon(
        ground,
        GROUND,
        Stroke::new(1.0, BORDER),
    ));

    let week = opt.week;
    let st_found = task_state(0, week);
    let st_gf = task_state(1, week);
    let st_slab = task_state(2, week);
    let st_ff = task_state(3, week);
    let st_roof = task_state(4, week);
    let st_fin = task_state(7, week);

    let plinth = Solid {
        x0: 0.0,
        y0: 0.0,
        x1: w,
        y1: d,
        z0: -0.45,
        z1: 0.0,
        top: GRID_MAJOR,
        face: WALL_SHADE,
        shade: shade(WALL_SHADE, 0.85),
        state: st_found,
        decals: vec![],
    };
    let mut ghosts = Vec::new();
    paint_or_defer(painter, &pr, plinth, &mut ghosts);
    if st_found == State::Built {
        floor_polys(
            painter,
            &pr,
            0,
            0.0,
            if week.is_some() { st_fin } else { State::Built },
        );
    }

    let mut solids = Vec::new();
    wall_solids(0, 0.0, st_gf, &mut solids);
    if opt.first_floor {
        // First-floor slab as a thin solid under the first-floor rooms.
        let z = sample::STOREY;
        let slab = Solid {
            x0: 0.0,
            y0: 0.0,
            x1: w,
            y1: d,
            z0: sample::WALL_H,
            z1: z,
            top: GRID_MAJOR,
            face: WALL_FACE,
            shade: WALL_SHADE,
            state: st_slab,
            decals: vec![],
        };
        for s in depth_sort(solids, opt.yaw_flip) {
            paint_or_defer(painter, &pr, s, &mut ghosts);
        }
        paint_or_defer(painter, &pr, slab, &mut ghosts);
        if st_slab == State::Built {
            floor_polys(
                painter,
                &pr,
                1,
                z + 0.002,
                if week.is_some() { st_fin } else { State::Built },
            );
        }
        let mut upper = Vec::new();
        wall_solids(1, z, st_ff, &mut upper);
        for s in depth_sort(upper, opt.yaw_flip) {
            paint_or_defer(painter, &pr, s, &mut ghosts);
        }
        if opt.roof || week.is_some() {
            paint_roof(painter, &pr, 2.0 * sample::STOREY - sample::SLAB, st_roof);
        }
    } else {
        for s in depth_sort(solids, opt.yaw_flip) {
            paint_or_defer(painter, &pr, s, &mut ghosts);
        }
    }
    for s in &ghosts {
        paint_ghost_outline(painter, &pr, s);
    }

    let n = Pos2::new(rect.right() - 40.0, rect.top() + 40.0);
    painter.circle(n, 16.0, PANEL, Stroke::new(1.0, BORDER));
    let north = pr.p(w / 2.0, 0.0, 0.0) - pr.p(w / 2.0, d, 0.0);
    let dir = north.normalized() * 12.0;
    painter.arrow(n - dir * 0.8, dir * 1.6, Stroke::new(1.5, INK));
    painter.text(n + dir * 1.9, Align2::CENTER_CENTER, "N", sans(12.0), INK);
}

fn paint_or_defer(painter: &Painter, pr: &Proj, s: Solid, ghosts: &mut Vec<Solid>) {
    paint_solid(painter, pr, &s);
    if s.state == State::NotStarted {
        ghosts.push(s);
    }
}

fn paint_roof(painter: &Painter, pr: &Proj, eave_z: f64, state: State) {
    let (w, d, ov) = (sample::WIDTH, sample::DEPTH, sample::OVERHANG);
    let rise = (d / 2.0 + ov) * sample::PITCH_DEG.to_radians().tan();
    let ridge_z = eave_z + rise;
    let (x0, x1, y0, y1, ym) = (-ov, w + ov, -ov, d + ov, d / 2.0);
    let (front, back, gable) = match state {
        State::Built => (ROOF, ROOF_SHADE, WALL_FACE),
        State::InProgress(ph) => (
            ph.colour(),
            shade(ph.colour(), 0.8),
            shade(ph.colour(), 0.9),
        ),
        State::NotStarted => (ghost_fill(), ghost_fill(), ghost_fill()),
    };
    let east_x = if pr.flip { x0 } else { x1 };
    let p = |x, y, z| pr.p(x, y, z);
    let back_plane = vec![
        p(x0, y0, eave_z),
        p(x1, y0, eave_z),
        p(x1, ym, ridge_z),
        p(x0, ym, ridge_z),
    ];
    let front_plane = vec![
        p(x0, ym, ridge_z),
        p(x1, ym, ridge_z),
        p(x1, y1, eave_z),
        p(x0, y1, eave_z),
    ];
    let gable_end = vec![
        p(east_x, y0, eave_z),
        p(east_x, y1, eave_z),
        p(east_x, ym, ridge_z),
    ];
    let edge = if state == State::NotStarted {
        Stroke::new(1.0, GHOST_LINE)
    } else {
        Stroke::new(1.0, shade(ROOF_SHADE, 0.8))
    };
    painter.add(Shape::convex_polygon(back_plane, back, edge));
    painter.add(Shape::convex_polygon(gable_end, gable, edge));
    painter.add(Shape::convex_polygon(front_plane, front, edge));
    if state == State::Built {
        // Tile courses on the front plane.
        for k in 1..8 {
            let t = k as f64 / 8.0;
            let y = ym + (y1 - ym) * t;
            let z = ridge_z + (eave_z - ridge_z) * t;
            painter.line_segment([p(x0, y, z), p(x1, y, z)], Stroke::new(0.7, ROOF_SHADE));
        }
    }
}
