//! The wall network: centreline segments with thickness, kept as a planar graph.
//!
//! Invariant kept by every edit: two walls meet only at shared end points.
//! A wall end that lands on another wall splits it (T), crossing walls split
//! each other (X), and collinear overlapping walls merge. Because of that the
//! walls form a planar graph whose bounded faces are the rooms.

use std::collections::{BTreeMap, BTreeSet};

use crate::predicates::{dot_i, on_open, orient_i, to_grid, to_m, IP, SCALE};
use sth_model::{Floor, Pt};

#[derive(Debug, Clone, PartialEq)]
pub struct WallSeg {
    pub id: u32,
    pub a: Pt,
    pub b: Pt,
    pub thickness: f64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum JoinKind {
    /// Two wall ends met at a corner.
    L,
    /// A wall end landed on another wall, which was split.
    T,
    /// Two walls crossed and both were split.
    X,
    /// A collinear wall was merged into an existing one.
    Merge,
}

#[derive(Debug, Clone, PartialEq)]
pub struct JoinEvent {
    pub kind: JoinKind,
    pub at: Pt,
    pub walls: Vec<u32>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct AddResult {
    /// Id of the new wall (the piece that starts at `a` if it was split);
    /// 0 if the wall was rejected because it collapsed to a point.
    pub id: u32,
    pub joins: Vec<JoinEvent>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct DetectedRoom {
    /// Counter-clockwise boundary along wall faces (net of wall thickness).
    pub poly: Vec<Pt>,
    /// Net floor area, m².
    pub area: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub enum HealAction {
    MergedCollinear { kept: u32, removed: u32 },
    ClosedGap { at: Pt, gap: f64 },
    RemovedDuplicate { removed: u32 },
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct W {
    id: u32,
    a: IP,
    b: IP,
    /// Thickness in grid steps (0.1 mm).
    t: i64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct State {
    walls: Vec<W>,
    next_id: u32,
}

impl Default for State {
    fn default() -> Self {
        State {
            walls: Vec::new(),
            next_id: 1,
        }
    }
}

/// A floor plan's wall network.
#[derive(Debug, Clone)]
pub struct Plan {
    tol: i64,
    st: State,
    undo: Vec<State>,
    redo: Vec<State>,
}

impl Default for Plan {
    fn default() -> Self {
        Plan::new(crate::JOIN_TOLERANCE)
    }
}

fn dist(p: IP, q: IP) -> f64 {
    let dx = (p.0 - q.0) as f64;
    let dy = (p.1 - q.1) as f64;
    dx.hypot(dy)
}

/// Foot of the perpendicular from `p` onto the open segment `a-b`, snapped to
/// the grid, and its distance in grid steps. None when the foot is not inside.
fn project(p: IP, a: IP, b: IP) -> Option<(f64, IP)> {
    let len2 = dot_i(a, b, b);
    if len2 == 0 {
        return None;
    }
    let s = dot_i(a, p, b) as f64 / len2 as f64;
    if s <= 0.0 || s >= 1.0 {
        return None;
    }
    let fx = a.0 as f64 + s * (b.0 - a.0) as f64;
    let fy = a.1 as f64 + s * (b.1 - a.1) as f64;
    let q = (fx.round() as i64, fy.round() as i64);
    if q == a || q == b {
        return None;
    }
    let d = (p.0 as f64 - fx).hypot(p.1 as f64 - fy);
    Some((d, q))
}

fn event(kind: JoinKind, at: IP, mut walls: Vec<u32>) -> JoinEvent {
    walls.sort_unstable();
    walls.dedup();
    JoinEvent {
        kind,
        at: to_m(at),
        walls,
    }
}

impl State {
    fn fresh(&mut self) -> u32 {
        let id = self.next_id;
        self.next_id += 1;
        id
    }

    fn index(&self, id: u32) -> Option<usize> {
        self.walls.iter().position(|w| w.id == id)
    }

    fn walls_at(&self, p: IP) -> Vec<u32> {
        self.walls
            .iter()
            .filter(|w| w.a == p || w.b == p)
            .map(|w| w.id)
            .collect()
    }

    fn degree(&self, p: IP) -> usize {
        self.walls.iter().filter(|w| w.a == p || w.b == p).count()
    }

    fn vertices(&self) -> BTreeSet<IP> {
        self.walls.iter().flat_map(|w| [w.a, w.b]).collect()
    }

    /// Split wall `i` at interior point `q`; returns the id of the new far piece.
    fn split(&mut self, i: usize, q: IP) -> u32 {
        let nid = self.fresh();
        let w = self.walls[i].clone();
        self.walls[i].b = q;
        self.walls.push(W {
            id: nid,
            a: q,
            b: w.b,
            t: w.t,
        });
        nid
    }

    /// If exactly two walls meet at `p`, run straight through it and have the
    /// same thickness, join them into one (the lower id is kept).
    fn merge_at(&mut self, p: IP) -> Option<(u32, u32)> {
        let at: Vec<usize> = (0..self.walls.len())
            .filter(|&i| self.walls[i].a == p || self.walls[i].b == p)
            .collect();
        if at.len() != 2 {
            return None;
        }
        let far = |w: &W| if w.a == p { w.b } else { w.a };
        let (w1, w2) = (self.walls[at[0]].clone(), self.walls[at[1]].clone());
        let (f1, f2) = (far(&w1), far(&w2));
        if w1.t != w2.t || orient_i(f1, p, f2) != 0 || dot_i(p, f1, f2) >= 0 {
            return None;
        }
        let (keep, gone) = if w1.id < w2.id {
            (at[0], at[1])
        } else {
            (at[1], at[0])
        };
        let kept_id = self.walls[keep].id;
        let removed_id = self.walls[gone].id;
        let far_gone = far(&self.walls[gone]);
        let k = &mut self.walls[keep];
        if k.a == p {
            k.a = far_gone;
        } else {
            k.b = far_gone;
        }
        self.walls.remove(gone);
        Some((kept_id, removed_id))
    }

    /// Whether a wall could run from `from` (an existing end) to `to` without
    /// crossing or overlapping any wall other than those at `skip`.
    fn clear_path(&self, skip: &[usize], from: IP, to: IP) -> bool {
        self.walls.iter().enumerate().all(|(k, w)| {
            if skip.contains(&k) {
                return true;
            }
            let crosses = orient_i(from, to, w.a).signum() * orient_i(from, to, w.b).signum() < 0
                && orient_i(w.a, w.b, from).signum() * orient_i(w.a, w.b, to).signum() < 0;
            !(crosses
                || on_open(w.a, from, to)
                || on_open(w.b, from, to)
                || on_open(to, w.a, w.b)
                || on_open(from, w.a, w.b))
        })
    }

    /// Snap-rounding clean-up. Rounding crossing points to the grid can leave
    /// near-coincident ends, a vertex a hair off a wall, or a fresh crossing.
    /// Repeat until none is left: merge ends within one grid step, drop
    /// duplicate walls, split a wall where a vertex sits on or next to it, and
    /// split walls that cross.
    fn normalize(&mut self) {
        for _ in 0..1000 {
            if !self.normalize_step() {
                return;
            }
        }
    }

    fn normalize_step(&mut self) -> bool {
        // Ends within one grid step (diagonal included) become one vertex.
        let verts: Vec<IP> = self.vertices().into_iter().collect();
        for (k, &v) in verts.iter().enumerate() {
            for &u in &verts[k + 1..] {
                if u.0 - v.0 > 1 {
                    break;
                }
                if (u.1 - v.1).abs() <= 1 {
                    for w in &mut self.walls {
                        if w.a == u {
                            w.a = v;
                        }
                        if w.b == u {
                            w.b = v;
                        }
                    }
                    self.walls.retain(|w| w.a != w.b);
                    return true;
                }
            }
        }
        // Duplicates.
        let mut seen: BTreeSet<(IP, IP)> = BTreeSet::new();
        for k in 0..self.walls.len() {
            let w = &self.walls[k];
            let key = if w.a <= w.b { (w.a, w.b) } else { (w.b, w.a) };
            if !seen.insert(key) {
                self.walls.remove(k);
                return true;
            }
        }
        // A vertex on, or within one grid step of, another wall splits it.
        for v in self.vertices() {
            for k in 0..self.walls.len() {
                let w = &self.walls[k];
                if w.a == v || w.b == v {
                    continue;
                }
                let len2 = dot_i(w.a, w.b, w.b);
                let s = dot_i(w.a, v, w.b);
                if s <= 0 || s >= len2 {
                    continue;
                }
                let off = orient_i(w.a, w.b, v).unsigned_abs() as f64 / (len2 as f64).sqrt();
                if off <= 1.0 {
                    self.split(k, v);
                    return true;
                }
            }
        }
        // Proper crossings.
        let n = self.walls.len();
        for i in 0..n {
            for j in i + 1..n {
                let (w, u) = (self.walls[i].clone(), self.walls[j].clone());
                let o1 = orient_i(w.a, w.b, u.a).signum();
                let o2 = orient_i(w.a, w.b, u.b).signum();
                let o3 = orient_i(u.a, u.b, w.a).signum();
                let o4 = orient_i(u.a, u.b, w.b).signum();
                if o1 * o2 >= 0 || o3 * o4 >= 0 {
                    continue;
                }
                let q = intersection(w.a, w.b, u.a, u.b);
                if q != w.a && q != w.b {
                    self.split(i, q);
                }
                if q != u.a && q != u.b {
                    self.split(j, q);
                }
                return true;
            }
        }
        false
    }

    fn sort(&mut self) {
        self.walls.sort_by_key(|w| w.id);
    }
}

impl Plan {
    pub fn new(join_tolerance: f64) -> Self {
        Plan {
            tol: (join_tolerance.max(0.0) * SCALE).round() as i64,
            st: State::default(),
            undo: Vec::new(),
            redo: Vec::new(),
        }
    }

    /// The distance within which ends join by themselves, metres.
    pub fn join_tolerance(&self) -> f64 {
        self.tol as f64 / SCALE
    }

    /// Add a wall; ends within the tolerance of an existing end or wall join by themselves.
    pub fn add_wall(&mut self, a: Pt, b: Pt, thickness: f64) -> AddResult {
        let before = self.st.clone();
        let t = (thickness * SCALE).round() as i64;
        match self.insert(to_grid(a), to_grid(b), t, None) {
            Some((id, joins)) => {
                self.commit(before);
                AddResult { id, joins }
            }
            None => AddResult {
                id: 0,
                joins: Vec::new(),
            },
        }
    }

    pub fn remove_wall(&mut self, id: u32) -> bool {
        let Some(i) = self.st.index(id) else {
            return false;
        };
        let before = self.st.clone();
        let w = self.st.walls.remove(i);
        self.st.merge_at(w.a);
        self.st.merge_at(w.b);
        self.st.sort();
        self.commit(before);
        true
    }

    /// Move one end of a wall (end 0 = a, 1 = b); joins update.
    ///
    /// Only this wall moves: it is detached from its old junctions (walls it
    /// had split heal back into one) and joins again wherever it lands.
    pub fn move_end(&mut self, id: u32, end: u8, to: Pt) -> Vec<JoinEvent> {
        let Some(i) = self.st.index(id) else {
            return Vec::new();
        };
        let before = self.st.clone();
        let w = self.st.walls.remove(i);
        self.st.merge_at(w.a);
        self.st.merge_at(w.b);
        let to = to_grid(to);
        let (a, b) = if end == 0 { (to, w.b) } else { (w.a, to) };
        match self.insert(a, b, w.t, Some(w.id)) {
            Some((_, joins)) => {
                self.commit(before);
                joins
            }
            None => {
                self.st = before;
                Vec::new()
            }
        }
    }

    pub fn walls(&self) -> Vec<WallSeg> {
        self.st
            .walls
            .iter()
            .map(|w| WallSeg {
                id: w.id,
                a: to_m(w.a),
                b: to_m(w.b),
                thickness: w.t as f64 / SCALE,
            })
            .collect()
    }

    /// Wall poché outlines with clean mitred joints, one closed polygon per region.
    ///
    /// Each face of the wall graph gives one boundary: outer boundaries come
    /// first (clockwise), then the boundaries of enclosed rooms
    /// (counter-clockwise). Fill them with the even-odd rule to draw the walls.
    pub fn outlines(&self) -> Vec<Vec<Pt>> {
        let g = Graph::build(&self.st.walls);
        let mut faces = g.faces();
        faces.sort_by_key(|f| (f.area2 > 0, f.key));
        faces.iter().map(|f| g.offset(&f.edges)).collect()
    }

    /// Rooms enclosed by walls (bounded faces of the wall graph).
    pub fn rooms(&self) -> Vec<DetectedRoom> {
        let g = Graph::build(&self.st.walls);
        let mut faces: Vec<Face> = g.faces().into_iter().filter(|f| f.area2 > 0).collect();
        faces.sort_by_key(|f| f.key);
        faces
            .iter()
            .map(|f| {
                let poly = g.offset(&f.edges);
                let area = signed_area(&poly);
                DetectedRoom { poly, area }
            })
            .filter(|r| r.area > 1e-6)
            .collect()
    }

    /// Merge collinear walls, close gaps within the tolerance, remove duplicates.
    pub fn heal(&mut self) -> Vec<HealAction> {
        let before = self.st.clone();
        let mut actions = Vec::new();

        // Duplicates: same two ends.
        let mut seen: BTreeSet<(IP, IP)> = BTreeSet::new();
        let mut dupes = Vec::new();
        for w in &self.st.walls {
            let key = if w.a <= w.b { (w.a, w.b) } else { (w.b, w.a) };
            if seen.insert(key) {
                continue;
            }
            dupes.push(w.id);
        }
        for id in dupes {
            if let Some(i) = self.st.index(id) {
                self.st.walls.remove(i);
                actions.push(HealAction::RemovedDuplicate { removed: id });
            }
        }

        // Gaps: a free end close to another end or to another wall.
        if self.tol > 0 {
            let mut guard = 0;
            while guard < 10_000 {
                guard += 1;
                let Some(action) = self.close_one_gap() else {
                    break;
                };
                actions.push(action);
            }
        }

        self.st.normalize();

        // Straight runs split for no reason.
        loop {
            let mut merged = false;
            for v in self.st.vertices() {
                if let Some((kept, removed)) = self.st.merge_at(v) {
                    actions.push(HealAction::MergedCollinear { kept, removed });
                    merged = true;
                    break;
                }
            }
            if !merged {
                break;
            }
        }

        self.st.sort();
        if actions.is_empty() {
            self.st = before;
        } else {
            self.commit(before);
        }
        actions
    }

    pub fn undo(&mut self) -> bool {
        match self.undo.pop() {
            Some(prev) => {
                let cur = std::mem::replace(&mut self.st, prev);
                self.redo.push(cur);
                true
            }
            None => false,
        }
    }

    pub fn redo(&mut self) -> bool {
        match self.redo.pop() {
            Some(next) => {
                let cur = std::mem::replace(&mut self.st, next);
                self.undo.push(cur);
                true
            }
            None => false,
        }
    }

    /// Order-independent hash of the model, for undo determinism checks.
    ///
    /// Depends only on the geometry (ends and thickness of every wall), not on
    /// wall ids or the order in which walls were drawn.
    pub fn hash(&self) -> u64 {
        let mut keys: Vec<(IP, IP, i64)> = self
            .st
            .walls
            .iter()
            .map(|w| {
                if w.a <= w.b {
                    (w.a, w.b, w.t)
                } else {
                    (w.b, w.a, w.t)
                }
            })
            .collect();
        keys.sort_unstable();
        let mut h: u64 = 0xcbf2_9ce4_8422_2325;
        let mut feed = |v: i64| {
            for byte in v.to_le_bytes() {
                h ^= byte as u64;
                h = h.wrapping_mul(0x0000_0100_0000_01b3);
            }
        };
        for (a, b, t) in keys {
            feed(a.0);
            feed(a.1);
            feed(b.0);
            feed(b.1);
            feed(t);
        }
        h
    }

    fn commit(&mut self, before: State) {
        self.st.sort();
        if self.st != before {
            self.undo.push(before);
            self.redo.clear();
        }
    }

    /// Snap one end of a wall being added. Returns where the end goes.
    fn snap_end(&mut self, p: IP, id: u32, events: &mut Vec<JoinEvent>) -> IP {
        // Exactly on an existing end.
        if self.st.degree(p) > 0 {
            let mut ws = self.st.walls_at(p);
            ws.push(id);
            events.push(event(JoinKind::L, p, ws));
            return p;
        }
        // Exactly on a wall.
        if let Some(i) =
            (0..self.st.walls.len()).find(|&i| on_open(p, self.st.walls[i].a, self.st.walls[i].b))
        {
            let wid = self.st.walls[i].id;
            let nid = self.st.split(i, p);
            events.push(event(JoinKind::T, p, vec![wid, nid, id]));
            return p;
        }
        if self.tol == 0 {
            return p;
        }
        // Near an existing end: ends take priority over wall faces.
        let tol = self.tol as f64;
        let mut best: Option<(f64, IP)> = None;
        for v in self.st.vertices() {
            let d = dist(p, v);
            if d <= tol && best.is_none_or(|(bd, _)| d < bd) {
                best = Some((d, v));
            }
        }
        if let Some((_, v)) = best {
            let mut ws = self.st.walls_at(v);
            ws.push(id);
            events.push(event(JoinKind::L, v, ws));
            return v;
        }
        // Near a wall.
        let mut best: Option<(f64, usize, IP)> = None;
        for (i, w) in self.st.walls.iter().enumerate() {
            if let Some((d, q)) = project(p, w.a, w.b) {
                if d <= tol && best.is_none_or(|(bd, _, _)| d < bd) {
                    best = Some((d, i, q));
                }
            }
        }
        if let Some((_, i, q)) = best {
            let wid = self.st.walls[i].id;
            let nid = self.st.split(i, q);
            events.push(event(JoinKind::T, q, vec![wid, nid, id]));
            return q;
        }
        p
    }

    /// Insert a wall, keeping the planar-graph invariant. None (and no change)
    /// if the wall collapses to a point.
    fn insert(
        &mut self,
        a: IP,
        b: IP,
        mut t: i64,
        keep: Option<u32>,
    ) -> Option<(u32, Vec<JoinEvent>)> {
        let saved = self.st.clone();
        let id = keep.unwrap_or_else(|| self.st.fresh());
        let mut events = Vec::new();

        // 1. Ends.
        let a = self.snap_end(a, id, &mut events);
        let b = if a == b {
            b
        } else {
            self.snap_end(b, id, &mut events)
        };
        if a == b {
            self.st = saved;
            return None;
        }
        let (mut a, mut b) = (a, b);

        // 2. Collinear walls that overlap, or touch at a free end, merge.
        let mut merged_ends: BTreeSet<IP> = BTreeSet::new();
        loop {
            let len = dot_i(a, b, b);
            let mut found = None;
            for (i, w) in self.st.walls.iter().enumerate() {
                if orient_i(a, b, w.a) != 0 || orient_i(a, b, w.b) != 0 {
                    continue;
                }
                let (pa, pb) = (dot_i(a, w.a, b), dot_i(a, w.b, b));
                let (lo, hi) = (pa.min(pb), pa.max(pb));
                let overlap = hi.min(len) - lo.max(0);
                if overlap > 0 {
                    let s = (lo.max(0) + hi.min(len)) as f64 / 2.0 / len as f64;
                    let mid = (
                        (a.0 as f64 + s * (b.0 - a.0) as f64).round() as i64,
                        (a.1 as f64 + s * (b.1 - a.1) as f64).round() as i64,
                    );
                    found = Some((i, mid));
                    break;
                }
                if overlap == 0 {
                    let touch = if hi == 0 {
                        a
                    } else if lo == len {
                        b
                    } else {
                        continue;
                    };
                    if self.st.degree(touch) == 1 {
                        found = Some((i, touch));
                        break;
                    }
                }
            }
            let Some((i, at)) = found else { break };
            let w = self.st.walls.remove(i);
            let pts = [a, b, w.a, w.b];
            let d = (b.0 - a.0, b.1 - a.1);
            let param =
                |p: &IP| (p.0 - a.0) as i128 * d.0 as i128 + (p.1 - a.1) as i128 * d.1 as i128;
            let lo = *pts.iter().min_by_key(|p| param(p)).unwrap();
            let hi = *pts.iter().max_by_key(|p| param(p)).unwrap();
            events.retain(|e| !(e.kind == JoinKind::L && e.at == to_m(at)));
            events.push(event(JoinKind::Merge, at, vec![w.id, id]));
            merged_ends.insert(w.a);
            merged_ends.insert(w.b);
            t = t.max(w.t);
            a = lo;
            b = hi;
        }

        // 3. Everything that touches the new wall between its ends.
        let mut cuts: Vec<IP> = Vec::new();
        for v in self.st.vertices() {
            if on_open(v, a, b) {
                cuts.push(v);
                if !merged_ends.contains(&v) {
                    let mut ws = self.st.walls_at(v);
                    ws.push(id);
                    events.push(event(JoinKind::T, v, ws));
                }
            }
        }
        let n = self.st.walls.len();
        for i in 0..n {
            let w = self.st.walls[i].clone();
            let o1 = orient_i(a, b, w.a).signum();
            let o2 = orient_i(a, b, w.b).signum();
            let o3 = orient_i(w.a, w.b, a).signum();
            let o4 = orient_i(w.a, w.b, b).signum();
            if o1 * o2 >= 0 || o3 * o4 >= 0 {
                continue;
            }
            let q = intersection(a, b, w.a, w.b);
            if q == w.a || q == w.b {
                cuts.push(q);
                continue;
            }
            let nid = self.st.split(i, q);
            cuts.push(q);
            events.push(event(JoinKind::X, q, vec![w.id, nid, id]));
        }
        if self.tol > 0 {
            let tol = self.tol as f64;
            for v in self.st.vertices() {
                if v == a || v == b || self.st.degree(v) != 1 || on_open(v, a, b) {
                    continue;
                }
                let Some((d, q)) = project(v, a, b) else {
                    continue;
                };
                if d > tol {
                    continue;
                }
                let i = self
                    .st
                    .walls
                    .iter()
                    .position(|w| w.a == v || w.b == v)
                    .unwrap();
                let w = &self.st.walls[i];
                let other = if w.a == v { w.b } else { w.a };
                // A short wall lying alongside is left alone rather than folded onto it.
                let len = dist(a, b);
                let side = orient_i(a, b, other).unsigned_abs() as f64 / len;
                if other == q || side <= tol || !self.st.clear_path(&[i], other, q) {
                    continue;
                }
                let w = &mut self.st.walls[i];
                if w.a == v {
                    w.a = q;
                } else {
                    w.b = q;
                }
                let wid = w.id;
                cuts.push(q);
                events.push(event(JoinKind::T, q, vec![wid, id]));
            }
        }

        // 4. Lay the new wall down in pieces between the cuts.
        cuts.retain(|&c| c != a && c != b);
        cuts.sort_by_key(|c| dot_i(a, *c, b));
        cuts.dedup();
        let mut start = a;
        let mut first = true;
        for end in cuts.into_iter().chain(std::iter::once(b)) {
            let pid = if first { id } else { self.st.fresh() };
            first = false;
            self.st.walls.push(W {
                id: pid,
                a: start,
                b: end,
                t,
            });
            start = end;
        }
        self.st.normalize();
        self.st.sort();
        Some((id, events))
    }

    /// The wall whose free end is `p`, if `p` is a free end.
    fn free_wall_at(&self, p: IP) -> Option<usize> {
        if self.st.degree(p) != 1 {
            return None;
        }
        self.st.walls.iter().position(|w| w.a == p || w.b == p)
    }

    /// Close the first gap found (deterministic order). None if there is none.
    fn close_one_gap(&mut self) -> Option<HealAction> {
        let tol = self.tol as f64;
        let verts = self.st.vertices();
        for v in verts.iter().copied() {
            if self.st.degree(v) != 1 {
                continue;
            }
            let i = self.st.walls.iter().position(|w| w.a == v || w.b == v)?;
            let own = self.st.walls[i].clone();
            let other_end = if own.a == v { own.b } else { own.a };
            // Nearest other end.
            let mut best: Option<(f64, IP)> = None;
            for u in verts.iter().copied() {
                if u == v || u == other_end {
                    continue;
                }
                let d = dist(v, u);
                if d <= tol && best.is_none_or(|(bd, _)| d < bd) {
                    best = Some((d, u));
                }
            }
            if let Some((d, u)) = best {
                // Two free ends: move the one that stays in line with its wall.
                let (mover, from, to) = match self.free_wall_at(u) {
                    Some(j) if off_line(&self.st.walls[j], u, v) < off_line(&own, v, u) => {
                        (j, u, v)
                    }
                    _ => (i, v, u),
                };
                let w = &self.st.walls[mover];
                let fixed = if w.a == from { w.b } else { w.a };
                if !self.st.clear_path(&[mover], fixed, to) {
                    continue;
                }
                let w = &mut self.st.walls[mover];
                if w.a == from {
                    w.a = to;
                } else {
                    w.b = to;
                }
                return Some(HealAction::ClosedGap {
                    at: to_m(to),
                    gap: d / SCALE,
                });
            }
            // Nearest other wall.
            let mut best: Option<(f64, usize, IP)> = None;
            for (j, w) in self.st.walls.iter().enumerate() {
                if j == i || w.a == other_end || w.b == other_end {
                    continue;
                }
                if let Some((d, q)) = project(v, w.a, w.b) {
                    if d <= tol && q != other_end && best.is_none_or(|(bd, _, _)| d < bd) {
                        best = Some((d, j, q));
                    }
                }
            }
            if let Some((d, j, q)) = best {
                if !self.st.clear_path(&[i, j], other_end, q) {
                    continue;
                }
                self.st.split(j, q);
                let w = &mut self.st.walls[i];
                if w.a == v {
                    w.a = q;
                } else {
                    w.b = q;
                }
                return Some(HealAction::ClosedGap {
                    at: to_m(q),
                    gap: d / SCALE,
                });
            }
        }
        None
    }
}

/// Crossing point of lines `a-b` and `c-d`, rounded to the grid.
fn intersection(a: IP, b: IP, c: IP, d: IP) -> IP {
    let r = (b.0 - a.0) as f64 * (d.1 - c.1) as f64 - (b.1 - a.1) as f64 * (d.0 - c.0) as f64;
    let s = ((c.0 - a.0) as f64 * (d.1 - c.1) as f64 - (c.1 - a.1) as f64 * (d.0 - c.0) as f64) / r;
    (
        (a.0 as f64 + s * (b.0 - a.0) as f64).round() as i64,
        (a.1 as f64 + s * (b.1 - a.1) as f64).round() as i64,
    )
}

/// How far moving the end `from` of wall `w` to `to` would push it off its own line.
fn off_line(w: &W, from: IP, to: IP) -> f64 {
    let other = if w.a == from { w.b } else { w.a };
    let len = dist(other, from);
    if len == 0.0 {
        return f64::INFINITY;
    }
    orient_i(other, from, to).unsigned_abs() as f64 / len
}

/// Shoelace in metres (positive when counter-clockwise).
fn signed_area(poly: &[Pt]) -> f64 {
    let n = poly.len();
    let mut s = 0.0;
    for i in 0..n {
        let (x0, y0) = poly[i];
        let (x1, y1) = poly[(i + 1) % n];
        s += x0 * y1 - x1 * y0;
    }
    s / 2.0
}

struct Face {
    edges: Vec<usize>,
    /// Twice the signed area of the centreline cycle, grid units².
    area2: i128,
    /// Lowest (y, x) vertex, for a stable order.
    key: (i64, i64),
}

/// Half-edge view of the walls: half-edge `2i` runs a->b of wall `i`, `2i+1` back.
struct Graph<'a> {
    walls: &'a [W],
    /// Outgoing half-edges of each vertex, counter-clockwise by direction.
    out: BTreeMap<IP, Vec<usize>>,
    pos: Vec<usize>,
}

impl<'a> Graph<'a> {
    fn build(walls: &'a [W]) -> Self {
        let mut out: BTreeMap<IP, Vec<usize>> = BTreeMap::new();
        for (i, w) in walls.iter().enumerate() {
            out.entry(w.a).or_default().push(2 * i);
            out.entry(w.b).or_default().push(2 * i + 1);
        }
        let mut g = Graph {
            walls,
            out,
            pos: vec![0; walls.len() * 2],
        };
        let dirs: Vec<(i64, i64)> = (0..walls.len() * 2)
            .map(|h| {
                let (f, t) = g.ends(h);
                (t.0 - f.0, t.1 - f.1)
            })
            .collect();
        for list in g.out.values_mut() {
            list.sort_by(|&h1, &h2| {
                let (d1, d2) = (dirs[h1], dirs[h2]);
                let half = |d: (i64, i64)| !(d.1 > 0 || (d.1 == 0 && d.0 > 0));
                half(d1).cmp(&half(d2)).then_with(|| {
                    let c = d1.0 as i128 * d2.1 as i128 - d1.1 as i128 * d2.0 as i128;
                    0.cmp(&c)
                })
            });
        }
        for list in g.out.values() {
            for (k, &h) in list.iter().enumerate() {
                g.pos[h] = k;
            }
        }
        g
    }

    fn ends(&self, h: usize) -> (IP, IP) {
        let w = &self.walls[h / 2];
        if h.is_multiple_of(2) {
            (w.a, w.b)
        } else {
            (w.b, w.a)
        }
    }

    /// Next half-edge around the face on the left of `h`.
    fn next(&self, h: usize) -> usize {
        let (_, v) = self.ends(h);
        let list = &self.out[&v];
        let twin = h ^ 1;
        let i = self.pos[twin];
        list[(i + list.len() - 1) % list.len()]
    }

    fn faces(&self) -> Vec<Face> {
        let n = self.walls.len() * 2;
        let mut seen = vec![false; n];
        let mut faces = Vec::new();
        for start in 0..n {
            if seen[start] {
                continue;
            }
            let mut edges = Vec::new();
            let mut h = start;
            loop {
                seen[h] = true;
                edges.push(h);
                h = self.next(h);
                if h == start {
                    break;
                }
            }
            let mut area2: i128 = 0;
            let mut key = (i64::MAX, i64::MAX);
            for &e in &edges {
                let (p, q) = self.ends(e);
                area2 += p.0 as i128 * q.1 as i128 - q.0 as i128 * p.1 as i128;
                key = key.min((p.1, p.0));
            }
            faces.push(Face { edges, area2, key });
        }
        faces
    }

    /// Offset a face's cycle to the left of each half-edge by half the wall
    /// thickness, mitring corners, capping free ends.
    fn offset(&self, edges: &[usize]) -> Vec<Pt> {
        let m = edges.len();
        let info: Vec<(Pt, Pt, Pt, f64)> = edges
            .iter()
            .map(|&h| {
                let (p, q) = self.ends(h);
                let (p, q) = (to_m(p), to_m(q));
                let (dx, dy) = (q.0 - p.0, q.1 - p.1);
                let len = dx.hypot(dy);
                let u = (dx / len, dy / len);
                let n = (-u.1, u.0);
                let half = self.walls[h / 2].t as f64 / SCALE / 2.0;
                (q, u, n, half)
            })
            .collect();
        let mut out = Vec::with_capacity(m * 2);
        for k in 0..m {
            let (v, u1, n1, h1) = info[k];
            let (_, u2, n2, h2) = info[(k + 1) % m];
            let p1 = (v.0 + n1.0 * h1, v.1 + n1.1 * h1);
            let p2 = (v.0 + n2.0 * h2, v.1 + n2.1 * h2);
            if edges[(k + 1) % m] == edges[k] ^ 1 {
                // Free end: square cap.
                out.push(p1);
                out.push(p2);
                continue;
            }
            let cross = u1.0 * u2.1 - u1.1 * u2.0;
            let dot = u1.0 * u2.0 + u1.1 * u2.1;
            if cross.abs() < 1e-12 {
                if dot > 0.0 && (h1 - h2).abs() < 1e-12 {
                    continue;
                }
                out.push(p1);
                out.push(p2);
                continue;
            }
            let s = ((p2.0 - p1.0) * u2.1 - (p2.1 - p1.1) * u2.0) / cross;
            let x = (p1.0 + s * u1.0, p1.1 + s * u1.1);
            if (x.0 - v.0).hypot(x.1 - v.1) > 4.0 * h1.max(h2) {
                out.push(p1);
                out.push(p2);
            } else {
                out.push(x);
            }
        }
        out
    }
}

/// Build a plan from a sample floor (rectangular wall bodies become centrelines).
///
/// Each wall body is turned into its centreline. An end that stops on the
/// face of a crossing wall, or runs past its centreline (the outer corners),
/// is set on that wall's centreline, so the walls join exactly.
pub fn plan_from_floor(floor: &Floor) -> Plan {
    const EPS: f64 = 1e-6;
    struct C {
        horizontal: bool,
        rect: (f64, f64, f64, f64),
        thick: f64,
        a: Pt,
        b: Pt,
    }
    let cs: Vec<C> = floor
        .walls
        .iter()
        .map(|w| {
            let (x0, y0, x1, y1) = w.rect;
            if x1 - x0 >= y1 - y0 {
                let y = (y0 + y1) / 2.0;
                C {
                    horizontal: true,
                    rect: w.rect,
                    thick: y1 - y0,
                    a: (x0, y),
                    b: (x1, y),
                }
            } else {
                let x = (x0 + x1) / 2.0;
                C {
                    horizontal: false,
                    rect: w.rect,
                    thick: x1 - x0,
                    a: (x, y0),
                    b: (x, y1),
                }
            }
        })
        .collect();
    let snap = |c: &C, p: Pt| -> Pt {
        for o in &cs {
            if o.horizontal == c.horizontal {
                continue;
            }
            let (ox0, oy0, ox1, oy1) = o.rect;
            if c.horizontal {
                if p.0 >= ox0 - EPS
                    && p.0 <= ox1 + EPS
                    && p.1 >= oy0 - c.thick - EPS
                    && p.1 <= oy1 + c.thick + EPS
                {
                    return ((ox0 + ox1) / 2.0, p.1);
                }
            } else if p.1 >= oy0 - EPS
                && p.1 <= oy1 + EPS
                && p.0 >= ox0 - c.thick - EPS
                && p.0 <= ox1 + c.thick + EPS
            {
                return (p.0, (oy0 + oy1) / 2.0);
            }
        }
        p
    };
    let mut plan = Plan::new(0.0);
    for c in &cs {
        let (a, b) = (snap(c, c.a), snap(c, c.b));
        plan.add_wall(a, b, c.thick);
    }
    plan.tol = (crate::JOIN_TOLERANCE * SCALE).round() as i64;
    plan.undo.clear();
    plan.redo.clear();
    plan
}

#[cfg(test)]
mod tests {
    use super::*;
    use sth_model::{first_floor, ground_floor, polygon_area};

    const T: f64 = 0.2;

    fn close(a: f64, b: f64, eps: f64) -> bool {
        (a - b).abs() <= eps
    }

    fn inside(p: Pt, poly: &[Pt]) -> bool {
        let mut c = false;
        let n = poly.len();
        for i in 0..n {
            let (a, b) = (poly[i], poly[(i + 1) % n]);
            if (a.1 > p.1) != (b.1 > p.1) && p.0 < a.0 + (p.1 - a.1) * (b.0 - a.0) / (b.1 - a.1) {
                c = !c;
            }
        }
        c
    }

    fn boxed(p: &mut Plan) {
        p.add_wall((0.0, 0.0), (4.0, 0.0), T);
        p.add_wall((4.0, 0.0), (4.0, 3.0), T);
        p.add_wall((4.0, 3.0), (0.0, 3.0), T);
        p.add_wall((0.0, 3.0), (0.0, 0.0), T);
    }

    /// No two walls cross or overlap except at shared ends.
    fn assert_planar(p: &Plan) {
        let ws = &p.st.walls;
        for i in 0..ws.len() {
            assert_ne!(ws[i].a, ws[i].b, "zero-length wall {}", ws[i].id);
            for j in i + 1..ws.len() {
                let (w, v) = (&ws[i], &ws[j]);
                let o1 = orient_i(w.a, w.b, v.a).signum();
                let o2 = orient_i(w.a, w.b, v.b).signum();
                let o3 = orient_i(v.a, v.b, w.a).signum();
                let o4 = orient_i(v.a, v.b, w.b).signum();
                assert!(
                    !(o1 * o2 < 0 && o3 * o4 < 0),
                    "walls {} and {} cross",
                    w.id,
                    v.id
                );
                assert!(!on_open(v.a, w.a, w.b), "end of {} inside {}", v.id, w.id);
                assert!(!on_open(v.b, w.a, w.b), "end of {} inside {}", v.id, w.id);
                assert!(!on_open(w.a, v.a, v.b), "end of {} inside {}", w.id, v.id);
                assert!(!on_open(w.b, v.a, v.b), "end of {} inside {}", w.id, v.id);
            }
        }
    }

    #[test]
    fn box_makes_one_room_net_of_walls() {
        let mut p = Plan::new(0.15);
        boxed(&mut p);
        let rooms = p.rooms();
        assert_eq!(rooms.len(), 1);
        assert!(close(rooms[0].area, 3.8 * 2.8, 1e-9), "{}", rooms[0].area);
        assert_eq!(rooms[0].poly.len(), 4);
        // Outline: exterior boundary 4.2 x 3.2, then the room.
        let o = p.outlines();
        assert_eq!(o.len(), 2);
        assert!(close(signed_area(&o[0]), -(4.2 * 3.2), 1e-9));
        assert!(close(signed_area(&o[1]), 3.8 * 2.8, 1e-9));
    }

    #[test]
    fn near_corner_joins_as_l() {
        let mut p = Plan::new(0.15);
        p.add_wall((0.0, 0.0), (4.0, 0.0), T);
        let r = p.add_wall((4.08, 0.06), (4.0, 3.0), T);
        assert_eq!(r.joins.len(), 1);
        assert_eq!(r.joins[0].kind, JoinKind::L);
        assert_eq!(r.joins[0].at, (4.0, 0.0));
        let w = p.walls().into_iter().find(|w| w.id == r.id).unwrap();
        assert_eq!(w.a, (4.0, 0.0));
    }

    #[test]
    fn end_too_far_does_not_join() {
        let mut p = Plan::new(0.15);
        p.add_wall((0.0, 0.0), (4.0, 0.0), T);
        let r = p.add_wall((4.2, 0.0), (4.2, 3.0), T);
        assert!(r.joins.is_empty());
        assert_eq!(p.walls().len(), 2);
    }

    #[test]
    fn end_on_wall_makes_t_and_splits() {
        let mut p = Plan::new(0.15);
        p.add_wall((0.0, 0.0), (4.0, 0.0), T);
        let r = p.add_wall((2.0, 0.1), (2.0, 3.0), T);
        assert_eq!(r.joins.len(), 1);
        assert_eq!(r.joins[0].kind, JoinKind::T);
        assert_eq!(r.joins[0].at, (2.0, 0.0));
        assert_eq!(p.walls().len(), 3);
        assert_planar(&p);
    }

    #[test]
    fn crossing_walls_split_both() {
        let mut p = Plan::new(0.15);
        p.add_wall((0.0, 0.0), (4.0, 0.0), T);
        let r = p.add_wall((2.0, -2.0), (2.0, 2.0), T);
        assert_eq!(r.joins.len(), 1);
        assert_eq!(r.joins[0].kind, JoinKind::X);
        assert_eq!(r.joins[0].at, (2.0, 0.0));
        assert_eq!(p.walls().len(), 4);
        assert_planar(&p);
    }

    #[test]
    fn collinear_walls_merge() {
        let mut p = Plan::new(0.15);
        p.add_wall((0.0, 0.0), (2.0, 0.0), T);
        let r = p.add_wall((2.0, 0.0), (5.0, 0.0), T);
        assert!(r.joins.iter().any(|j| j.kind == JoinKind::Merge));
        let ws = p.walls();
        assert_eq!(ws.len(), 1);
        assert_eq!((ws[0].a, ws[0].b), ((0.0, 0.0), (5.0, 0.0)));
        // Overlapping, drawn backwards.
        p.add_wall((6.0, 0.0), (1.0, 0.0), T);
        let ws = p.walls();
        assert_eq!(ws.len(), 1);
        let xs = [ws[0].a.0, ws[0].b.0];
        assert!(xs.contains(&0.0) && xs.contains(&6.0));
    }

    #[test]
    fn removing_a_t_wall_heals_the_split() {
        let mut p = Plan::new(0.15);
        p.add_wall((0.0, 0.0), (4.0, 0.0), T);
        let r = p.add_wall((2.0, 0.0), (2.0, 3.0), T);
        assert_eq!(p.walls().len(), 3);
        assert!(p.remove_wall(r.id));
        assert_eq!(p.walls().len(), 1);
        assert!(!p.remove_wall(999));
    }

    #[test]
    fn partition_wall_splits_room() {
        let mut p = Plan::new(0.15);
        boxed(&mut p);
        p.add_wall((1.5, 0.05), (1.5, 2.9), 0.1);
        let mut areas: Vec<f64> = p.rooms().iter().map(|r| r.area).collect();
        areas.sort_by(f64::total_cmp);
        assert_eq!(areas.len(), 2);
        // Left: x 0.1..1.45, right: x 1.55..3.9; y 0.1..2.9.
        assert!(close(areas[0], 1.35 * 2.8, 1e-9), "{areas:?}");
        assert!(close(areas[1], 2.35 * 2.8, 1e-9), "{areas:?}");
    }

    #[test]
    fn free_wall_inside_room_is_subtracted() {
        let mut p = Plan::new(0.15);
        boxed(&mut p);
        // A stub from the bottom wall, 1 m long, 0.1 thick.
        p.add_wall((2.0, 0.0), (2.0, 1.0), 0.1);
        let rooms = p.rooms();
        assert_eq!(rooms.len(), 1);
        let stub = 0.1 * (1.0 - 0.1);
        assert!(
            close(rooms[0].area, 3.8 * 2.8 - stub, 1e-9),
            "{}",
            rooms[0].area
        );
    }

    #[test]
    fn move_end_rejoins() {
        let mut p = Plan::new(0.15);
        boxed(&mut p);
        let r = p.add_wall((2.0, 0.0), (2.0, 1.5), T);
        assert_eq!(p.rooms().len(), 1);
        let joins = p.move_end(r.id, 1, (2.05, 2.95));
        assert!(joins
            .iter()
            .any(|j| j.kind == JoinKind::T && j.at == (2.05, 3.0)));
        assert_eq!(p.rooms().len(), 2);
        assert_planar(&p);
    }

    #[test]
    fn heal_closes_gaps_and_merges() {
        let mut p = Plan::new(0.0);
        p.add_wall((0.0, 0.0), (4.0, 0.0), T);
        p.add_wall((4.0, 0.1), (4.0, 3.0), T);
        p.add_wall((4.0, 3.0), (0.0, 3.0), T);
        p.add_wall((0.0, 3.0), (0.0, 0.08), T);
        assert_eq!(p.rooms().len(), 0);
        p.tol = 1500;
        let actions = p.heal();
        let gaps = actions
            .iter()
            .filter(|a| matches!(a, HealAction::ClosedGap { .. }))
            .count();
        assert_eq!(gaps, 2, "{actions:?}");
        let rooms = p.rooms();
        assert_eq!(rooms.len(), 1);
        // The short walls were extended; nothing was bent.
        assert!(close(rooms[0].area, 3.8 * 2.8, 1e-9), "{}", rooms[0].area);
        assert!(p.heal().is_empty());
    }

    #[test]
    fn heal_removes_duplicates_and_needless_splits() {
        let mut p = Plan::new(0.15);
        p.st.walls = vec![
            W {
                id: 1,
                a: (0, 0),
                b: (10_000, 0),
                t: 2000,
            },
            W {
                id: 2,
                a: (10_000, 0),
                b: (20_000, 0),
                t: 2000,
            },
            W {
                id: 3,
                a: (10_000, 0),
                b: (0, 0),
                t: 2000,
            },
        ];
        p.st.next_id = 4;
        let actions = p.heal();
        assert!(actions.contains(&HealAction::RemovedDuplicate { removed: 3 }));
        assert!(actions.contains(&HealAction::MergedCollinear {
            kept: 1,
            removed: 2
        }));
        assert_eq!(p.walls().len(), 1);
    }

    #[test]
    fn undo_redo_restore_exact_states() {
        let mut p = Plan::new(0.15);
        let h0 = p.hash();
        boxed(&mut p);
        let h1 = p.hash();
        let r = p.add_wall((2.0, 0.0), (2.0, 3.0), T);
        let h2 = p.hash();
        p.move_end(r.id, 0, (1.0, 0.0));
        let h3 = p.hash();
        assert_ne!(h2, h3);
        assert!(p.undo());
        assert_eq!(p.hash(), h2);
        assert!(p.undo());
        assert_eq!(p.hash(), h1);
        assert!(p.redo());
        assert!(p.redo());
        assert_eq!(p.hash(), h3);
        assert!(!p.redo());
        while p.undo() {}
        assert_eq!(p.hash(), h0);
        // A new edit clears the redo stack.
        p.add_wall((0.0, 0.0), (1.0, 0.0), T);
        assert!(!p.redo());
    }

    #[test]
    fn rejected_wall_changes_nothing() {
        let mut p = Plan::new(0.15);
        p.add_wall((0.0, 0.0), (4.0, 0.0), T);
        let h = p.hash();
        let r = p.add_wall((4.0, 0.0), (4.05, 0.05), T);
        assert_eq!(r.id, 0);
        assert_eq!(p.hash(), h);
        assert!(p.undo());
        assert!(p.walls().is_empty());
    }

    /// Small deterministic generator so the test needs no outside crates.
    struct Lcg(u64);
    impl Lcg {
        fn next(&mut self) -> u64 {
            self.0 = self
                .0
                .wrapping_mul(6364136223846793005)
                .wrapping_add(1442695040888963407);
            self.0 >> 33
        }
        fn grid(&mut self, n: u64) -> f64 {
            (self.next() % n) as f64 * 0.5
        }
    }

    #[test]
    fn random_edits_keep_the_graph_planar_and_undo_exact() {
        for seed in 1..=60u64 {
            let mut rng = Lcg(seed);
            let mut p = Plan::new(0.15);
            let mut hashes = vec![p.hash()];
            for _ in 0..30 {
                let op = rng.next() % 10;
                let ids: Vec<u32> = p.walls().iter().map(|w| w.id).collect();
                if op < 7 || ids.is_empty() {
                    let a = (rng.grid(16), rng.grid(16));
                    let b = if rng.next().is_multiple_of(2) {
                        (rng.grid(16), a.1)
                    } else {
                        (a.0, rng.grid(16))
                    };
                    p.add_wall(a, b, 0.2);
                } else if op < 9 {
                    let id = ids[(rng.next() as usize) % ids.len()];
                    p.move_end(id, (rng.next() % 2) as u8, (rng.grid(16), rng.grid(16)));
                } else if rng.next().is_multiple_of(2) {
                    let id = ids[(rng.next() as usize) % ids.len()];
                    p.remove_wall(id);
                } else {
                    p.heal();
                }
                assert_planar(&p);
                let _ = p.rooms();
                let _ = p.outlines();
                if p.undo.len() == hashes.len() {
                    hashes.push(p.hash());
                }
                assert_eq!(p.undo.len() + 1, hashes.len());
            }
            for want in hashes.iter().rev().skip(1) {
                assert!(p.undo(), "seed {seed}");
                assert_eq!(p.hash(), *want, "seed {seed}");
            }
        }
    }

    #[test]
    fn hash_ignores_drawing_order() {
        let mut p = Plan::new(0.15);
        boxed(&mut p);
        let mut q = Plan::new(0.15);
        q.add_wall((0.0, 0.0), (0.0, 3.0), T);
        q.add_wall((0.0, 3.0), (4.0, 3.0), T);
        q.add_wall((4.0, 0.0), (0.0, 0.0), T);
        q.add_wall((4.0, 3.0), (4.0, 0.0), T);
        assert_eq!(p.hash(), q.hash());
    }

    fn check_floor(floor: &Floor, want_rooms: usize) {
        let p = plan_from_floor(floor);
        assert_planar(&p);
        let rooms = p.rooms();
        assert_eq!(rooms.len(), want_rooms, "{}", floor.name);

        // Outer outline is the footprint.
        let o = p.outlines();
        assert_eq!(o.len(), want_rooms + 1);
        assert!(close(signed_area(&o[0]), -(10.2 * 8.4), 1e-6));

        // Rooms + wall bodies = footprint (wall bodies do not overlap).
        let walls: f64 = floor
            .walls
            .iter()
            .map(|w| (w.rect.2 - w.rect.0) * (w.rect.3 - w.rect.1))
            .sum();
        let net: f64 = rooms.iter().map(|r| r.area).sum();
        assert!(
            close(net + walls, 10.2 * 8.4, 1e-6),
            "{} {net} {walls}",
            floor.name
        );

        // Every detected room holds named rooms of the same total area.
        for r in &rooms {
            let named: f64 = floor
                .rooms
                .iter()
                .filter(|n| {
                    let k = n.poly.len() as f64;
                    let c = n
                        .poly
                        .iter()
                        .fold((0.0, 0.0), |s, q| (s.0 + q.0 / k, s.1 + q.1 / k));
                    inside(c, &r.poly)
                })
                .map(|n| polygon_area(n.poly))
                .sum();
            assert!(
                close(named, r.area, 0.01),
                "{}: {named} vs {}",
                floor.name,
                r.area
            );
        }
    }

    #[test]
    fn sample_ground_floor_rooms() {
        // Hall and stair share one walled space, so 8 named rooms give 7 faces.
        check_floor(&ground_floor(), 7);
    }

    #[test]
    fn sample_first_floor_rooms() {
        // Landing and stair void share one walled space.
        check_floor(&first_floor(), 10);
    }

    #[test]
    fn sample_floor_hash_is_order_independent() {
        let f = ground_floor();
        let p = plan_from_floor(&f);
        let mut walls = f.walls.to_vec();
        walls.reverse();
        let r = Floor {
            walls: Box::leak(walls.into_boxed_slice()),
            ..f
        };
        let q = plan_from_floor(&r);
        assert_eq!(p.hash(), q.hash());
        assert!(
            !p.clone().undo(),
            "building a floor is not an undoable edit"
        );
    }
}
