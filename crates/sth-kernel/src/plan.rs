//! The wall network: centreline segments with thickness, kept as a planar graph.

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

/// A floor plan's wall network.
#[derive(Debug, Clone, Default)]
pub struct Plan {
    _private: (),
}

impl Plan {
    pub fn new(join_tolerance: f64) -> Self {
        let _ = join_tolerance;
        todo!()
    }
    /// Add a wall; ends within the tolerance of an existing end or wall join by themselves.
    pub fn add_wall(&mut self, a: Pt, b: Pt, thickness: f64) -> AddResult {
        let _ = (a, b, thickness);
        todo!()
    }
    pub fn remove_wall(&mut self, id: u32) -> bool {
        let _ = id;
        todo!()
    }
    /// Move one end of a wall (end 0 = a, 1 = b); joins update.
    pub fn move_end(&mut self, id: u32, end: u8, to: Pt) -> Vec<JoinEvent> {
        let _ = (id, end, to);
        todo!()
    }
    pub fn walls(&self) -> Vec<WallSeg> {
        todo!()
    }
    /// Wall poché outlines with clean mitred joints, one closed polygon per region.
    pub fn outlines(&self) -> Vec<Vec<Pt>> {
        todo!()
    }
    /// Rooms enclosed by walls (bounded faces of the wall graph).
    pub fn rooms(&self) -> Vec<DetectedRoom> {
        todo!()
    }
    /// Merge collinear walls, close gaps within the tolerance, remove duplicates.
    pub fn heal(&mut self) -> Vec<HealAction> {
        todo!()
    }
    pub fn undo(&mut self) -> bool {
        todo!()
    }
    pub fn redo(&mut self) -> bool {
        todo!()
    }
    /// Order-independent hash of the model, for undo determinism checks.
    pub fn hash(&self) -> u64 {
        todo!()
    }
}

/// Build a plan from a sample floor (rectangular wall bodies become centrelines).
pub fn plan_from_floor(floor: &Floor) -> Plan {
    let _ = floor;
    todo!()
}
