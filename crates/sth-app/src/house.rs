//! The sample house as the app edits it: the model from `sth_model::sample`
//! plus the user's changes (moved furniture, doors opened the other way,
//! sliding doors), and the "things to fix" checks measured on that geometry.

use std::collections::{HashMap, HashSet};

use sth_model::{first_floor, ground_floor, Door, Floor, Furniture, Pt, Rect, Room, Wall};

pub const FLOOR_NAMES: [&str; 2] = ["Ground", "First"];

pub fn floor(i: usize) -> Floor {
    if i == 0 {
        ground_floor()
    } else {
        first_floor()
    }
}

/// Changes the user made on top of the sample model. Every change can be undone.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Edits {
    pub moved: HashMap<&'static str, (f64, f64)>,
    pub door_side: HashMap<&'static str, i8>,
    pub sliding: HashSet<&'static str>,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Fix {
    MoveFurniture { id: &'static str, dx: f64, dy: f64 },
    OpenOutwards { door: &'static str },
    Sliding { door: &'static str },
}

impl Edits {
    pub fn apply(&mut self, fix: Fix) {
        match fix {
            Fix::MoveFurniture { id, dx, dy } => {
                let e = self.moved.entry(id).or_insert((0.0, 0.0));
                e.0 += dx;
                e.1 += dy;
            }
            Fix::OpenOutwards { door } => {
                let cur = self.door_side.get(door).copied();
                match cur {
                    Some(_) => {
                        self.door_side.remove(door);
                    }
                    None => {
                        let d = find_door(door).expect("door exists");
                        self.door_side.insert(door, -d.side);
                    }
                }
            }
            Fix::Sliding { door } => {
                if !self.sliding.remove(door) {
                    self.sliding.insert(door);
                }
            }
        }
    }

    /// Undo a fix: every fix is its own inverse except a move, which goes back.
    pub fn revert(&mut self, fix: Fix) {
        match fix {
            Fix::MoveFurniture { id, dx, dy } => self.apply(Fix::MoveFurniture {
                id,
                dx: -dx,
                dy: -dy,
            }),
            other => self.apply(other),
        }
    }

    pub fn furniture_rect(&self, f: &Furniture) -> Rect {
        let (dx, dy) = self.moved.get(f.id).copied().unwrap_or((0.0, 0.0));
        let (x0, y0, x1, y1) = f.rect;
        (x0 + dx, y0 + dy, x1 + dx, y1 + dy)
    }

    pub fn door_side(&self, d: &Door) -> i8 {
        self.door_side.get(d.id).copied().unwrap_or(d.side)
    }

    pub fn is_sliding(&self, d: &Door) -> bool {
        self.sliding.contains(d.id)
    }
}

fn find_door(id: &str) -> Option<Door> {
    (0..2)
        .flat_map(|i| floor(i).doors.iter().copied())
        .find(|d| d.id == id)
}

pub fn wall_of(fl: &Floor, id: &str) -> Option<Wall> {
    fl.walls.iter().copied().find(|w| w.id == id)
}

/// Is the host wall horizontal (runs along x)?
pub fn horizontal(w: &Wall) -> bool {
    let (x0, y0, x1, y1) = w.rect;
    (x1 - x0) >= (y1 - y0)
}

/// Door swing: hinge point, leaf length, step along the wall towards the
/// opening (+1/-1) and the swing side (+1/-1), and whether the wall is horizontal.
#[derive(Debug, Clone, Copy)]
pub struct Swing {
    pub hinge: Pt,
    pub r: f64,
    pub along: f64,
    pub side: f64,
    pub horizontal: bool,
}

impl Swing {
    /// Map (u along the wall, v into the room) to plan coordinates.
    pub fn at(&self, u: f64, v: f64) -> Pt {
        let (hx, hy) = self.hinge;
        if self.horizontal {
            (hx + self.along * u, hy + self.side * v)
        } else {
            (hx + self.side * v, hy + self.along * u)
        }
    }

    pub fn contains(&self, p: Pt) -> bool {
        let (px, py) = (p.0 - self.hinge.0, p.1 - self.hinge.1);
        let (u, v) = if self.horizontal {
            (self.along * px, self.side * py)
        } else {
            (self.along * py, self.side * px)
        };
        u >= 0.0 && v >= 0.0 && u * u + v * v <= self.r * self.r
    }

    /// Quarter-disc outline: hinge, then the arc.
    pub fn sector(&self, n: usize) -> Vec<Pt> {
        let mut pts = vec![self.hinge];
        for k in 0..=n {
            let t = std::f64::consts::FRAC_PI_2 * k as f64 / n as f64;
            pts.push(self.at(self.r * t.cos(), self.r * t.sin()));
        }
        pts
    }
}

pub fn swing(fl: &Floor, d: &Door, side: i8) -> Option<Swing> {
    let w = wall_of(fl, d.wall)?;
    let (x0, y0, x1, y1) = w.rect;
    let h = horizontal(&w);
    let r = d.width;
    let c = d.along;
    let hinge = if h {
        let hx = if d.hinge_end < 0 {
            c - r / 2.0
        } else {
            c + r / 2.0
        };
        (hx, if side < 0 { y0 } else { y1 })
    } else {
        let hy = if d.hinge_end < 0 {
            c - r / 2.0
        } else {
            c + r / 2.0
        };
        (if side < 0 { x0 } else { x1 }, hy)
    };
    Some(Swing {
        hinge,
        r,
        along: -(d.hinge_end as f64),
        side: side as f64,
        horizontal: h,
    })
}

/// Area of the swing that falls inside `rect`, m² (sampled on a fine grid).
pub fn overlap(s: &Swing, rect: Rect) -> f64 {
    let (x0, y0, x1, y1) = rect;
    let n = 80;
    let (dx, dy) = ((x1 - x0) / n as f64, (y1 - y0) / n as f64);
    let mut hit = 0usize;
    for i in 0..n {
        let x = x0 + (i as f64 + 0.5) * dx;
        for j in 0..n {
            let y = y0 + (j as f64 + 0.5) * dy;
            if s.contains((x, y)) {
                hit += 1;
            }
        }
    }
    hit as f64 * dx * dy
}

fn point_rect_dist(p: Pt, r: Rect) -> f64 {
    let dx = (r.0 - p.0).max(0.0).max(p.0 - r.2);
    let dy = (r.1 - p.1).max(0.0).max(p.1 - r.3);
    dx.hypot(dy)
}

/// Smallest gap between the swing and `rect`, m (0 when they touch).
pub fn clearance(s: &Swing, rect: Rect) -> f64 {
    if overlap(s, rect) > 0.0 {
        return 0.0;
    }
    let mut best = f64::MAX;
    let n = 48;
    for k in 0..=n {
        let t = k as f64 / n as f64;
        let a = std::f64::consts::FRAC_PI_2 * t;
        for p in [
            s.at(s.r * a.cos(), s.r * a.sin()),
            s.at(s.r * t, 0.0),
            s.at(0.0, s.r * t),
        ] {
            best = best.min(point_rect_dist(p, rect));
        }
    }
    best
}

const CLASH_M2: f64 = 0.005;
/// Space a door leaf needs to stay away from furniture when it opens, m.
pub const DOOR_CLEARANCE: f64 = 0.15;
const MOVABLE: &[&str] = &["bed", "table", "dining", "desk", "sofa", "chair"];

#[derive(Debug, Clone, PartialEq)]
pub struct Issue {
    pub floor: usize,
    pub door: &'static str,
    pub furniture: &'static str,
    pub text: String,
    pub fix_label: String,
    pub fix: Fix,
    pub detail: String,
}

fn thing(kind: &str) -> &str {
    match kind {
        "basin" => "wash basin",
        "wc" => "WC pan",
        "unit" => "storage unit",
        "dining" => "dining table",
        other => other,
    }
}

fn door_name(name: &str) -> String {
    match name {
        "Bath" => "bathroom".into(),
        other => other.into(),
    }
}

fn room_of<'a>(fl: &'a Floor, id: &str) -> Option<&'a Room> {
    fl.rooms.iter().find(|r| r.id == id)
}

