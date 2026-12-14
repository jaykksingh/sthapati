//! Sthapati design kernel: exact predicates, the wall network with automatic
//! joining and healing, room detection, and undo/redo.
//!
//! Coordinates are metres in the API. Internally every point is snapped to a
//! 0.1 mm integer grid so that orientation and intersection tests are exact.

use sth_model::Pt;

mod plan;
pub mod predicates;

pub use plan::{
    plan_from_floor, AddResult, DetectedRoom, HealAction, JoinEvent, JoinKind, Plan, WallSeg,
};

/// Default distance within which wall ends join by themselves (150 mm).
pub const JOIN_TOLERANCE: f64 = 0.150;

/// Sign of a predicate result.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Sign {
    Negative,
    Zero,
    Positive,
}

#[doc(hidden)]
pub fn _pt(p: Pt) -> Pt {
    p
}
