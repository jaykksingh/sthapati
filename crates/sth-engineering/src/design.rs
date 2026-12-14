//! Frame design for the sample house: column loads from tributary areas,
//! column, beam, slab and footing sizing, concrete and steel quantities and
//! the bar bending schedule.

use std::collections::BTreeMap;

use sth_model::sample::{self, BEAMS, COLUMNS, GRID_X, GRID_Y};

use crate::{
    BarMark, BeamDesign, ColumnDesign, ColumnKind, DesignInputs, SlabDesign, StructureResult,
};

// ---- loads (IS 875) and unit weights ----
/// Concrete, kN/m³.
pub(crate) const GC: f64 = 25.0;
/// Brick masonry, kN/m³.
pub(crate) const GB: f64 = 20.0;
/// Residential floor live load, kN/m² (IS 875 Part 2).
const LL_FLOOR: f64 = 2.0;
/// Sloping roof without access, kN/m².
const LL_ROOF_PITCHED: f64 = 0.75;
/// Flat roof with access, kN/m².
const LL_ROOF_FLAT: f64 = 1.5;
/// Floor finishes, kN/m².
const FINISHES: f64 = 1.0;
/// Pitched roof dead load (tiles and steel truss) on plan, kN/m².
const ROOF_DL_PITCHED: f64 = 1.5;
/// Flat roof waterproofing and tiles, kN/m².
const ROOF_FINISH_FLAT: f64 = 1.5;
/// Partial safety factor for loads.
pub(crate) const GAMMA_F: f64 = 1.5;
/// First-floor slab thickness, m.
pub(crate) const SLAB_T: f64 = 0.125;

// ---- sample geometry used by the takeoff ----
/// Column length below ground-floor level (footing top to plinth), m.
pub(crate) const BELOW_PLINTH: f64 = 1.6;
/// Gross floor area per storey, m² (10.2 × 8.4 rounded to 0.1).
pub(crate) const GROSS_PER_FLOOR: f64 = 85.7;
/// Stair opening in each suspended floor slab, m².
const STAIR_OPENING: f64 = 2.5;
/// Concrete in one stair flight (waist slab and steps), m³.
const STAIR_FLIGHT_M3: f64 = 1.6;
/// Clear length of the secondary beam SB1 between the beams it frames into, m.
const SB1_CLEAR: f64 = 4.9;
/// Lap and anchorage length added to each bar line per level, m (12 laps of 0.6 m).
const LAP_PER_LINE: f64 = 12.0 * 0.6;
/// Laps, hooks and wastage on top of net bar weight.
pub(crate) const WASTE: f64 = 1.10;
/// Beam width used everywhere in the sample frame, mm.
const BW: u32 = 230;
/// Plinth and ring beam depth, mm.
const TIE_BEAM_D: u32 = 300;

// ---- element names shared with the takeoff ----
pub(crate) const FOOTINGS: &str = "Footings";
pub(crate) const COLUMNS_EL: &str = "Columns";
pub(crate) const PLINTH_BEAMS: &str = "Plinth beams";
pub(crate) const FLOOR_BEAMS: &str = "Floor beams";
pub(crate) const RING_BEAMS: &str = "Ring beams";
pub(crate) const ROOF_BEAMS: &str = "Roof beams";
pub(crate) const FIRST_FLOOR_SLAB: &str = "First-floor slab";
pub(crate) const FLOOR_SLABS: &str = "Floor slabs";
pub(crate) const ROOF_SLAB: &str = "Roof slab";
pub(crate) const STAIR: &str = "Stair";

/// Total column height for `storeys` storeys, m (7.0 m for the two-storey sample).
pub(crate) fn column_length(storeys: u32) -> f64 {
    tidy(BELOW_PLINTH + sample::STOREY * storeys as f64)
}

/// Removes floating-point dust (7.000000000000001 -> 7.0) before counting bars.
fn tidy(v: f64) -> f64 {
    (v * 1e6).round() / 1e6
}

