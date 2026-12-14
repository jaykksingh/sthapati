# Sthapati

Sthapati (Sanskrit for *architect*) is a desktop app for designing a house,
from the plot to the cost estimate. It is meant for home owners and small
builders with basic computer skills, not only architects. You draw or edit the
plan, and the app shows:

- the house in 3D;
- pillar, beam and rod sizes;
- the materials, by construction phase;
- the cost.

It is built on a design kernel written from scratch in Rust.

![Plan view of the sample house](docs/screenshots/04-plan-ground.png)

## What works today

The app runs end to end on a built-in sample house, the *Maple Row House*: a
3 BHK house with a ground floor and one upper floor, on a 10.2 × 8.4 m
footprint.

| Screen | What it does |
| --- | --- |
| Start | Guided start, open the sample, recent homes |
| Wizard | Five steps: plot, floors, rooms, budget, style |
| Layouts | The sample as a full model, with two more layouts as labelled sketches |
| Plan | Walls, rooms with areas, doors and swings, windows, stair, furniture, pillars and beams, and dimensions. You can pan, zoom and inspect rooms. **Draw a wall** goes through the kernel: the new wall joins at T-junctions on its own, the kernel finds the new room, and Undo and Redo give back exact states. |
| 3D | Isometric view with floor and roof switches |
| Structure | Pillar, beam and slab sizes in plain words, with a **How many floors?** stepper from 1 to 5 and a choice of roof and concrete grade. Details show the steel by rod size and the concrete. |
| Build plan (4D) | Week-by-week chart with a slider that shows which parts are built |
| Cost (5D) | Estimate with editable rates. Materials can be grouped by phase, part of the house or floor. |
| Checks | Three door clashes found from the geometry, each with a one-click fix that can be undone |
| Advanced | Tool palette and status bar for experienced users |

Pillar, beam and rod sizes are preliminary sizing to IS 456:2000. **They must
be checked and signed by a qualified structural engineer.**

### Numbers for the sample house

The engineering crate computes these, and its tests lock them in:

| Item | Result |
| --- | --- |
| Pillars | 230 × 230 mm with 4 rods of 12 mm, and 8 mm rings every 175 mm. The two inner pillars are 230 × 300 mm with 6 rods of 12 mm. |
| Beams | 230 × 500 mm with 3 × 16 mm rods over spans longer than 4 m, and 230 × 380 mm with 3 × 12 mm rods elsewhere |
| Slab | 125 mm with 8 mm rods at 150 and 200 mm |
| Steel | 3,117 kg in total, broken down by element and by diameter; bar bending schedule of 24 marks |
| Concrete | 37.25 m³ of RCC and 1.75 m³ of PCC |
| Materials | 503 bags of cement, 47,092 bricks |
| Cost | ₹27.94 lakh in total (₹1,514 per sq ft), using the sample rates |

All rates are sample values that the user edits. No real price data is
included.

## How to run it

You need Rust 1.87 or later. On Linux the window uses the system's X11 or
Wayland and OpenGL libraries.

```sh
cargo run --release -p sth-app            # open the app
cargo test --workspace                    # 42 tests
cargo run --release -p sth-app -- --screenshot docs/screenshots   # save every screen and quit
```

To try it, choose **Open the sample** on the start screen. Then:

1. On the Plan tab, choose **Draw a wall**.
2. Open the Structure tab and change the number of floors.
3. Open the Cost tab, or Checks to see and apply the three fixes.

## Layout

| Crate | What it holds |
| --- | --- |
| `sth-model` | Building model types and the sample house (walls, rooms, doors, windows, furniture, stair, column grid, beams) |
| `sth-kernel` | Exact plan kernel: integer-exact predicates on a 0.1 mm grid, and a wall graph with automatic L, T and X joins, collinear merge, healing, room detection, undo/redo and an order-independent hash |
| `sth-engineering` | Loads, column, beam and slab design to IS 456 and IS 875, footings, bar bending schedule, material takeoff, and the cost estimate in Indian number format |
| `sth-app` | The desktop app (egui/eframe, OpenGL) |

The kernel and the engineering crates use no outside crates. See
[docs/ARCHITECTURE.md](docs/ARCHITECTURE.md) for how the parts fit together.

## Current limits

- The structural and material calculations work on the sample house's column
  grid and members. Designing any house the user draws is the next step.
- The wizard and the two extra layouts are a guided path to the sample. The
  layout generator is not built yet.
- The 3D view is an isometric drawing, not yet a solid model with openings
  cut.
- Blank plot, DXF import and export, and most Advanced tools are shown but
  not enabled.

## Licence

MIT. See [LICENSE](LICENSE).
