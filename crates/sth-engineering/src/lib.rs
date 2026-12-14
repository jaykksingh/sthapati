//! Preliminary structural sizing (IS 456:2000, IS 875), bar bending schedule,
//! material takeoff by phase / component / floor, and the cost estimate.
//!
//! Results are preliminary sizing: they must be checked and signed by a
//! qualified structural engineer.

#[derive(Debug, Clone, PartialEq)]
pub struct DesignInputs {
    pub fck: f64,
    pub fy: f64,
    /// Safe bearing capacity of the soil, kN/m².
    pub sbc: f64,
    pub storeys: u32,
    /// Minimum interior column size (b, D) in mm, a user setting.
    pub min_interior_mm: (u32, u32),
    /// IS 13920 minimum column width of 300 mm (applied from 3 storeys).
    pub seismic_detailing: bool,
    /// true: light pitched roof (sample house); false: flat accessible RCC roof.
    pub pitched_roof: bool,
}

impl Default for DesignInputs {
    fn default() -> Self {
        Self {
            fck: 20.0,
            fy: 500.0,
            sbc: 150.0,
            storeys: 2,
            min_interior_mm: (230, 300),
            seismic_detailing: false,
            pitched_roof: true,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ColumnKind {
    Corner,
    Edge,
    Interior,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ColumnDesign {
    pub id: String,
    pub kind: ColumnKind,
    pub tributary_m2: f64,
    pub pu_kn: f64,
    pub b_mm: u32,
    pub d_mm: u32,
    pub bars: u32,
    pub bar_dia_mm: u32,
    pub tie_dia_mm: u32,
    pub tie_spacing_mm: u32,
    pub steel_pct: f64,
    pub capacity_kn: f64,
    pub footing_m: f64,
    /// One plain sentence, e.g. "Corner pillar: 230 × 230 mm, 4 rods of 12 mm, 8 mm rings every 175 mm".
    pub plain: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct BeamDesign {
    pub label: String,
    pub span_m: f64,
    pub b_mm: u32,
    pub d_mm: u32,
    pub wu_kn_m: f64,
    pub mu_knm: f64,
    pub mu_lim_knm: f64,
    pub ast_req_mm2: f64,
    pub bottom: String,
    pub top: String,
    pub stirrups: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct SlabDesign {
    pub thickness_mm: u32,
    pub wu_kn_m2: f64,
    pub mx_knm_per_m: f64,
    pub ast_req_mm2_per_m: f64,
    pub main: String,
    pub distribution: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct BarMark {
    pub member: String,
    pub mark: String,
    pub dia_mm: u32,
    pub count: u32,
    pub cut_length_m: f64,
    pub shape: String,
    pub weight_kg: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct StructureResult {
    pub columns: Vec<ColumnDesign>,
    pub beams: Vec<BeamDesign>,
    pub slab: SlabDesign,
    /// (element, concrete m³)
    pub concrete_m3: Vec<(String, f64)>,
    pub pcc_m3: f64,
    /// (element, steel kg incl. 10 % laps and wastage)
    pub steel_kg: Vec<(String, f64)>,
    /// (diameter mm, kg)
    pub steel_by_dia: Vec<(u32, f64)>,
    pub bbs: Vec<BarMark>,
}

impl StructureResult {
    pub fn steel_total_kg(&self) -> f64 {
        self.steel_kg.iter().map(|(_, k)| k).sum()
    }
}

/// Design the sample house's frame (Maple Row House) for the given inputs.
pub fn design_sample(inputs: &DesignInputs) -> StructureResult {
    let _ = inputs;
    todo!()
}

#[derive(Debug, Clone, PartialEq)]
pub struct Rates {
    pub cement_bag: f64,
    pub sand_m3: f64,
    pub aggregate_m3: f64,
    pub steel_kg: f64,
    pub brick: f64,
}

impl Default for Rates {
    fn default() -> Self {
        Self {
            cement_bag: 420.0,
            sand_m3: 2100.0,
            aggregate_m3: 1900.0,
            steel_kg: 68.0,
            brick: 10.0,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct MaterialRow {
    pub group: String,
    /// e.g. "W1–W2" for phases, empty otherwise.
    pub weeks: String,
    pub cement_bags: f64,
    pub sand_m3: f64,
    pub aggregate_m3: f64,
    pub steel_kg: f64,
    pub bricks: f64,
    pub amount_inr: f64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GroupBy {
    Phase,
    Component,
    Floor,
}

pub fn materials(s: &StructureResult, rates: &Rates, by: GroupBy) -> Vec<MaterialRow> {
    let _ = (s, rates, by);
    todo!()
}

#[derive(Debug, Clone, PartialEq)]
pub struct CostLine {
    pub item: String,
    pub quantity: String,
    pub rate: String,
    pub amount_inr: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct CostEstimate {
    pub lines: Vec<CostLine>,
    pub subtotal: f64,
    pub contingency: f64,
    pub total: f64,
    pub per_m2: f64,
    pub per_sqft: f64,
}

pub fn cost_estimate(s: &StructureResult, rates: &Rates) -> CostEstimate {
    let _ = (s, rates);
    todo!()
}

/// Indian digit grouping: 2793998 -> "27,93,998".
pub fn format_inr(v: f64) -> String {
    let _ = v;
    todo!()
}

/// 2793998 -> "₹27.94 lakh".
pub fn format_lakh(v: f64) -> String {
    let _ = v;
    todo!()
}