/// Compensated (Neumaier) sum, so quantities print the same as the published tables.
fn ksum(values: impl IntoIterator<Item = f64>) -> f64 {
    let (mut sum, mut c) = (0.0f64, 0.0f64);
    for v in values {
        let t = sum + v;
        c += if sum.abs() >= v.abs() {
            (sum - t) + v
        } else {
            (v - t) + sum
        };
        sum = t;
    }
    sum + c
}

fn round_to(v: f64, places: i32) -> f64 {
    let p = 10f64.powi(places);
    (v * p).round() / p
}

/// Rebar unit weight, kg/m.
pub fn unit_weight(dia_mm: u32) -> f64 {
    let d = dia_mm as f64;
    d * d / 162.0
}

fn bar_area(dia_mm: u32) -> f64 {
    let d = dia_mm as f64;
    std::f64::consts::PI * d * d / 4.0
}

/// Half the bay on each side of grid line `i`.
fn tributary(i: usize, lines: &[f64]) -> f64 {
    let a = if i > 0 {
        (lines[i] - lines[i - 1]) / 2.0
    } else {
        0.0
    };
    let b = if i + 1 < lines.len() {
        (lines[i + 1] - lines[i]) / 2.0
    } else {
        0.0
    };
    a + b
}

/// Factored slab load on a suspended floor, kN/m².
fn wu_floor_slab() -> f64 {
    GAMMA_F * (SLAB_T * GC + FINISHES + LL_FLOOR)
}

/// Mu,lim / (fck b d²) for the steel grade (IS 456 Annex G).
fn mu_lim_coeff(fy: f64) -> f64 {
    if fy <= 250.0 {
        0.148
    } else if fy <= 415.0 {
        0.138
    } else {
        0.133
    }
}

/// Tension steel for a singly reinforced section, mm² (IS 456 Annex G-1.1 b).
fn ast_singly(mu_knm: f64, b_mm: f64, d_mm: f64, fck: f64, fy: f64) -> f64 {
    let a = 0.87 * fy * fy / (b_mm * d_mm * fck);
    let bq = -0.87 * fy * d_mm;
    let cq = mu_knm * 1e6;
    let disc = (bq * bq - 4.0 * a * cq).max(0.0);
    (-bq - disc.sqrt()) / (2.0 * a)
}

const COLUMN_SIZES: &[(u32, u32)] = &[
    (230, 230),
    (230, 300),
    (300, 300),
    (300, 380),
    (300, 450),
    (380, 380),
    (380, 450),
    (450, 450),
    (450, 525),
    (525, 525),
    (600, 600),
];

const COLUMN_BARS: &[(u32, u32)] = &[
    (4, 12),
    (6, 12),
    (4, 16),
    (8, 12),
    (6, 16),
    (4, 20),
    (8, 16),
    (6, 20),
    (8, 20),
    (10, 20),
    (12, 20),
    (12, 25),
];

struct ColumnPick {
    b: u32,
    d: u32,
    bars: u32,
    dia: u32,
    asc: f64,
    capacity: f64,
}

/// Smallest section and bar set whose axial capacity (cl. 39.3, with 0.9 for
/// minimum eccentricity) carries `pu`. Steel is kept between 0.8 % and 4 %
/// (cl. 26.5.3.1); bars are at least 12 mm and at least 4.
fn pick_column(
    pu: f64,
    kind: ColumnKind,
    inputs: &DesignInputs,
    min_width_300: bool,
) -> ColumnPick {
    let (mib, mid) = inputs.min_interior_mm;
    let sizes = COLUMN_SIZES.iter().copied().filter(|&(b, d)| {
        let interior_ok = kind != ColumnKind::Interior || b * d >= mib * mid;
        let seismic_ok = !min_width_300 || b.min(d) >= 300;
        interior_ok && seismic_ok
    });
    let mut last = None;
    for (b, d) in sizes {
        let ag = (b * d) as f64;
        for &(n, dia) in COLUMN_BARS {
            let asc = n as f64 * bar_area(dia);
            if asc < 0.008 * ag || asc > 0.04 * ag {
                continue;
            }
            let cap = 0.9 * (0.4 * inputs.fck * (ag - asc) + 0.67 * inputs.fy * asc) / 1000.0;
            let pick = ColumnPick {
                b,
                d,
                bars: n,
                dia,
                asc,
                capacity: cap,
            };
            if cap >= pu {
                return pick;
            }
            last = Some(pick);
        }
    }
    // Beyond the table: report the largest section; the engineer must design it.
    last.expect("column size table is never empty")
}

