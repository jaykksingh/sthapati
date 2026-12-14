//! Pins the sample house design to the numbers published in the design spec
//! (structure, steel, materials by phase and the 5D cost).

use sth_engineering::*;

fn sample() -> StructureResult {
    design_sample(&DesignInputs::default())
}

/// Rounds the way the published tables were printed (`{:.1}`), which
/// matters for values that sit on a half, such as 7.85.
fn r1(v: f64) -> f64 {
    format!("{v:.1}").parse().unwrap()
}

fn r2(v: f64) -> f64 {
    format!("{v:.2}").parse().unwrap()
}

fn get(rows: &[(String, f64)], key: &str) -> f64 {
    rows.iter()
        .find(|(k, _)| k == key)
        .unwrap_or_else(|| panic!("no row {key}"))
        .1
}

#[test]
fn column_loads_sizes_and_footings() {
    let s = sample();
    // id, kind, Pu kN, b, D, bars, dia, footing m
    let expected = [
        ("C1", ColumnKind::Corner, 206.1, 230, 230, 4, 12, 1.2),
        ("C2", ColumnKind::Edge, 336.3, 230, 230, 4, 12, 1.4),
        ("C3", ColumnKind::Corner, 292.3, 230, 230, 4, 12, 1.3),
        ("C4", ColumnKind::Edge, 230.9, 230, 230, 4, 12, 1.2),
        ("C5", ColumnKind::Interior, 317.7, 230, 300, 6, 12, 1.3),
        ("C6", ColumnKind::Edge, 307.0, 230, 230, 4, 12, 1.3),
        ("C7", ColumnKind::Edge, 172.4, 230, 230, 4, 12, 1.2),
        ("C8", ColumnKind::Interior, 244.4, 230, 300, 6, 12, 1.2),
        ("C9", ColumnKind::Edge, 230.8, 230, 230, 4, 12, 1.2),
        ("C10", ColumnKind::Corner, 147.6, 230, 230, 4, 12, 1.2),
        ("C11", ColumnKind::Edge, 263.0, 230, 230, 4, 12, 1.2),
        ("C12", ColumnKind::Corner, 216.1, 230, 230, 4, 12, 1.2),
    ];
    assert_eq!(s.columns.len(), expected.len());
    for (c, e) in s.columns.iter().zip(expected) {
        assert_eq!(c.id, e.0);
        assert_eq!(c.kind, e.1, "{}", c.id);
        assert_eq!(r1(c.pu_kn), e.2, "{} Pu", c.id);
        assert_eq!((c.b_mm, c.d_mm), (e.3, e.4), "{} size", c.id);
        assert_eq!((c.bars, c.bar_dia_mm), (e.5, e.6), "{} bars", c.id);
        assert_eq!(c.footing_m, e.7, "{} footing", c.id);
        assert_eq!((c.tie_dia_mm, c.tie_spacing_mm), (8, 175), "{} ties", c.id);
        assert!(c.capacity_kn >= c.pu_kn, "{} capacity", c.id);
    }
    let c1 = &s.columns[0];
    assert_eq!(r1(c1.capacity_kn), 514.0);
    assert_eq!(r2(c1.steel_pct), 0.86);
    assert_eq!(
        c1.plain,
        "Corner pillar: 230 × 230 mm, 4 rods of 12 mm, 8 mm rings every 175 mm"
    );
    let c5 = &s.columns[4];
    assert_eq!(r2(c5.tributary_m2), 15.21);
    assert_eq!(r1(c5.capacity_kn), 696.5);
    assert_eq!(r2(c5.steel_pct), 0.98);
}

