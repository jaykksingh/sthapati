# Roadmap

## What exists now

- **Desktop app:** every screen runs on the sample house. These are start,
  wizard, layouts, plan, 3D, structure, build plan, cost and checks.
- **Exact kernel:** integer-exact predicates and a wall graph that joins
  walls on its own (L, T, X, merge). It also heals plans, detects rooms, and
  has exact undo and redo.
- **Engineering:** preliminary IS 456 sizing for the sample frame from 1 to 5
  storeys. It also produces the bar bending schedule, the materials by phase,
  component and floor, and the cost estimate.
- **Tests:** 42. `cargo fmt` and `cargo clippy -D warnings` are clean.

## Next phase: the kernel at scale

The goal is to make the wall kernel hold on any plan a user can draw, not
only the sample, and to drive more of the plan editor through it.

**Scope**

- An exact rational-arithmetic reference checker for `orient2d`, `incircle`
  and segment intersection that works on the raw, unsnapped f64 inputs, not on
  the 0.1 mm grid points the kernel uses.
- Tests of the snapping itself:
  - every snapped point lies within 0.05 mm of its input;
  - snapping never flips an orientation that the raw inputs decide by more
    than the snap error;
  - snapping never creates a crossing;
  - snapping never merges walls that the raw geometry keeps further apart
    than the join tolerance.
- Mitred joints for walls of mixed thickness, and joints where three or more
  walls meet at one point.
- Wall outlines as simple polygons. Room detection that is updated
  incrementally after each edit.
- A generator of random wall networks for property tests. Each network has
  random angles, thicknesses from 100 to 400 mm, and wall ends that nearly
  touch.
- A snapping engine with a spatial index, for ends, midpoints, wall faces and
  grid.
- The plan editor drives these edits through the kernel: moving a room edge,
  dragging a wall end, and deleting a wall.

**Done when**

- Zero wrong signs on 10 million random and near-degenerate orientation and
  in-circle tests on raw inputs, compared with the rational checker. Any case
  that snapping decides differently from the raw inputs must be within the
  snap error, and is counted and reported.
- The snapping properties hold on every generated network.
- On 10,000 generated wall networks:
  - every wall outline is a simple polygon;
  - outlines never overlap;
  - Euler's formula holds for the wall graph;
  - rooms and their areas match the exact checker to 1e-9 m².
- 100,000 random edit sequences, followed by a full undo, return the model to
  the identical hash. Redo returns the edited hash.
- `cargo test`, `cargo fmt --check` and `cargo clippy -D warnings` are clean.