/// Tie pitch (cl. 26.5.3.2): least of the least lateral dimension, 16 × main
/// bar diameter and 300 mm, rounded down to a multiple of 25 mm.
fn tie_pitch(b: u32, d: u32, dia: u32) -> u32 {
    let s = b.min(d).min(16 * dia).min(300);
    s / 25 * 25
}

fn footing_side(pu: f64, tx: f64, sbc: f64) -> f64 {
    // Service load + 10 % for the footing itself + the plinth wall it carries.
    let p = pu / GAMMA_F * 1.10 + 0.115 * GB * 1.2 * tx;
    let s = ((p / sbc).sqrt() * 10.0).ceil() / 10.0;
    s.max(1.2)
}

fn kind_word(kind: ColumnKind) -> &'static str {
    match kind {
        ColumnKind::Corner => "Corner",
        ColumnKind::Edge => "Edge",
        ColumnKind::Interior => "Interior",
    }
}

fn design_columns(inputs: &DesignInputs) -> Vec<ColumnDesign> {
    let n = inputs.storeys.max(1);
    let (xs, ys) = (GRID_X, GRID_Y);
    let wu_slab = wu_floor_slab();
    let h = sample::STOREY;
    let wall_ext = sample::T_EXT * GB * (h - 0.38);
    let wall_int = sample::T_INT * GB * (h - 0.38);
    let beam_self = 0.23 * 0.38 * GC;
    let col_len = column_length(n);
    let self_weight = GAMMA_F * 0.23 * 0.30 * GC * col_len;
    let min_width_300 = inputs.seismic_detailing || n >= 3;
    let (last_x, last_y) = (xs.len() - 1, ys.len() - 1);

    let mut out = Vec::new();
    for (i, _) in xs.iter().enumerate() {
        for (j, _) in ys.iter().enumerate() {
            let k = out.len();
            let (tx, ty) = (tributary(i, xs), tributary(j, ys));
            let area = tx * ty;
            let on_x_edge = i == 0 || i == last_x;
            let on_y_edge = j == 0 || j == last_y;
            let kind = match (on_x_edge, on_y_edge) {
                (true, true) => ColumnKind::Corner,
                (false, false) => ColumnKind::Interior,
                _ => ColumnKind::Edge,
            };
            // Wall lengths carried per floor: 300 mm external walls on the edges,
            // 115 mm internal walls inside.
            let ext = (if on_y_edge { tx } else { 0.0 }) + (if on_x_edge { ty } else { 0.0 });
            let int = (if on_y_edge { 0.0 } else { tx }) + (if on_x_edge { 0.0 } else { ty });
            let floor = wu_slab * area
                + GAMMA_F * (ext * wall_ext + int * wall_int + (tx + ty) * beam_self);
            let roof = if inputs.pitched_roof {
                // Tiles and truss on plan, ring beam, gable and parapet strip.
                GAMMA_F * (ROOF_DL_PITCHED + LL_ROOF_PITCHED) * area
                    + GAMMA_F * (tx + ty) * 0.23 * 0.30 * GC
                    + GAMMA_F * (ext * 0.30 * GB * 0.9)
            } else {
                // RCC roof slab, roof beams and a 1 m half-brick parapet.
                GAMMA_F * (SLAB_T * GC + ROOF_FINISH_FLAT + LL_ROOF_FLAT) * area
                    + GAMMA_F * (tx + ty) * beam_self
                    + GAMMA_F * ext * 0.115 * GB * 1.0
            };
            let pu = round_to((n - 1) as f64 * floor + roof + self_weight, 1);
            let pick = pick_column(pu, kind, inputs, min_width_300);
            let tie = tie_pitch(pick.b, pick.d, pick.dia);
            let id = COLUMNS
                .get(k)
                .map(|c| c.id.to_string())
                .unwrap_or_else(|| format!("C{}", k + 1));
            let plain = format!(
                "{} pillar: {} × {} mm, {} rods of {} mm, 8 mm rings every {} mm",
                kind_word(kind),
                pick.b,
                pick.d,
                pick.bars,
                pick.dia,
                tie
            );
            out.push(ColumnDesign {
                id,
                kind,
                tributary_m2: area,
                pu_kn: pu,
                b_mm: pick.b,
                d_mm: pick.d,
                bars: pick.bars,
                bar_dia_mm: pick.dia,
                tie_dia_mm: 8,
                tie_spacing_mm: tie,
                steel_pct: 100.0 * pick.asc / (pick.b * pick.d) as f64,
                capacity_kn: pick.capacity,
                footing_m: footing_side(pu, tx, inputs.sbc),
                plain,
            });
        }
    }
    out
}