#[test]
fn beams_and_slab() {
    let s = sample();
    let long = &s.beams[0];
    assert_eq!(r2(long.span_m), 5.48);
    assert_eq!((long.b_mm, long.d_mm), (230, 500));
    assert_eq!(r1(long.wu_kn_m), 39.5);
    assert_eq!(r1(long.mu_knm), 118.6);
    assert_eq!(r1(long.mu_lim_knm), 128.9);
    assert_eq!(long.ast_req_mm2.round(), 594.0);
    assert_eq!(long.bottom, "3 × 16 mm");
    assert_eq!(long.top, "2 × 12 mm");

    let short = &s.beams[1];
    assert_eq!(short.span_m, 3.0);
    assert_eq!((short.b_mm, short.d_mm), (230, 380));
    assert_eq!(r1(short.mu_knm), 35.5);
    assert_eq!(r1(short.mu_lim_knm), 70.3);
    assert_eq!(short.ast_req_mm2.round(), 241.0);
    assert_eq!(short.bottom, "3 × 12 mm");

    assert_eq!(s.slab.thickness_mm, 125);
    assert_eq!(r2(s.slab.wu_kn_m2), 9.19);
    assert_eq!(r2(s.slab.mx_knm_per_m), 9.43);
    assert_eq!(s.slab.ast_req_mm2_per_m.round(), 215.0);
    assert_eq!(s.slab.main, "8 @ 150 short span (335 mm²/m)");
    assert_eq!(s.slab.distribution, "8 @ 200 long span (251 mm²/m)");
}

#[test]
fn concrete_steel_and_density() {
    let s = sample();
    let conc = [
        ("Footings", 5.56, 169.0, 30.0),
        ("Columns", 4.67, 577.0, 124.0),
        ("Plinth beams", 4.16, 481.0, 116.0),
        ("Floor beams", 6.70, 700.0, 104.0),
        ("Ring beams", 4.16, 481.0, 116.0),
        ("First-floor slab", 10.40, 618.0, 59.0),
        ("Stair", 1.60, 91.0, 57.0),
    ];
    let names: Vec<&str> = s.concrete_m3.iter().map(|(n, _)| n.as_str()).collect();
    assert_eq!(names, conc.map(|c| c.0));
    for (el, v, kg, dens) in conc {
        assert_eq!(r2(get(&s.concrete_m3, el)), v, "{el} m³");
        assert_eq!(get(&s.steel_kg, el), kg, "{el} kg");
        assert_eq!(s.steel_density(el).unwrap().round(), dens, "{el} kg/m³");
    }
    assert_eq!(r2(s.concrete_total_m3()), 37.25);
    assert_eq!(r2(s.pcc_m3), 1.75);
    assert_eq!(s.steel_total_kg(), 3117.0);
    assert_eq!((s.steel_total_kg() / s.concrete_total_m3()).round(), 84.0);
    assert_eq!(
        s.steel_by_dia,
        vec![(8, 1349.0), (10, 234.0), (12, 1308.0), (16, 227.0)]
    );
}

#[test]
fn bar_bending_schedule() {
    let s = sample();
    assert_eq!(s.bbs.len(), 24);
    let marks: Vec<&str> = s.bbs.iter().map(|m| m.mark.as_str()).collect();
    assert_eq!(
        marks,
        [
            "C-A1", "C-A2", "C-B1", "C-B2", "F-A", "F-B", "F-C", "PB1", "PB2", "PB3", "RB1", "RB2",
            "RB3", "FBL1", "FBL2", "FBL3", "FBS1", "FBS2", "FBS3", "S1", "S2", "S3", "ST1", "ST2"
        ]
    );
    let find = |m: &str| s.bbs.iter().find(|b| b.mark == m).unwrap();
    let ca1 = find("C-A1");
    assert_eq!((ca1.dia_mm, ca1.count, ca1.cut_length_m), (12, 40, 7.6));
    assert_eq!(r1(ca1.weight_kg), 270.2);
    let ca2 = find("C-A2");
    assert_eq!((ca2.dia_mm, ca2.count, ca2.cut_length_m), (8, 410, 0.87));
    assert_eq!(ca2.shape, "ring");
    let fa = find("F-A");
    assert_eq!((fa.dia_mm, fa.count, fa.cut_length_m), (10, 144, 1.1));
    let pb1 = find("PB1");
    assert_eq!((pb1.count, r2(pb1.cut_length_m)), (51, 3.97));
    let fbl1 = find("FBL1");
    assert_eq!((fbl1.dia_mm, fbl1.count), (16, 21));
    assert_eq!(r1(fbl1.weight_kg), 206.5);
    let fbs3 = find("FBS3");
    assert_eq!((fbs3.count, r2(fbs3.cut_length_m)), (165, 1.17));
    assert_eq!(r1(find("S1").weight_kg), 252.0);
    assert_eq!(r1(find("ST1").weight_kg), 58.6);
    // Net bar weight plus the 10 % allowance gives the steel total.
    assert_eq!(r1(s.bbs_net_kg()), 2834.0);
    assert!((s.bbs_net_kg() * 1.10 - s.steel_total_kg()).abs() < 2.0);
}

