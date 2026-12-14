//! Material takeoff (cement, sand, aggregate, steel, bricks) grouped by build
//! phase, by component or by floor, and the 5D cost estimate.

use sth_model::sample;

use crate::design::{
    column_length, BELOW_PLINTH, COLUMNS_EL, FIRST_FLOOR_SLAB, FLOOR_BEAMS, FLOOR_SLABS, FOOTINGS,
    GROSS_PER_FLOOR, PLINTH_BEAMS, RING_BEAMS, ROOF_BEAMS, ROOF_SLAB, STAIR,
};
use crate::{CostEstimate, CostLine, GroupBy, MaterialRow, Rates, StructureResult};

// ---- sample house quantities per two storeys (from the model's wall schedule) ----
/// Net external wall area (300 mm), both storeys, m².
const EXT_WALL_M2: f64 = 236.5;
/// Net internal wall area (115 mm), both storeys, m².
const INT_WALL_M2: f64 = 118.4;
/// Plinth wall: 37.2 m of 230 mm brick, 0.6 m high.
const PLINTH_WALL_M3: f64 = 37.2 * 0.6 * 0.23;
/// Internal plaster, both faces, both storeys, m².
const INT_PLASTER_M2: f64 = 402.0;
/// External plaster, both storeys, m².
const EXT_PLASTER_M2: f64 = 236.5;
/// Sloped area of the 35° tiled roof with 300 mm eaves, m².
const PITCHED_ROOF_M2: f64 = 112.6;

pub(crate) const PCC: &str = "PCC under footings";
const EXT_WALLS: &str = "External walls";
const INT_WALLS: &str = "Internal walls";
const PLINTH_WALLS: &str = "Plinth walls";
const INT_PLASTER: &str = "Internal plaster 12 mm";
const EXT_PLASTER: &str = "External plaster 20 mm";

#[derive(Debug, Clone, Copy, Default)]
struct Qty {
    cement: f64,
    sand: f64,
    agg: f64,
    steel: f64,
    bricks: f64,
}

impl Qty {
    fn add_scaled(&mut self, q: &Qty, f: f64) {
        self.cement += f * q.cement;
        self.sand += f * q.sand;
        self.agg += f * q.agg;
        self.steel += f * q.steel;
        self.bricks += f * q.bricks;
    }
}

fn round_to(v: f64, places: i32) -> f64 {
    let p = 10f64.powi(places);
    (v * p).round() / p
}

/// Nominal mix by volume, dry-volume factor 1.54, cement 1,440 kg/m³, 50 kg bags.
/// Rounded to 0.01 as in the published takeoff.
fn mix(volume: f64, parts: (f64, f64, f64)) -> Qty {
    let s = parts.0 + parts.1 + parts.2;
    let dry = volume * 1.54;
    let cement_kg = dry * parts.0 / s * 1440.0;
    Qty {
        cement: round_to(cement_kg / 50.0, 2),
        sand: round_to(dry * parts.1 / s, 2),
        agg: round_to(dry * parts.2 / s, 2),
        ..Qty::default()
    }
}

/// Brickwork: 500 bricks per m³ + 5 %, mortar 1:6 at 0.30 m³ dry per m³.
fn brickwork(volume: f64) -> Qty {
    let mortar = volume * 0.30;
    Qty {
        bricks: round_to(volume * 500.0 * 1.05, 1),
        cement: round_to(mortar / 7.0 * 1440.0 / 50.0, 1),
        sand: round_to(mortar * 6.0 / 7.0, 1),
        ..Qty::default()
    }
}

/// Plaster 1:4; 27 % for voids and 20 % for joints and wastage.
fn plaster(area: f64, thickness: f64) -> Qty {
    let dry = area * thickness * 1.27 * 1.2;
    Qty {
        cement: round_to(dry / 5.0 * 1440.0 / 50.0, 2),
        sand: round_to(dry * 4.0 / 5.0, 2),
        ..Qty::default()
    }
}