/// Bottom bars: three bars of the smallest diameter that gives the area,
/// four of 25 mm at most.
fn bottom_bars(ast: f64) -> (u32, u32) {
    for dia in [12, 16, 20, 25] {
        if 3.0 * bar_area(dia) >= ast {
            return (3, dia);
        }
    }
    (4, 25)
}

struct BeamPick {
    design: BeamDesign,
    bottom_bars: u32,
    bottom_dia: u32,
}

fn design_beam(label: &str, span: f64, inputs: &DesignInputs) -> BeamPick {
    let h = sample::STOREY;
    // Slab share (1.6 m strip), wall over the beam and the beam itself.
    let w = wu_floor_slab() * 1.6 + GAMMA_F * 0.30 * GB * (h - 0.38) + GAMMA_F * 0.23 * 0.45 * GC;
    let mu = w * span * span / 10.0;
    let k = mu_lim_coeff(inputs.fy);
    let depths = [380u32, 450, 500, 600, 750];
    let mut chosen = None;
    for &depth in &depths {
        let d_eff = (depth - 25 - 8 - 8) as f64;
        let mlim = k * inputs.fck * BW as f64 * d_eff * d_eff / 1e6;
        chosen = Some((depth, d_eff, mlim));
        if mu <= mlim {
            break;
        }
    }
    let (depth, d_eff, mlim) = chosen.expect("depth table is never empty");
    let ast = ast_singly(mu.min(mlim), BW as f64, d_eff, inputs.fck, inputs.fy);
    let (nb, db) = bottom_bars(ast);
    let stirrups = if span > 4.0 {
        "8 mm 2-legged @ 150 ends, @ 200 middle"
    } else {
        "8 mm 2-legged @ 175"
    };
    let design = BeamDesign {
        label: label.to_string(),
        span_m: span,
        b_mm: BW,
        d_mm: depth,
        wu_kn_m: w,
        mu_knm: mu,
        mu_lim_knm: mlim,
        ast_req_mm2: ast,
        bottom: format!("{nb} × {db} mm"),
        top: "2 × 12 mm".to_string(),
        stirrups: stirrups.to_string(),
    };
    BeamPick {
        design,
        bottom_bars: nb,
        bottom_dia: db,
    }
}

/// Bay lengths along both grid directions.
fn bays() -> Vec<f64> {
    let mut v: Vec<f64> = GRID_X.windows(2).map(|w| w[1] - w[0]).collect();
    v.extend(GRID_Y.windows(2).map(|w| w[1] - w[0]));
    v
}

fn design_slab(inputs: &DesignInputs) -> SlabDesign {
    // Governing panel: the living room between the front beam and SB1.
    let lx = 3.775;
    let alpha_x = 0.072; // two-way panel, ly/lx about 1.37 (IS 456 Annex D)
    let wu = wu_floor_slab();
    let mx = alpha_x * wu * lx * lx;
    let d = (125 - 20 - 4) as f64;
    let ast = ast_singly(mx, 1000.0, d, inputs.fck, inputs.fy);
    let ast_min = 0.0012 * 125.0 * 1000.0;
    // Main bars carry 1.5 × the requirement for continuity and deflection.
    let need = (1.5 * ast).max(ast_min);
    let main_s = [300u32, 250, 200, 175, 150, 125, 100]
        .into_iter()
        .find(|&s| bar_area(8) * 1000.0 / s as f64 >= need)
        .unwrap_or(100);
    let area = |s: u32| (bar_area(8) * 1000.0 / s as f64).round();
    SlabDesign {
        thickness_mm: 125,
        wu_kn_m2: wu,
        mx_knm_per_m: mx,
        ast_req_mm2_per_m: ast,
        main: format!("8 @ {main_s} short span ({} mm²/m)", area(main_s)),
        distribution: format!("8 @ 200 long span ({} mm²/m)", area(200)),
    }
}

