//! Exact geometric predicates on the 0.1 mm grid.
//!
//! Points given in metres are snapped to integer multiples of 0.1 mm. On that
//! grid the determinants below are evaluated in 128-bit integers, so the sign
//! is always exact (no floating-point round-off) for coordinates within
//! ±100 km of the origin.

use crate::Sign;
use sth_model::Pt;

/// Integer point on the 0.1 mm grid.
pub(crate) type IP = (i64, i64);

/// Grid steps per metre.
pub(crate) const SCALE: f64 = 10_000.0;

/// Snap a point in metres to the grid.
pub(crate) fn to_grid(p: Pt) -> IP {
    ((p.0 * SCALE).round() as i64, (p.1 * SCALE).round() as i64)
}

/// Grid point back to metres.
pub(crate) fn to_m(p: IP) -> Pt {
    (p.0 as f64 / SCALE, p.1 as f64 / SCALE)
}

/// Twice the signed area of triangle `a, b, c` (positive when counter-clockwise).
pub(crate) fn orient_i(a: IP, b: IP, c: IP) -> i128 {
    let (ax, ay) = (a.0 as i128, a.1 as i128);
    let (bx, by) = (b.0 as i128, b.1 as i128);
    let (cx, cy) = (c.0 as i128, c.1 as i128);
    (bx - ax) * (cy - ay) - (by - ay) * (cx - ax)
}

/// Dot product of `p - o` and `q - o`.
pub(crate) fn dot_i(o: IP, p: IP, q: IP) -> i128 {
    let (px, py) = ((p.0 - o.0) as i128, (p.1 - o.1) as i128);
    let (qx, qy) = ((q.0 - o.0) as i128, (q.1 - o.1) as i128);
    px * qx + py * qy
}

/// Whether `p` lies on the closed segment `a-b`.
pub(crate) fn on_closed(p: IP, a: IP, b: IP) -> bool {
    orient_i(a, b, p) == 0
        && p.0 >= a.0.min(b.0)
        && p.0 <= a.0.max(b.0)
        && p.1 >= a.1.min(b.1)
        && p.1 <= a.1.max(b.1)
}

/// Whether `p` lies on the segment `a-b` but is not one of its ends.
pub(crate) fn on_open(p: IP, a: IP, b: IP) -> bool {
    p != a && p != b && on_closed(p, a, b)
}

fn sign(v: i128) -> Sign {
    match v.cmp(&0) {
        std::cmp::Ordering::Less => Sign::Negative,
        std::cmp::Ordering::Equal => Sign::Zero,
        std::cmp::Ordering::Greater => Sign::Positive,
    }
}

/// Orientation of `c` relative to the directed line `a -> b`:
/// Positive for a left turn (counter-clockwise), Negative for right, Zero if collinear.
pub fn orient2d(a: Pt, b: Pt, c: Pt) -> Sign {
    sign(orient_i(to_grid(a), to_grid(b), to_grid(c)))
}

/// Whether `d` lies inside (Positive), on (Zero) or outside (Negative) the
/// circle through the counter-clockwise triangle `a, b, c`.
pub fn incircle(a: Pt, b: Pt, c: Pt, d: Pt) -> Sign {
    let (a, b, c, d) = (to_grid(a), to_grid(b), to_grid(c), to_grid(d));
    let row = |p: IP| {
        let x = (p.0 - d.0) as i128;
        let y = (p.1 - d.1) as i128;
        (x, y, x * x + y * y)
    };
    let (ax, ay, al) = row(a);
    let (bx, by, bl) = row(b);
    let (cx, cy, cl) = row(c);
    let det = ax * (by * cl - bl * cy) - ay * (bx * cl - bl * cx) + al * (bx * cy - by * cx);
    sign(det)
}

/// Exact intersection test for closed segments `p1-p2` and `q1-q2`.
pub fn segments_intersect(p1: Pt, p2: Pt, q1: Pt, q2: Pt) -> bool {
    let (p1, p2, q1, q2) = (to_grid(p1), to_grid(p2), to_grid(q1), to_grid(q2));
    let d1 = orient_i(q1, q2, p1).signum();
    let d2 = orient_i(q1, q2, p2).signum();
    let d3 = orient_i(p1, p2, q1).signum();
    let d4 = orient_i(p1, p2, q2).signum();
    if d1 * d2 < 0 && d3 * d4 < 0 {
        return true;
    }
    on_closed(p1, q1, q2) || on_closed(p2, q1, q2) || on_closed(q1, p1, p2) || on_closed(q2, p1, p2)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn orientation_is_exact_for_decimal_points() {
        // 0.1, 0.2, 0.3 are not exact binary fractions; the grid makes them exact.
        assert_eq!(orient2d((0.1, 0.1), (0.2, 0.2), (0.3, 0.3)), Sign::Zero);
        assert_eq!(
            orient2d((0.0, 0.0), (1.0, 0.0), (0.5, 0.0001)),
            Sign::Positive
        );
        assert_eq!(
            orient2d((0.0, 0.0), (1.0, 0.0), (0.5, -0.0001)),
            Sign::Negative
        );
        assert_eq!(
            orient2d((7.409, 0.3), (7.409, 2.86), (7.409, 1.31)),
            Sign::Zero
        );
    }

    #[test]
    fn incircle_signs() {
        let (a, b, c) = ((0.0, 0.0), (2.0, 0.0), (0.0, 2.0));
        assert_eq!(incircle(a, b, c, (1.0, 1.0)), Sign::Positive);
        assert_eq!(incircle(a, b, c, (2.0, 2.0)), Sign::Zero);
        assert_eq!(incircle(a, b, c, (3.0, 3.0)), Sign::Negative);
    }

    #[test]
    fn segment_intersection_cases() {
        // Proper crossing.
        assert!(segments_intersect(
            (0.0, 0.0),
            (2.0, 2.0),
            (0.0, 2.0),
            (2.0, 0.0)
        ));
        // Touching at an end (T).
        assert!(segments_intersect(
            (0.0, 0.0),
            (2.0, 0.0),
            (1.0, 0.0),
            (1.0, 2.0)
        ));
        // Collinear overlap.
        assert!(segments_intersect(
            (0.0, 0.0),
            (2.0, 0.0),
            (1.0, 0.0),
            (3.0, 0.0)
        ));
        // Collinear, disjoint.
        assert!(!segments_intersect(
            (0.0, 0.0),
            (1.0, 0.0),
            (1.0001, 0.0),
            (3.0, 0.0)
        ));
        // Parallel.
        assert!(!segments_intersect(
            (0.0, 0.0),
            (2.0, 0.0),
            (0.0, 0.0001),
            (2.0, 0.0001)
        ));
    }

    #[test]
    fn grid_round_trip() {
        let p = (9.899999999999999, 8.25);
        assert_eq!(to_grid(p), (99_000, 82_500));
        assert_eq!(to_m(to_grid((7.4665, 2.9175))), (7.4665, 2.9175));
    }
}