#[test]
fn materials_by_phase_match_the_published_table() {
    let s = sample();
    let rows = materials(&s, &Rates::default(), GroupBy::Phase);
    // group, weeks, cement bags, sand, aggregate, steel, bricks, amount
    let expected = [
        (
            "Site and foundations",
            "W1–W2",
            101.0,
            6.7,
            10.7,
            786.0,
            2695.0,
            157277.0,
        ),
        (
            "Ground-floor frame and walls",
            "W3–W5",
            67.0,
            11.6,
            1.5,
            223.0,
            22199.0,
            292389.0,
        ),
        (
            "First-floor slab",
            "W6",
            151.0,
            7.8,
            15.7,
            1409.0,
            0.0,
            205486.0,
        ),
        (
            "First-floor frame and walls",
            "W7–W8",
            66.0,
            11.6,
            1.5,
            218.0,
            22199.0,
            291913.0,
        ),
        ("Roof", "W9–W10", 34.0, 1.8, 3.5, 481.0, 0.0, 57105.0),
        ("Finishes", "W12–W14", 84.0, 11.6, 0.0, 0.0, 0.0, 59690.0),
    ];
    assert_eq!(rows.len(), expected.len());
    for (r, e) in rows.iter().zip(expected) {
        assert_eq!((r.group.as_str(), r.weeks.as_str()), (e.0, e.1));
        assert_eq!(r.cement_bags.round(), e.2, "{} cement", e.0);
        assert_eq!(r1(r.sand_m3), e.3, "{} sand", e.0);
        assert_eq!(r1(r.aggregate_m3), e.4, "{} aggregate", e.0);
        assert_eq!(r.steel_kg.round(), e.5, "{} steel", e.0);
        assert_eq!(r.bricks.round(), e.6, "{} bricks", e.0);
        assert_eq!(r.amount_inr.round(), e.7, "{} amount", e.0);
    }
    let sum = |f: fn(&MaterialRow) -> f64| rows.iter().map(f).sum::<f64>();
    assert_eq!(sum(|r| r.cement_bags).round(), 503.0);
    assert_eq!(r1(sum(|r| r.sand_m3)), 51.1);
    assert_eq!(r1(sum(|r| r.aggregate_m3)), 32.9);
    assert_eq!(sum(|r| r.steel_kg).round(), 3117.0);
    assert_eq!(sum(|r| r.bricks).round(), 47092.0);
    assert_eq!(sum(|r| r.amount_inr).round(), 1063860.0);
}