/// Steel by element and diameter, kg, in insertion order of the elements.
#[derive(Default)]
struct SteelBook {
    rows: Vec<(String, BTreeMap<u32, f64>)>,
}

impl SteelBook {
    fn add(&mut self, el: &str, dia: u32, length_m: f64) {
        let kg = unit_weight(dia) * length_m * WASTE;
        let row = match self.rows.iter().position(|(n, _)| n == el) {
            Some(i) => &mut self.rows[i].1,
            None => {
                self.rows.push((el.to_string(), BTreeMap::new()));
                &mut self.rows.last_mut().expect("just pushed").1
            }
        };
        *row.entry(dia).or_insert(0.0) += kg;
    }
}

/// Beam lines of one level, from the model: long spans (> 4 m) and the rest.
struct BeamLines {
    /// Clear length of all main beams on one level, m.
    clear: f64,
    /// Main-beam spans per level.
    spans: u32,
    /// Total length of the long spans, m.
    long: f64,
    long_count: u32,
}

fn beam_lines() -> BeamLines {
    let (nx, ny) = (GRID_X.len(), GRID_Y.len());
    let width = GRID_X[nx - 1] - GRID_X[0];
    let depth = GRID_Y[ny - 1] - GRID_Y[0];
    let centreline = ny as f64 * width + nx as f64 * depth;
    let spans = (ny * (nx - 1) + nx * (ny - 1)) as u32;
    let clear = centreline - spans as f64 * 0.23;
    let mut long = 0.0;
    let mut long_count = 0;
    for b in BEAMS.iter().filter(|b| !b.secondary) {
        let len = ((b.b.0 - b.a.0).powi(2) + (b.b.1 - b.a.1).powi(2)).sqrt();
        if len > 4.0 {
            long += len;
            long_count += 1;
        }
    }
    BeamLines {
        clear,
        spans,
        long,
        long_count,
    }
}

/// One level of beams: (segment length, depth, bottom dia, bottom bars, spans),
/// long spans first, then the short spans with SB1.
type Segment = (f64, u32, u32, u32, u32);

fn beam_segments(lines: &BeamLines, long: &BeamPick, short: &BeamPick) -> [Segment; 2] {
    let short_len = lines.clear - lines.long;
    [
        (
            lines.long,
            long.design.d_mm,
            long.bottom_dia,
            long.bottom_bars,
            lines.long_count,
        ),
        (
            short_len + SB1_CLEAR,
            short.design.d_mm,
            short.bottom_dia,
            short.bottom_bars,
            lines.spans - lines.long_count + 1,
        ),
    ]
}

fn stirrup_cut(depth_mm: u32) -> f64 {
    2.0 * ((BW - 50) + (depth_mm - 50)) as f64 / 1000.0 + 0.15
}

