# Parametric Craft: Building Physical Parts in Ecky

Most CAD tutorials start by asking you to click forty toolbar buttons to draw a single rectangle. When a screw size changes two weeks later, half the sketch constraints turn red and you start over.

Ecky takes the opposite view. A physical part is a small, readable program. Dimensions are named bindings. Clearances are explicit formulas rather than silent mouse drags. Repeated geometry is a loop, and physical invariants—that a bracket stays one solid, that a lid clears its container, that moving links remain separate—live right beside the geometry as executable `verify` clauses.

This book walks through eight real, printable, functional objects in order of geometric sophistication. Each chapter starts from a physical problem on a desk or in a workshop, explains the spatial mental model first, builds the `.ecky` source piece by piece, and ends with deliberate experiments to prove that your parameters actually control the design.

### What you will build

1. **Weighted Desk Cable Comb** — solids, right-handed Z-up axes, `:align`, boolean overlap, and repeated cutters.
2. **Valet Catchall Tray & Lipped Lid** — 2D sketches, offsets, hollowing, fillets and chamfers, and named fit clearances.
3. **Fluted Pour-Over Coffee Dripper & Collar** — `revolve`, `loft`, cubic Bézier `sweep`, torus rims, and radial ribs.
4. **Modular Desk Caddy** — reusable `define-component` modules, typed `ports`, right-handed `frame` mating via `place-component`, and exact Cairn packages.
5. **Knurled Threaded Filter Case** — printable trapezoidal `thread` pairs, radial grip flutes, and fast 12-minute calibration coupons.
6. **Print-in-Place Articulated Cable Chain** — captive ball-and-socket kinematics, swept yaw windows, `clip-plane` bed flats, and `bed-contact-area-ratio` verification.
7. **Voronoi Lantern & Fluted Diffuser** — `sampled-radial-loft`, exact bounded `voronoi-cell` cutouts, deterministic seeds, and embossed text.
8. **Gusseted Cantilever Shelf Bracket** — semantic `feature` declarations, mounting slots, `tag-face` selectors, authored linear-static FEM `analysis`, and CLI/3MF production export.

### Conventions used throughout this book

- **Units:** millimetres (`mm`) for lengths and degrees (`deg`) for geometric rotations. Suffixed literals such as `12mm` or `90deg` convert into those base units; trigonometric functions (`sin`, `cos`, `atan2`) expect radians, so convert angles with `deg->rad` and `rad->deg`.
- **Coordinate frame:** right-handed Z-up, matching a 3D printer build plate. `+X` runs right, `+Y` runs away from you, and `+Z` rises vertically off the bed (`Z = 0`).
- **Source & renders:** every illustration in this book is rendered directly from the accompanying `.ecky` source through Ecky's native Direct OCCT kernel. Every complete file can be downloaded, compiled with `ecky check`, opened in the desktop workbench, and exported to STL or STEP.
- **Physical truth:** a clean compile and watertight mesh are necessary, never sufficient. Filament shrinkage, nozzle width, and layer adhesion vary by printer. Whenever a chapter introduces a mechanical fit, print its small calibration coupon before committing to a multi-hour build.