fn bbox(poly: &[Pt]) -> Rect {
    poly.iter().fold(
        (f64::MAX, f64::MAX, f64::MIN, f64::MIN),
        |(a, b, c, d), &(x, y)| (a.min(x), b.min(y), c.max(x), d.max(y)),
    )
}

fn rects_overlap(a: Rect, b: Rect) -> bool {
    a.0 < b.2 - 1e-9 && b.0 < a.2 - 1e-9 && a.1 < b.3 - 1e-9 && b.1 < a.3 - 1e-9
}

/// Every door that swings into a piece of furniture, with one fix each.
pub fn find_issues(edits: &Edits) -> Vec<Issue> {
    let mut out = Vec::new();
    for fi in 0..2 {
        let fl = floor(fi);
        for d in fl.doors {
            if edits.is_sliding(d) {
                continue;
            }
            let side = edits.door_side(d);
            let Some(s) = swing(&fl, d, side) else {
                continue;
            };
            for f in fl.furniture {
                let rect = edits.furniture_rect(f);
                let hit = overlap(&s, rect);
                if hit <= CLASH_M2 {
                    continue;
                }
                let (fix, fix_label, detail) = choose_fix(&fl, d, f, side, edits);
                out.push(Issue {
                    floor: fi,
                    door: d.id,
                    furniture: f.id,
                    text: format!("The {} door hits the {}.", door_name(d.name), thing(f.kind)),
                    fix_label,
                    fix,
                    detail: format!(
                        "Door {} ({:.2} m) sweeps {:.2} m² of {} {}. {}",
                        d.id, d.width, hit, f.kind, f.id, detail
                    ),
                });
            }
        }
    }
    out
}