/// Number of storeys and roof type, read back from the design result.
struct Shape {
    storeys: u32,
    pitched: bool,
}

fn shape_of(s: &StructureResult) -> Shape {
    let section: f64 = s
        .columns
        .iter()
        .map(|c| (c.b_mm * c.d_mm) as f64 / 1e6)
        .sum();
    let v_col = volume(s, COLUMNS_EL);
    let storeys = if section > 0.0 {
        ((v_col / section - BELOW_PLINTH) / sample::STOREY)
            .round()
            .max(1.0) as u32
    } else {
        2
    };
    let pitched = !s.concrete_m3.iter().any(|(n, _)| n == ROOF_SLAB);
    Shape { storeys, pitched }
}

fn volume(s: &StructureResult, el: &str) -> f64 {
    s.concrete_m3
        .iter()
        .find(|(n, _)| n == el)
        .map(|(_, v)| *v)
        .unwrap_or(0.0)
}

fn steel(s: &StructureResult, el: &str) -> f64 {
    s.steel_kg
        .iter()
        .find(|(n, _)| n == el)
        .map(|(_, v)| *v)
        .unwrap_or(0.0)
}

/// Quantities per element, in component order.
fn elements(s: &StructureResult, shape: &Shape) -> Vec<(String, Qty)> {
    let m20 = (1.0, 1.5, 3.0);
    let mut out = vec![(PCC.to_string(), mix(s.pcc_m3, (1.0, 3.0, 6.0)))];
    for (el, v) in &s.concrete_m3 {
        let mut q = mix(*v, m20);
        q.steel = steel(s, el);
        out.push((el.clone(), q));
    }
    let f = shape.storeys as f64 / 2.0;
    out.push((EXT_WALLS.into(), brickwork(EXT_WALL_M2 * f * 0.30)));
    out.push((INT_WALLS.into(), brickwork(INT_WALL_M2 * f * 0.115)));
    out.push((PLINTH_WALLS.into(), brickwork(PLINTH_WALL_M3)));
    out.push((INT_PLASTER.into(), plaster(INT_PLASTER_M2 * f, 0.012)));
    out.push((EXT_PLASTER.into(), plaster(EXT_PLASTER_M2 * f, 0.020)));
    out
}

const FLOOR_NAMES: &[&str] = &[
    "Ground", "First", "Second", "Third", "Fourth", "Fifth", "Sixth", "Seventh", "Eighth",
];

fn floor_name(i: u32) -> String {
    FLOOR_NAMES
        .get(i as usize)
        .map(|s| s.to_string())
        .unwrap_or_else(|| format!("Floor {i}"))
}

fn weeks(from: u32, len: u32) -> String {
    if len <= 1 {
        format!("W{from}")
    } else {
        format!("W{}–W{}", from, from + len - 1)
    }
}

