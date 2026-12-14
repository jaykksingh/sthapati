//! Exact geometric predicates on the 0.1 mm grid.

use crate::Sign;
use sth_model::Pt;

/// Orientation of `c` relative to the directed line `a -> b`:
/// Positive for a left turn (counter-clockwise), Negative for right, Zero if collinear.
pub fn orient2d(a: Pt, b: Pt, c: Pt) -> Sign {
    let _ = (a, b, c);
    todo!("exact orientation")
}

/// Whether `d` lies inside (Positive), on (Zero) or outside (Negative) the
/// circle through the counter-clockwise triangle `a, b, c`.
pub fn incircle(a: Pt, b: Pt, c: Pt, d: Pt) -> Sign {
    let _ = (a, b, c, d);
    todo!("exact in-circle")
}

/// Exact intersection test for closed segments `p1-p2` and `q1-q2`.
pub fn segments_intersect(p1: Pt, p2: Pt, q1: Pt, q2: Pt) -> bool {
    let _ = (p1, p2, q1, q2);
    todo!("exact segment intersection")
}