pub(crate) fn design(inputs: &DesignInputs) -> StructureResult {
    let n = inputs.storeys.max(1);
    let levels = n - 1; // suspended floors, each with a stair flight up to it
    let col_len = column_length(n);
    let columns = design_columns(inputs);

    let all_bays = bays();
    let long_span = all_bays.iter().copied().fold(0.0, f64::max);
    let short_span = all_bays
        .iter()
        .copied()
        .filter(|&b| b <= 4.0)
        .fold(0.0, f64::max);
    let short_span = (short_span * 10.0).ceil() / 10.0;
    let beam_long = design_beam("Long floor beams (span > 4 m)", long_span, inputs);
    let beam_short = design_beam("Short floor beams and SB1", short_span, inputs);
    let slab = design_slab(inputs);

    let lines = beam_lines();
    let segs = beam_segments(&lines, &beam_long, &beam_short);
    let slab_area = GROSS_PER_FLOOR - STAIR_OPENING;
    let slab_name = if levels == 1 {
        FIRST_FLOOR_SLAB
    } else {
        FLOOR_SLABS
    };

    // ---- concrete ----
    let v_foot = ksum(columns.iter().map(|c| c.footing_m.powi(2) * 0.30));
    let v_pcc = ksum(columns.iter().map(|c| (c.footing_m + 0.15).powi(2) * 0.075));
    let v_col = ksum(
        columns
            .iter()
            .map(|c| (c.b_mm * c.d_mm) as f64 / 1e6 * col_len),
    );
    let v_tie_beams = lines.clear * 0.23 * TIE_BEAM_D as f64 / 1000.0;
    let v_beam_level: f64 = (lines.clear - lines.long) * 0.23 * beam_short.design.d_mm as f64
        / 1000.0
        + lines.long * 0.23 * beam_long.design.d_mm as f64 / 1000.0
        + SB1_CLEAR * 0.23 * beam_short.design.d_mm as f64 / 1000.0;

    let mut concrete: Vec<(String, f64)> = vec![
        (FOOTINGS.into(), v_foot),
        (COLUMNS_EL.into(), v_col),
        (PLINTH_BEAMS.into(), v_tie_beams),
    ];
    if levels > 0 {
        concrete.push((FLOOR_BEAMS.into(), v_beam_level * levels as f64));
    }
    if inputs.pitched_roof {
        concrete.push((RING_BEAMS.into(), v_tie_beams));
    } else {
        concrete.push((ROOF_BEAMS.into(), v_beam_level));
    }
    if levels > 0 {
        concrete.push((slab_name.into(), slab_area * SLAB_T * levels as f64));
    }
    if !inputs.pitched_roof {
        concrete.push((ROOF_SLAB.into(), GROSS_PER_FLOOR * SLAB_T));
    }
    if levels > 0 {
        concrete.push((STAIR.into(), STAIR_FLIGHT_M3 * levels as f64));
    }

    // ---- steel, kg with 10 % for laps, hooks and wastage ----
    let mut st = SteelBook::default();
    for c in &columns {
        st.add(COLUMNS_EL, c.bar_dia_mm, c.bars as f64 * (col_len + 0.6));
        let ties = (col_len * 1000.0 / c.tie_spacing_mm as f64) as u32 + 1;
        let per = 2.0 * ((c.b_mm - 50) + (c.d_mm - 50)) as f64 / 1000.0 + 0.15;
        st.add(COLUMNS_EL, 8, ties as f64 * per);
        let nb = (c.footing_m / 0.15) as u32 + 1;
        st.add(FOOTINGS, 10, 2.0 * nb as f64 * (c.footing_m - 0.1));
    }
    let tie_beam = |st: &mut SteelBook, name: &str| {
        st.add(name, 12, 3.0 * (lines.clear + LAP_PER_LINE));
        st.add(name, 12, 2.0 * (lines.clear + LAP_PER_LINE));
        let ns = (lines.clear / 0.175) as u32 + 1;
        st.add(name, 8, ns as f64 * stirrup_cut(TIE_BEAM_D));
    };
    tie_beam(&mut st, PLINTH_BEAMS);
    if inputs.pitched_roof {
        tie_beam(&mut st, RING_BEAMS);
    }
    let beam_level = |st: &mut SteelBook, name: &str| {
        for &(seg, depth, bd, nb, _) in &segs {
            st.add(name, bd, nb as f64 * (seg + LAP_PER_LINE));
            st.add(name, 12, 2.0 * (seg + LAP_PER_LINE));
            let ns = (seg / 0.175) as u32 + 1;
            st.add(name, 8, ns as f64 * stirrup_cut(depth));
        }
    };
    for _ in 0..levels {
        beam_level(&mut st, FLOOR_BEAMS);
    }
    if !inputs.pitched_roof {
        beam_level(&mut st, ROOF_BEAMS);
    }
    let slab_level = |st: &mut SteelBook, name: &str, area: f64| {
        // Bottom bars both ways, then top bars over the supports (0.3 L each side).
        st.add(name, 8, area / 0.15 * 1.15 + area / 0.20 * 1.15);
        st.add(name, 8, area / 0.15 * 0.55);
    };
    for _ in 0..levels {
        slab_level(&mut st, slab_name, slab_area);
    }
    if !inputs.pitched_roof {
        slab_level(&mut st, ROOF_SLAB, GROSS_PER_FLOOR);
    }
    for _ in 0..levels {
        st.add(STAIR, 10, 95.0);
        st.add(STAIR, 8, 60.0);
    }

    let mut by_dia: BTreeMap<u32, f64> = BTreeMap::new();
    for (_, m) in &st.rows {
        for (&d, &kg) in m {
            *by_dia.entry(d).or_insert(0.0) += kg;
        }
    }
    // Report steel in the same element order as the concrete.
    let steel_kg: Vec<(String, f64)> = concrete
        .iter()
        .map(|(el, _)| {
            let kg: f64 = st
                .rows
                .iter()
                .find(|(n, _)| n == el)
                .map(|(_, m)| m.values().sum())
                .unwrap_or(0.0);
            (el.clone(), kg.round())
        })
        .collect();
    let steel_by_dia = by_dia.into_iter().map(|(d, kg)| (d, kg.round())).collect();

    let bbs = bar_schedule(
        &columns, &lines, &segs, inputs, col_len, levels, slab_name, slab_area,
    );
    StructureResult {
        columns,
        beams: vec![beam_long.design, beam_short.design],
        slab,
        concrete_m3: concrete,
        pcc_m3: v_pcc,
        steel_kg,
        steel_by_dia,
        bbs,
    }
}

