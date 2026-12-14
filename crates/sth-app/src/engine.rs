//! The app's link to the kernel and the engineering crate.
//!
//! Results are cached and rebuilt only when an input changes. A part of the
//! engine that is not built yet reports "not ready" instead of stopping the app.

use std::panic::{catch_unwind, AssertUnwindSafe};

use sth_engineering::{
    cost_estimate, design_sample, materials, CostEstimate, DesignInputs, GroupBy, MaterialRow,
    Rates, StructureResult,
};

/// Run `f`; a part of the engine that is not ready yet gives `None`.
pub fn guard<T>(f: impl FnOnce() -> T) -> Option<T> {
    catch_unwind(AssertUnwindSafe(f)).ok()
}

/// Install a panic hook that stays quiet for engine parts that are not ready
/// yet and keeps the normal report for every other panic.
pub fn install_quiet_hook() {
    let default = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        let msg = info
            .payload()
            .downcast_ref::<&str>()
            .map(|s| s.to_string())
            .or_else(|| info.payload().downcast_ref::<String>().cloned())
            .unwrap_or_default();
        if !msg.contains("not yet implemented") {
            default(info);
        }
    }));
}

pub struct Engine {
    pub inputs: DesignInputs,
    pub rates: Rates,
    pub structure: Option<StructureResult>,
    pub cost: Option<CostEstimate>,
    materials: [Option<Vec<MaterialRow>>; 3],
    dirty: bool,
    /// Time the last rebuild took, ms.
    pub last_ms: f64,
}

impl Default for Engine {
    fn default() -> Self {
        Self {
            inputs: DesignInputs::default(),
            rates: Rates::default(),
            structure: None,
            cost: None,
            materials: [None, None, None],
            dirty: true,
            last_ms: 0.0,
        }
    }
}

fn idx(by: GroupBy) -> usize {
    match by {
        GroupBy::Phase => 0,
        GroupBy::Component => 1,
        GroupBy::Floor => 2,
    }
}

impl Engine {
    pub fn mark_dirty(&mut self) {
        self.dirty = true;
    }

    /// Rebuild the structure, materials and cost if an input changed.
    pub fn refresh(&mut self) {
        if !self.dirty {
            return;
        }
        self.dirty = false;
        let t = std::time::Instant::now();
        let inputs = self.inputs.clone();
        self.structure = guard(|| design_sample(&inputs));
        self.cost = None;
        self.materials = [None, None, None];
        if let Some(s) = &self.structure {
            let rates = self.rates.clone();
            self.cost = guard(|| cost_estimate(s, &rates));
            for by in [GroupBy::Phase, GroupBy::Component, GroupBy::Floor] {
                self.materials[idx(by)] = guard(|| materials(s, &rates, by));
            }
        }
        self.last_ms = t.elapsed().as_secs_f64() * 1000.0;
    }

    pub fn materials(&self, by: GroupBy) -> Option<&[MaterialRow]> {
        self.materials[idx(by)].as_deref()
    }
}

/// "₹27,93,998"; plain digits if the engineering formatter is not ready.
pub fn inr(v: f64) -> String {
    match guard(|| sth_engineering::format_inr(v)) {
        Some(s) => format!("₹{s}"),
        None => format!("₹{v:.0}"),
    }
}

/// "₹27.94 lakh"
pub fn lakh(v: f64) -> String {
    guard(|| sth_engineering::format_lakh(v)).unwrap_or_else(|| format!("₹{:.2} lakh", v / 1e5))
}

/// Indian digit grouping for counts (bags, bricks): 47092 -> "47,092".
pub fn group(v: f64) -> String {
    guard(|| sth_engineering::format_inr(v)).unwrap_or_else(|| format!("{v:.0}"))
}