/// A group: name, weeks, and (element, fraction) parts.
type Group = (String, String, Vec<(&'static str, f64)>);

fn slab_name(levels: u32) -> &'static str {
    if levels == 1 {
        FIRST_FLOOR_SLAB
    } else {
        FLOOR_SLABS
    }
}

/// Share of the column height in each storey: 1.65 m below the ground floor,
/// 2.7 m per storey and 2.65 m for the top storey (no beam above the ring).
fn column_fractions(storeys: u32) -> (f64, Vec<f64>) {
    let len = column_length(storeys);
    let below = 1.65 / len;
    let per = (0..storeys)
        .map(|i| if i + 1 == storeys { 2.65 } else { sample::STOREY } / len)
        .collect();
    (below, per)
}

fn roof_parts(pitched: bool) -> Vec<(&'static str, f64)> {
    if pitched {
        vec![(RING_BEAMS, 1.0)]
    } else {
        vec![(ROOF_BEAMS, 1.0), (ROOF_SLAB, 1.0)]
    }
}

fn phase_groups(shape: &Shape) -> Vec<Group> {
    let n = shape.storeys;
    let levels = n - 1;
    let (below, per) = column_fractions(n);
    let wall_f = 1.0 / n as f64;
    let mut g: Vec<Group> = vec![(
        "Site and foundations".into(),
        weeks(1, 2),
        vec![
            (PCC, 1.0),
            (FOOTINGS, 1.0),
            (COLUMNS_EL, below),
            (PLINTH_BEAMS, 1.0),
            (PLINTH_WALLS, 1.0),
        ],
    )];
    let mut w = 3;
    for i in 0..n {
        let len = if i == 0 { 3 } else { 2 };
        g.push((
            format!("{}-floor frame and walls", floor_name(i)),
            weeks(w, len),
            vec![
                (COLUMNS_EL, per[i as usize]),
                (EXT_WALLS, wall_f),
                (INT_WALLS, wall_f),
            ],
        ));
        w += len;
        if i < levels {
            let lf = 1.0 / levels as f64;
            g.push((
                format!("{}-floor slab", floor_name(i + 1)),
                weeks(w, 1),
                vec![(FLOOR_BEAMS, lf), (slab_name(levels), lf), (STAIR, lf)],
            ));
            w += 1;
        }
    }
    g.push(("Roof".into(), weeks(w, 2), roof_parts(shape.pitched)));
    w += 3; // one week for windows, doors and services
    g.push((
        "Finishes".into(),
        weeks(w, 3),
        vec![(INT_PLASTER, 1.0), (EXT_PLASTER, 1.0)],
    ));
    g
}

fn floor_groups(shape: &Shape) -> Vec<Group> {
    let n = shape.storeys;
    let levels = n - 1;
    let (below, per) = column_fractions(n);
    let f = 1.0 / n as f64;
    let mut g: Vec<Group> = vec![(
        "Foundations".into(),
        String::new(),
        vec![
            (PCC, 1.0),
            (FOOTINGS, 1.0),
            (COLUMNS_EL, below),
            (PLINTH_BEAMS, 1.0),
            (PLINTH_WALLS, 1.0),
        ],
    )];
    for i in 0..n {
        let mut parts = vec![
            (COLUMNS_EL, per[i as usize]),
            (EXT_WALLS, f),
            (INT_WALLS, f),
            (INT_PLASTER, f),
            (EXT_PLASTER, f),
        ];
        if i > 0 {
            // A floor carries the slab, beams and stair flight it stands on.
            let lf = 1.0 / levels as f64;
            parts.extend([(FLOOR_BEAMS, lf), (slab_name(levels), lf), (STAIR, lf)]);
        }
        g.push((format!("{} floor", floor_name(i)), String::new(), parts));
    }
    g.push(("Roof".into(), String::new(), roof_parts(shape.pitched)));
    g
}

fn amount(q: &Qty, r: &Rates) -> f64 {
    q.cement * r.cement_bag
        + q.sand * r.sand_m3
        + q.agg * r.aggregate_m3
        + q.steel * r.steel_kg
        + q.bricks * r.brick
}

fn row(group: String, weeks: String, q: &Qty, rates: &Rates) -> MaterialRow {
    MaterialRow {
        group,
        weeks,
        cement_bags: q.cement,
        sand_m3: q.sand,
        aggregate_m3: q.agg,
        steel_kg: q.steel,
        bricks: q.bricks,
        amount_inr: amount(q, rates),
    }
}

pub(crate) fn materials(s: &StructureResult, rates: &Rates, by: GroupBy) -> Vec<MaterialRow> {
    let shape = shape_of(s);
    let els = elements(s, &shape);
    let groups = match by {
        GroupBy::Component => {
            return els
                .iter()
                .map(|(n, q)| row(n.clone(), String::new(), q, rates))
                .collect()
        }
        GroupBy::Phase => phase_groups(&shape),
        GroupBy::Floor => floor_groups(&shape),
    };
    groups
        .into_iter()
        .map(|(name, wk, parts)| {
            let mut q = Qty::default();
            for (el, f) in parts {
                if let Some((_, e)) = els.iter().find(|(n, _)| n == el) {
                    q.add_scaled(e, f);
                }
            }
            row(name, wk, &q, rates)
        })
        .collect()
}

fn line(item: &str, quantity: String, rate: String, amount: f64) -> CostLine {
    CostLine {
        item: item.to_string(),
        quantity,
        rate,
        amount_inr: amount.round(),
    }
}

fn qty_str(v: f64, unit: &str) -> String {
    format!("{} {unit}", crate::format::group_decimal(v, 1))
}

pub(crate) fn cost_estimate(s: &StructureResult, rates: &Rates) -> CostEstimate {
    let shape = shape_of(s);
    let n = shape.storeys;
    let inr = |v: f64| crate::format_inr(v);
    let mats: f64 = materials(s, rates, GroupBy::Phase)
        .iter()
        .map(|r| r.amount_inr)
        .sum();
    let gross = GROSS_PER_FLOOR * n as f64;
    let net = net_floor_area(n);
    let windows =
        (sample::GROUND_WINDOWS.len() + sample::FIRST_WINDOWS.len() * (n as usize - 1)) as f64;
    // Main door leaves: 9 for the two-storey sample, scaled per storey.
    let doors = (9 * n).div_ceil(2) as f64;
    let paint = (INT_PLASTER_M2 + EXT_PLASTER_M2) * n as f64 / 2.0;

    let mut lines = vec![line(
        "Structure, masonry and plaster materials",
        String::new(),
        String::new(),
        mats,
    )];
    if shape.pitched {
        lines.push(line(
            "Roof (steel truss and tiles)",
            qty_str(PITCHED_ROOF_M2, "m²"),
            format!("{} / m²", inr(1450.0)),
            PITCHED_ROOF_M2 * 1450.0,
        ));
    } else {
        lines.push(line(
            "Roof (waterproofing and tiles)",
            qty_str(GROSS_PER_FLOOR, "m²"),
            format!("{} / m²", inr(650.0)),
            GROSS_PER_FLOOR * 650.0,
        ));
    }
    lines.push(line(
        "Windows",
        format!("{windows} no."),
        format!("{} each", inr(14500.0)),
        windows * 14500.0,
    ));
    lines.push(line(
        "Doors (main doors)",
        format!("{doors} no."),
        format!("{} each", inr(11000.0)),
        doors * 11000.0,
    ));
    lines.push(line(
        "Floor finishes (vitrified tiles)",
        qty_str(net, "m²"),
        format!("{} / m²", inr(1100.0)),
        net * 1100.0,
    ));
    lines.push(line(
        "Paint (internal and external)",
        qty_str(paint, "m²"),
        format!("{} / m²", inr(95.0)),
        paint * 95.0,
    ));
    lines.push(line(
        "Electrical and plumbing",
        qty_str(gross, "m²"),
        format!("{} / m²", inr(1250.0)),
        gross * 1250.0,
    ));
    lines.push(line(
        "Labour (all trades)",
        qty_str(gross, "m²"),
        format!("{} / m²", inr(3750.0)),
        gross * 3750.0,
    ));
    let subtotal: f64 = lines.iter().map(|l| l.amount_inr).sum();
    let contingency = (subtotal * 0.10).round();
    let total = subtotal + contingency;
    let per_m2 = total / gross;
    CostEstimate {
        lines,
        subtotal,
        contingency,
        total,
        per_m2,
        per_sqft: per_m2 / 10.763_910_4,
    }
}

/// Net (carpet) floor area: the ground-floor rooms plus one first-floor plan per upper storey.
fn net_floor_area(storeys: u32) -> f64 {
    let ground = ["living", "kitchen", "study", "hall", "wc"];
    let (mut g, mut f) = (0.0, 0.0);
    for (name, a) in sample::SPEC_AREAS {
        if ground.contains(name) {
            g += a;
        } else {
            f += a;
        }
    }
    round_to(g + f * (storeys as f64 - 1.0), 1)
}
