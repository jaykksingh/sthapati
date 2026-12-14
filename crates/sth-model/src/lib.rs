//! Building model types shared by the kernel, the engineering crate and the app.
//!
//! Units are metres unless a field name says otherwise (`_mm`).

pub mod sample;

/// A point in plan, metres.
pub type Pt = (f64, f64);
/// Axis-aligned rectangle `(x0, y0, x1, y1)` in plan, metres.
pub type Rect = (f64, f64, f64, f64);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum RoomKind {
    Living,
    Kitchen,
    Bed,
    Bath,
    Hall,
    Study,
    Stair,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Wall {
    pub id: &'static str,
    pub rect: Rect,
    pub external: bool,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Room {
    pub id: &'static str,
    pub name: &'static str,
    pub kind: RoomKind,
    pub poly: &'static [Pt],
    /// A space beyond the ten named rooms (utility, store, linen...).
    pub extra: bool,
    /// An opening in the floor (the stair void on the first floor).
    pub void: bool,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Door {
    pub id: &'static str,
    pub wall: &'static str,
    /// Centre of the opening measured along the host wall, metres.
    pub along: f64,
    pub width: f64,
    /// -1: hinge at the start end of the opening, +1: at the far end.
    pub hinge_end: i8,
    /// Which face the leaf swings to: -1 towards smaller coordinate, +1 larger.
    pub side: i8,
    pub name: &'static str,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Window {
    pub id: &'static str,
    pub wall: &'static str,
    pub along: f64,
    pub width: f64,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Furniture {
    pub id: &'static str,
    pub kind: &'static str,
    pub rect: Rect,
    pub room: &'static str,
    pub name: &'static str,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Stair {
    pub x0: f64,
    pub x1: f64,
    pub y_bottom: f64,
    pub risers: u32,
    pub riser: f64,
    pub going: f64,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Column {
    pub id: &'static str,
    pub x: f64,
    pub y: f64,
    pub bx: f64,
    pub by: f64,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Beam {
    pub id: &'static str,
    pub a: Pt,
    pub b: Pt,
    pub width_mm: u32,
    pub depth_mm: u32,
    pub secondary: bool,
}

/// One storey of the sample house.
#[derive(Debug, Clone, Copy)]
pub struct Floor {
    pub name: &'static str,
    pub walls: &'static [Wall],
    pub rooms: &'static [Room],
    pub doors: &'static [Door],
    pub windows: &'static [Window],
    pub furniture: &'static [Furniture],
}

pub fn ground_floor() -> Floor {
    Floor {
        name: "Ground floor",
        walls: sample::GROUND_WALLS,
        rooms: sample::GROUND_ROOMS,
        doors: sample::GROUND_DOORS,
        windows: sample::GROUND_WINDOWS,
        furniture: sample::GROUND_FURNITURE,
    }
}

pub fn first_floor() -> Floor {
    Floor {
        name: "First floor",
        walls: sample::FIRST_WALLS,
        rooms: sample::FIRST_ROOMS,
        doors: sample::FIRST_DOORS,
        windows: sample::FIRST_WINDOWS,
        furniture: sample::FIRST_FURNITURE,
    }
}

/// Shoelace area of a simple polygon, m².
pub fn polygon_area(poly: &[Pt]) -> f64 {
    let n = poly.len();
    let mut a = 0.0;
    for i in 0..n {
        let (x0, y0) = poly[i];
        let (x1, y1) = poly[(i + 1) % n];
        a += x0 * y1 - x1 * y0;
    }
    a.abs() / 2.0
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn named_rooms_match_design_areas() {
        for (id, want) in sample::SPEC_AREAS {
            let room = ground_floor()
                .rooms
                .iter()
                .chain(first_floor().rooms)
                .find(|r| r.id == *id)
                .expect("room exists");
            let got = polygon_area(room.poly);
            assert!((got - want).abs() <= 0.1, "{id}: {got:.2} vs {want}");
        }
    }

    #[test]
    fn footprint_and_columns() {
        assert_eq!(sample::COLUMNS.len(), 12);
        assert!((sample::WIDTH * sample::DEPTH - 85.68).abs() < 1e-9);
    }
}