#[test]
fn every_grouping_has_the_same_totals() {
    let s = sample();
    let rates = Rates::default();
    let total = |by| {
        let rows = materials(&s, &rates, by);
        (
            rows.iter().map(|r| r.amount_inr).sum::<f64>(),
            rows.iter().map(|r| r.steel_kg).sum::<f64>(),
            rows.iter().map(|r| r.cement_bags).sum::<f64>(),
        )
    };
    let phase = total(GroupBy::Phase);
    for by in [GroupBy::Component, GroupBy::Floor] {
        let t = total(by);
        assert!((t.0 - phase.0).abs() < 1e-6, "{by:?} amount");
        assert!((t.1 - phase.1).abs() < 1e-6, "{by:?} steel");
        assert!((t.2 - phase.2).abs() < 1e-6, "{by:?} cement");
    }
    let comp = materials(&s, &rates, GroupBy::Component);
    assert_eq!(comp.len(), 13);
    assert_eq!(comp[0].group, "PCC under footings");
    let floors: Vec<String> = materials(&s, &rates, GroupBy::Floor)
        .into_iter()
        .map(|r| r.group)
        .collect();
    assert_eq!(
        floors,
        ["Foundations", "Ground floor", "First floor", "Roof"]
    );
}

#[test]
fn rates_change_the_amounts() {
    let s = sample();
    let base = materials(&s, &Rates::default(), GroupBy::Phase);
    let dearer = Rates {
        steel_kg: 78.0,
        ..Rates::default()
    };
    let rows = materials(&s, &dearer, GroupBy::Phase);
    let diff: f64 = rows
        .iter()
        .zip(&base)
        .map(|(a, b)| a.amount_inr - b.amount_inr)
        .sum();
    assert_eq!(diff.round(), 31170.0); // 3,117 kg × ₹10
}

#[test]
fn cost_estimate_matches_the_published_table() {
    let s = sample();
    let c = cost_estimate(&s, &Rates::default());
    let expected = [
        ("Structure, masonry and plaster materials", "", 1063860.0),
        ("Roof (steel truss and tiles)", "112.6 m²", 163270.0),
        ("Windows", "12 no.", 174000.0),
        ("Doors (main doors)", "9 no.", 99000.0),
        ("Floor finishes (vitrified tiles)", "111.1 m²", 122210.0),
        ("Paint (internal and external)", "638.5 m²", 60658.0),
        ("Electrical and plumbing", "171.4 m²", 214250.0),
        ("Labour (all trades)", "171.4 m²", 642750.0),
    ];
    assert_eq!(c.lines.len(), expected.len());
    for (l, e) in c.lines.iter().zip(expected) {
        assert_eq!((l.item.as_str(), l.quantity.as_str()), (e.0, e.1));
        assert_eq!(l.amount_inr, e.2, "{}", e.0);
    }
    assert_eq!(c.lines[1].rate, "1,450 / m²");
    assert_eq!(c.lines[2].rate, "14,500 each");
    assert_eq!(c.subtotal, 2539998.0);
    assert_eq!(c.contingency, 254000.0);
    assert_eq!(c.total, 2793998.0);
    assert_eq!(c.per_m2.round(), 16301.0);
    assert_eq!(c.per_sqft.round(), 1514.0);
    assert_eq!(format_inr(c.total), "27,93,998");
    assert_eq!(format_lakh(c.total), "₹27.94 lakh");
}

#[test]
fn indian_number_format() {
    assert_eq!(format_inr(0.0), "0");
    assert_eq!(format_inr(999.4), "999");
    assert_eq!(format_inr(1000.0), "1,000");
    assert_eq!(format_inr(99999.0), "99,999");
    assert_eq!(format_inr(100000.0), "1,00,000");
    assert_eq!(format_inr(1063860.0), "10,63,860");
    assert_eq!(format_inr(123456789.0), "12,34,56,789");
    assert_eq!(format_inr(-254000.0), "-2,54,000");
    assert_eq!(format_lakh(2793998.0), "₹27.94 lakh");
    assert_eq!(format_lakh(45000.0), "₹45,000");
    assert_eq!(format_lakh(12500000.0), "₹1.25 crore");
}