fn choose_fix(
    fl: &Floor,
    d: &Door,
    f: &Furniture,
    side: i8,
    edits: &Edits,
) -> (Fix, String, String) {
    let s = swing(fl, d, side).expect("door has a wall");
    let rect = edits.furniture_rect(f);
    if MOVABLE.contains(&f.kind) {
        let room = room_of(fl, f.room).map(|r| bbox(r.poly));
        let others: Vec<Rect> = fl
            .furniture
            .iter()
            .filter(|o| o.id != f.id)
            .map(|o| edits.furniture_rect(o))
            .collect();
        for step in 1..=12 {
            let dist = 0.05 * step as f64;
            for (dx, dy, dir) in [
                (-dist, 0.0, "west"),
                (dist, 0.0, "east"),
                (0.0, -dist, "back"),
                (0.0, dist, "forward"),
            ] {
                let r = (rect.0 + dx, rect.1 + dy, rect.2 + dx, rect.3 + dy);
                let inside = room.is_none_or(|b| {
                    r.0 >= b.0 - 1e-9 && r.1 >= b.1 - 1e-9 && r.2 <= b.2 + 1e-9 && r.3 <= b.3 + 1e-9
                });
                if inside && overlap(&s, r) == 0.0 && !others.iter().any(|o| rects_overlap(*o, r)) {
                    return (
                        Fix::MoveFurniture { id: f.id, dx, dy },
                        format!("Move the {} a little", thing(f.kind)),
                        format!("The fix moves it {dist:.2} m {dir}."),
                    );
                }
            }
        }
    }
    let out = swing(fl, d, -side).expect("door has a wall");
    let min_gap = fl
        .furniture
        .iter()
        .map(|o| clearance(&out, edits.furniture_rect(o)))
        .fold(f64::MAX, f64::min);
    if min_gap >= DOOR_CLEARANCE {
        return (
            Fix::OpenOutwards { door: d.id },
            "Open the door outwards".into(),
            "Opening it the other way is clear.".into(),
        );
    }
    (
        Fix::Sliding { door: d.id },
        "Use a sliding door".into(),
        format!("Opening it the other way leaves only {min_gap:.2} m to the nearest furniture."),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sample_house_has_three_door_clashes() {
        let issues = find_issues(&Edits::default());
        let mut doors: Vec<_> = issues.iter().map(|i| (i.door, i.furniture)).collect();
        doors.sort();
        assert_eq!(doors, vec![("D10", "F13"), ("D5", "F10"), ("D9", "F17")]);
    }

    #[test]
    fn fixes_clear_every_clash_and_undo() {
        let mut e = Edits::default();
        let issues = find_issues(&e);
        let fixes: Vec<Fix> = issues.iter().map(|i| i.fix).collect();
        assert!(matches!(
            issues.iter().find(|i| i.door == "D10").unwrap().fix,
            Fix::MoveFurniture { id: "F13", .. }
        ));
        assert_eq!(
            issues.iter().find(|i| i.door == "D9").unwrap().fix,
            Fix::OpenOutwards { door: "D9" }
        );
        assert_eq!(
            issues.iter().find(|i| i.door == "D5").unwrap().fix,
            Fix::Sliding { door: "D5" }
        );
        for f in &fixes {
            e.apply(*f);
        }
        assert!(find_issues(&e).is_empty());
        for f in fixes.iter().rev() {
            e.revert(*f);
        }
        assert_eq!(find_issues(&Edits::default()).len(), find_issues(&e).len());
        assert!(e.door_side.is_empty() && e.sliding.is_empty());
    }
}
