# Architecture

Sthapati has four crates. Data flows one way: the model describes the house,
the kernel keeps the plan geometry exact, the engineering crate turns members
into sizes, quantities and cost, and the app shows all of it.

```
sth-model ──► sth-kernel ──► sth-app
     │                         ▲
     └──► sth-engineering ─────┘
```

## sth-model

Plain data types and the sample house.

- `Pt`, `Rect`, `Wall`, `Room`, `Door`, `Window`, `Furniture`, `Stair`,
  `Column`, `Beam`, `Floor`.
- `ground_floor()` and `first_floor()` build the two floors of the sample
  house.
- `sample.rs` holds the sample's dimensions:
  - storey height 2.7 m, slab 125 mm, roof pitch 35°, overhang 300 mm;
  - the column grid on wall lines;
  - the beams.
- Tests check that every named room matches its design area, and that the
  footprint and columns are consistent.

## sth-kernel

The exact plan kernel. The API takes metres. Internally every point is snapped
to a 0.1 mm integer grid, so the predicates are exact integer arithmetic:

- `predicates`: `orient2d`, `incircle` and `segments_intersect`.
- `Plan`: a wall graph.
  - `add_wall` joins a new wall within `JOIN_TOLERANCE` (150 mm):
    - an end close to another wall's end snaps to it, giving an **L**;
    - an end landing on a wall gives a **T** and splits that wall;
    - crossing walls split each other, giving an **X**;
    - collinear overlapping walls merge.
  - A clean-up pass after every edit removes near-duplicates and new
    crossings created by rounding to the grid.
  - `move_end` and `remove_wall` re-join, and give back any split they had
    made.
  - `heal` closes small gaps, removes duplicate walls, and merges needless
    splits.
  - `rooms` finds the closed faces of the wall graph, measured to the wall
    faces with walls of real thickness. Stub walls inside a room are
    subtracted from its area.
  - `undo` and `redo` restore exact earlier states.
  - `hash` depends only on the geometry, not on ids or drawing order.
- `plan_from_floor` turns a model floor into a kernel plan.

Tests cover each join kind, healing, undo and redo, and the sample floors:
rooms plus wall bodies add up to the exact footprint, 85.68 m². A randomised
test runs add, move, remove and heal sequences and checks that the graph stays
planar and that undo is exact.

## sth-engineering

Preliminary structural sizing and the 5D take-off, written from the code
formulas.

- **Loads (IS 875):** slab self-weight, finishes, live load, walls and roof.
  Tributary areas per column.
- **Columns (IS 456 cl. 39.3, 26.5.3):**
  - Pu = 0.4 fck Ac + 0.67 fy Asc, reduced by 0.9 for minimum eccentricity;
  - at least 4 rods of 12 mm, and at least 0.8 % steel;
  - ring spacing min(least dimension, 16d, 300);
  - IS 13920 minimum width of 300 mm from 3 storeys.
- **Beams:** Mu,lim = 0.133 fck b d² for Fe500, and the steel area from the
  moment.
- **Slab:** two-way coefficients.
- **Footings:** sized from the soil's safe bearing value.
- **Bar bending schedule:** bar marks, steel per element and per diameter
  (d²/162 kg/m), and steel density.
- **Materials:**
  - M20 1:1.5:3 with a dry-volume factor of 1.54, and PCC 1:3:6;
  - bricks at 500/m³ + 5 %, mortar 1:6 and plaster 1:4;
  - grouped by phase, by component or by floor, with the same totals.
- **Cost:** line items, a 10 % contingency, and the cost per m² and per sq ft.
- **Display:** amounts in Indian number format (₹27,93,998 and ₹27.94 lakh).
- `DesignInputs::for_storeys(n)` redesigns the frame for 1 to 5 storeys. From
  4 storeys it uses M25 concrete.

## sth-app

An egui/eframe desktop app using the OpenGL (glow) backend.

- **Screens:** start, wizard, layouts, plan, 3D, structure, build plan, cost
  and checks.
- **Where the numbers come from:** every number on screen comes from the
  model, the kernel or the engineering crate. The app keeps two values of its
  own: the 8-task build schedule and the 150 mm door clearance used by the
  checks.
- **Screenshots:** `--screenshot DIR` renders every screen to PNG and quits,
  and is used for the images in `docs/screenshots`.
- **Two modes:** Simple mode uses plain words (pillar, rods, rings), and
  Advanced mode adds the engineering terms and tools.