fn mark(member: &str, mark: String, dia: u32, count: u32, cut: f64, shape: &str) -> BarMark {
    BarMark {
        member: member.to_string(),
        mark,
        dia_mm: dia,
        count,
        cut_length_m: cut,
        shape: shape.to_string(),
        weight_kg: count as f64 * cut * unit_weight(dia),
    }
}

/// Column type key: (b, D, bars, bar diameter, tie pitch).
type ColumnType = (u32, u32, u32, u32, u32);

/// One row per bar mark. Weights are net (no allowance for laps and wastage).
#[allow(clippy::too_many_arguments)]
fn bar_schedule(
    columns: &[ColumnDesign],
    lines: &BeamLines,
    segs: &[Segment; 2],
    inputs: &DesignInputs,
    col_len: f64,
    levels: u32,
    slab_name: &str,
    slab_area: f64,
) -> Vec<BarMark> {
    const LETTERS: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZ";
    let mut m = Vec::new();

    // Column types: same section, bars and tie pitch; smallest section first.
    let mut types: Vec<(ColumnType, u32)> = Vec::new();
    for c in columns {
        let key = (c.b_mm, c.d_mm, c.bars, c.bar_dia_mm, c.tie_spacing_mm);
        match types.iter_mut().find(|(k, _)| *k == key) {
            Some((_, n)) => *n += 1,
            None => types.push((key, 1)),
        }
    }
    types.sort_by_key(|((b, d, ..), _)| b * d);
    for (i, ((b, d, n, dia, s), cnt)) in types.iter().enumerate() {
        let l = LETTERS[i % LETTERS.len()] as char;
        let ties = (col_len * 1000.0 / *s as f64) as u32 + 1;
        m.push(mark(
            COLUMNS_EL,
            format!("C-{l}1"),
            *dia,
            n * cnt,
            col_len + 0.6,
            "straight-bend",
        ));
        let cut = round_to(stirrup_cut_for(*b, *d), 2);
        m.push(mark(
            COLUMNS_EL,
            format!("C-{l}2"),
            8,
            ties * cnt,
            cut,
            "ring",
        ));
    }

    // Footings: one mark per footing size, mesh both ways at 150.
    let mut sizes: Vec<(f64, u32)> = Vec::new();
    for c in columns {
        match sizes
            .iter_mut()
            .find(|(f, _)| (*f - c.footing_m).abs() < 1e-9)
        {
            Some((_, n)) => *n += 1,
            None => sizes.push((c.footing_m, 1)),
        }
    }
    sizes.sort_by(|a, b| a.0.total_cmp(&b.0));
    for (i, (f, cnt)) in sizes.iter().enumerate() {
        let nb = (f / 0.15) as u32 + 1;
        let l = LETTERS[i % LETTERS.len()] as char;
        m.push(mark(
            FOOTINGS,
            format!("F-{l}"),
            10,
            2 * nb * cnt,
            round_to(f - 0.1, 2),
            "straight",
        ));
    }

    // Plinth and ring beams.
    let per_bar = (lines.clear + LAP_PER_LINE) / lines.spans as f64;
    let ns = (lines.clear / 0.175) as u32 + 1;
    let mut tie_beams = vec![(PLINTH_BEAMS, "PB")];
    if inputs.pitched_roof {
        tie_beams.push((RING_BEAMS, "RB"));
    }
    for (el, pre) in tie_beams {
        m.push(mark(
            el,
            format!("{pre}1"),
            12,
            3 * lines.spans,
            per_bar,
            "straight-bend",
        ));
        m.push(mark(
            el,
            format!("{pre}2"),
            12,
            2 * lines.spans,
            per_bar,
            "straight-bend",
        ));
        m.push(mark(
            el,
            format!("{pre}3"),
            8,
            ns,
            stirrup_cut(TIE_BEAM_D),
            "stirrup",
        ));
    }

    // Floor (and flat-roof) beams: long spans, then short spans with SB1.
    let mut beam_sets = Vec::new();
    if levels > 0 {
        beam_sets.push((FLOOR_BEAMS, "FB", levels));
    }
    if !inputs.pitched_roof {
        beam_sets.push((ROOF_BEAMS, "RFB", 1));
    }
    for (el, pre, times) in beam_sets {
        for (i, &(seg, depth, bd, nb, nsp)) in segs.iter().enumerate() {
            let tag = if i == 0 { "L" } else { "S" };
            let pb = (seg + LAP_PER_LINE) / nsp as f64;
            m.push(mark(
                el,
                format!("{pre}{tag}1"),
                bd,
                nb * nsp * times,
                pb,
                "straight-bend",
            ));
            m.push(mark(
                el,
                format!("{pre}{tag}2"),
                12,
                2 * nsp * times,
                pb,
                "straight-bend",
            ));
            let nst = (seg / 0.175) as u32 + 1;
            m.push(mark(
                el,
                format!("{pre}{tag}3"),
                8,
                nst * times,
                stirrup_cut(depth),
                "stirrup",
            ));
        }
    }

    // Slabs.
    let mut slabs = Vec::new();
    if levels > 0 {
        slabs.push((slab_name, "S", slab_area, levels));
    }
    if !inputs.pitched_roof {
        slabs.push((ROOF_SLAB, "RS", GROSS_PER_FLOOR, 1));
    }
    for (el, pre, area, times) in slabs {
        let l1 = area / 0.15 * 1.15;
        let l2 = area / 0.20 * 1.15;
        let l3 = area / 0.15 * 0.55;
        m.push(mark(
            el,
            format!("{pre}1"),
            8,
            55 * times,
            l1 / 55.0,
            "straight",
        ));
        m.push(mark(
            el,
            format!("{pre}2"),
            8,
            50 * times,
            l2 / 50.0,
            "straight",
        ));
        m.push(mark(
            el,
            format!("{pre}3"),
            8,
            136 * times,
            l3 / 136.0,
            "crank",
        ));
    }

    if levels > 0 {
        m.push(mark(STAIR, "ST1".into(), 10, 19 * levels, 5.0, "crank"));
        m.push(mark(STAIR, "ST2".into(), 8, 40 * levels, 1.5, "straight"));
    }
    m
}

fn stirrup_cut_for(b: u32, d: u32) -> f64 {
    2.0 * ((b - 50) + (d - 50)) as f64 / 1000.0 + 0.15
}