#[test]
fn sizes_follow_the_number_of_storeys() {
    // storeys, C5 (b, D, bars, dia, ties), C2 (b, D, bars, dia), C5 footing
    let expected = [
        (1, (230, 300, 6, 12, 175), (230, 230, 4, 12), 1.2),
        (2, (230, 300, 6, 12, 175), (230, 230, 4, 12), 1.5),
        (3, (300, 300, 4, 16, 250), (300, 300, 4, 16), 1.8),
        (4, (300, 300, 4, 16, 250), (300, 300, 4, 16), 2.1),
        (5, (300, 300, 6, 16, 250), (300, 300, 6, 16), 2.4),
    ];
    let mut last_pu = 0.0;
    for (n, c5e, c2e, foot) in expected {
        let inputs = DesignInputs::for_storeys(n);
        assert_eq!(inputs.fck, if n >= 4 { 25.0 } else { 20.0 });
        let s = design_sample(&inputs);
        let (c5, c2) = (&s.columns[4], &s.columns[1]);
        assert_eq!(
            (c5.b_mm, c5.d_mm, c5.bars, c5.bar_dia_mm, c5.tie_spacing_mm),
            c5e,
            "C5 at {n} storeys"
        );
        assert_eq!(
            (c2.b_mm, c2.d_mm, c2.bars, c2.bar_dia_mm),
            c2e,
            "C2 at {n} storeys"
        );
        assert_eq!(c5.footing_m, foot, "C5 footing at {n} storeys");
        assert!(c5.pu_kn > last_pu);
        last_pu = c5.pu_kn;
        for c in &s.columns {
            assert!(c.capacity_kn >= c.pu_kn, "{} at {n} storeys", c.id);
            assert!(c.steel_pct >= 0.8 && c.steel_pct <= 4.0);
            assert!(c.bars >= 4 && c.bar_dia_mm >= 12);
            if n >= 3 {
                assert!(c.b_mm.min(c.d_mm) >= 300, "IS 13920 width at {n} storeys");
            }
        }
        // Every grouping still adds up, and the cost grows with the house.
        let rates = Rates::default();
        let p: f64 = materials(&s, &rates, GroupBy::Phase)
            .iter()
            .map(|r| r.amount_inr)
            .sum();
        let f: f64 = materials(&s, &rates, GroupBy::Floor)
            .iter()
            .map(|r| r.amount_inr)
            .sum();
        assert!((p - f).abs() < 1e-6);
        let c = cost_estimate(&s, &rates);
        assert_eq!(c.lines[0].amount_inr, p.round());
    }
}

#[test]
fn three_storey_build_plan() {
    let s = design_sample(&DesignInputs::for_storeys(3));
    let rows = materials(&s, &Rates::default(), GroupBy::Phase);
    let plan: Vec<(&str, &str)> = rows
        .iter()
        .map(|r| (r.group.as_str(), r.weeks.as_str()))
        .collect();
    assert_eq!(
        plan,
        [
            ("Site and foundations", "W1–W2"),
            ("Ground-floor frame and walls", "W3–W5"),
            ("First-floor slab", "W6"),
            ("First-floor frame and walls", "W7–W8"),
            ("Second-floor slab", "W9"),
            ("Second-floor frame and walls", "W10–W11"),
            ("Roof", "W12–W13"),
            ("Finishes", "W15–W17"),
        ]
    );
    assert!(s.concrete_m3.iter().any(|(n, _)| n == "Roof slab"));
    assert!(s.concrete_m3.iter().any(|(n, _)| n == "Floor slabs"));
}

#[test]
fn seismic_setting_widens_columns() {
    let inputs = DesignInputs {
        seismic_detailing: true,
        ..DesignInputs::default()
    };
    let s = design_sample(&inputs);
    assert!(s.columns.iter().all(|c| c.b_mm.min(c.d_mm) >= 300));
}

#[test]
fn soft_soil_needs_bigger_footings() {
    let soft = DesignInputs {
        sbc: 100.0,
        ..DesignInputs::default()
    };
    let a = design_sample(&DesignInputs::default());
    let b = design_sample(&soft);
    for (x, y) in a.columns.iter().zip(&b.columns) {
        assert!(y.footing_m >= x.footing_m);
    }
    assert!(b.columns[1].footing_m > a.columns[1].footing_m);
}
