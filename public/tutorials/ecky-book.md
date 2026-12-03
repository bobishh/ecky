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

## Chapter 1: Solids, Axes, and Overlap

Every desk accumulates three or four USB cables that slide behind the table the moment you unplug a laptop. A weighted cable comb solves the problem cleanly: a low plinth that sits flat on the desk, an upper block cut with keyhole channels slightly narrower at the mouth than the cable jacket, and a raised rear lip that keeps connectors from tipping backward.

It is also the ideal first parametric part. There are no curved lofts or complex assemblies yet—just boxes, cylinders, transforms, booleans, and one loop—yet every habit you build here carries directly into multi-part mechanisms later in the book.

![Studio render of the Weighted Desk Cable Comb showing its beveled plinth, rear lip, and five keyhole cable channels](/docs/assets/craft/6ee1caa47860-01-cable-comb.png)

### Think in print-bed coordinates {#axes-and-origin}

Before writing a single primitive, anchor the coordinate system in your head. Imagine standing in front of a 3D printer build plate:

- **+X** runs left to right across the bed.
- **+Y** runs away from you toward the rear of the bed.
- **+Z** rises straight up from the build plate (`Z = 0`).

In Ecky, solid primitives follow a predictable default alignment: `(box w d h)` and `(cylinder r h)` center themselves on X and Y, while resting their bottom face flat on `Z = 0`. That default matches how parts print—most solids grow upward from the bed. When you want a different anchor, pass `:align '(x y z)` where each axis is `min`, `center`, or `max`.

![Diagram of right-handed Z-up print-bed axes, :align options along one axis, and boolean overlap versus coplanar touching](/docs/assets/diagrams/68d3fbc720bd-axes-and-alignment.svg)

> **Design rule:** Always ask two questions before calling `union` or `difference`. First: do two joined solids actually share volume, or do their faces merely kiss? Coplanar kissing faces are numerically fragile and often leave two disconnected shells. Second: does every cutter overshoot the surface it pierces? Extending a cutter 1 mm past a face prevents paper-thin zero-thickness skins.

### Derive dimensions from physical inputs {#parametric-inputs}

A sloppy CAD file hardcodes the total width of the comb as `80mm`, then hardcodes five slots at `-30, -15, 0, 15, 30`. The moment you need a seven-slot comb for a thicker braided power cord, every coordinate has to be recomputed by hand.

Instead, expose the physical questions in `(params ...)`, and let `(let* ...)` derive every dependent dimension in sequence:

```scheme
(params
  (number slot_count 5 :label "Cable slots" :min 3 :max 8 :step 1)
  (number cable_diameter 5.5mm :label "Cable diameter" :min 3.5 :max 8.5 :step 0.5)
  (number slot_pitch 15mm :label "Slot pitch" :min 11 :max 22 :step 1)
  (number body_height 18mm :label "Body height" :min 12 :max 26 :step 1))
```

Inside `part cable_comb`, `let*` evaluates each binding from top to bottom, so later rules can reference earlier ones:

```scheme
(let* ((end_margin 10mm)
       (body_width (+ (* (- slot_count 1) slot_pitch) (* end_margin 2)))
       (mouth_gap (* cable_diameter 0.78))
       (channel_r (/ (+ cable_diameter 0.6mm) 2)))
  ...)
```

Look closely at those two derived rules for the cable slot:

- `mouth_gap` is 78% of `cable_diameter`. A soft PVC or braided cable compresses slightly as you press it straight down through the narrow mouth.
- `channel_r` is half of `(cable_diameter + 0.6mm)`. Once past the mouth, the cable relaxes inside a round bore with 0.3 mm of breathing room per side so it slides smoothly without pinching.

When you adjust `cable_diameter` in the workbench controls, both the retention pinch and the resting bore scale together.

Reference: [params](/docs/params-and-controls/#params), [box](/docs/primitive-solids-and-sketches/#box), [cylinder](/docs/primitive-solids-and-sketches/#cylinder).

### Stack overlapping solids, then dress the edges {#stacking-and-overlap}

The comb body consists of three stacked tiers: a wide `base_plinth` (5 mm tall), a slightly inset `upper_block`, and a raised `rear_lip`. Notice the Z coordinates where they meet:

```scheme
(base_plinth
  (extrude (rounded-rect body_width body_depth 4mm) base_height))
(upper_block
  (translate 0 1mm (- base_height 1mm)
    (extrude (rounded-rect (- body_width 4mm) (- body_depth 4mm) 3mm)
      (+ (- body_height base_height) 1mm))))
(rear_lip
  (translate 0 (- (/ body_depth 2) 4mm) (- body_height 1mm)
    (extrude (rounded-rect (- body_width 8mm) 5mm 2mm) 4mm)))
```

`upper_block` starts at `(- base_height 1mm)` and adds that `1mm` back to its extrusion height. `rear_lip` similarly sinks `1mm` into `upper_block`. Every tier penetrates its neighbor by a full millimetre before `union` fuses them, guaranteeing a single clean B-Rep solid.

Wrapping the union in `(chamfer 1.2mm :edges "bottom" ...)` breaks the sharp lower edge around the entire base perimeter. On a 3D printer, a small bottom chamfer eliminates "elephant's foot" flaring on the first layer and makes the part feel machined rather than raw off the plate.

Reference: [union](/docs/booleans-and-transforms/#union), [translate](/docs/booleans-and-transforms/#translate), [chamfer](/docs/extrusion-paths-and-surfaces/#chamfer).

### Repeat one keyhole cutter across the comb {#repeat-union}

Never copy and paste five identical cutters. Use `repeat-union` to iterate an index `i` from `0` to `slot_count - 1`, center the pattern around `X = 0`, and fuse all cutters into one compound tool before subtracting it once from the body:

```scheme
(cable_channels
  (repeat-union i slot_count
    (let* ((x (* (- i (/ (- slot_count 1) 2)) slot_pitch))
           (entry_slot
             (translate x (- channel_y 12mm) base_height
               (box mouth_gap 24mm (+ body_height 6mm))))
           (cable_bore
             (translate x channel_y base_height
               (cylinder channel_r (+ body_height 6mm))))
           (lead_in
             (translate x (- (- (/ body_depth 2)) 1mm) base_height
               (rotate 0 0 45deg
                 (box (* mouth_gap 1.35) (* mouth_gap 1.35) (+ body_height 6mm))))))
      (union entry_slot cable_bore lead_in))))
```

The expression `(- i (/ (- slot_count 1) 2))` centers any count—odd or even—symmetrically around zero:

| `slot_count` | Index `i` | Centered multiplier | X positions at `15mm` pitch |
| --- | --- | --- | --- |
| 4 | 0, 1, 2, 3 | −1.5, −0.5, +0.5, +1.5 | −22.5, −7.5, +7.5, +22.5 mm |
| 5 | 0, 1, 2, 3, 4 | −2, −1, 0, +1, +2 | −30, −15, 0, +15, +30 mm |

Notice the third piece in each cutter: a square box rotated `45deg` around Z right at the front edge of the comb. That simple rotated diamond cuts a crisp 45-degree V-shaped lead-in funnel so you can guide a cable into its slot by touch without looking under your desk.

Every cutter starts at `Z = base_height` (leaving a solid 5 mm floor underneath the cable) and reaches `(+ body_height 6mm)`—well above the 18 mm body top so no thin skin can ever survive the subtraction.

Reference: [repeat-union](/docs/arrays-repetition-and-frames/#repeat-union), [difference](/docs/booleans-and-transforms/#difference), [rotate](/docs/booleans-and-transforms/#rotate).

### State what must stay true with `verify` {#verify-basics}

At the bottom of the model sit three `verify` clauses:

- `single-connected-body` asserts `(stl connected-component-count) = 1`. If you accidentally lift `rear_lip` above the body without overlap, this check catches the floating piece.
- `watertight-mesh` asserts `(stl non-manifold-edge-count) = 0`.
- `grounded-base` asserts `(stl bed-contact-area-ratio cable_comb) >= 0.25`, confirming the chamfered plinth still sits solidly on the print bed.

> **Important distinction:** Declaring a `verify` block writes the contract; running verification after rendering produces the evidence. A passing check verifies only what it measures—it proves the comb is watertight and connected, not that your specific USB-C cable snaps in with your favorite resistance.

Reference: [verify](/docs/verify-and-analysis-clauses/#verify), [metric](/docs/verify-and-analysis-clauses/#metric).

### Complete model {#cable-comb-source}

```scheme
; Chapter 1 — Weighted Desk Cable Comb
; Solids, axes, alignment, boolean overlap, and repeated cutters.

(model
  (meta :title "Weighted Desk Cable Comb")
  (params
    (number slot_count 5 :label "Cable slots" :min 3 :max 8 :step 1)
    (number cable_diameter 5.5mm :label "Cable diameter" :min 3.5 :max 8.5 :step 0.5)
    (number slot_pitch 15mm :label "Slot pitch" :min 11 :max 22 :step 1)
    (number body_height 18mm :label "Body height" :min 12 :max 26 :step 1))

  (part cable_comb
    (let* ((end_margin 10mm)
           (body_width (+ (* (- slot_count 1) slot_pitch) (* end_margin 2)))
           (body_depth 34mm)
           (base_height 5mm)
           (mouth_gap (* cable_diameter 0.78))
           (channel_r (/ (+ cable_diameter 0.6mm) 2))
           (channel_y 3mm)
           (base_plinth
             (extrude (rounded-rect body_width body_depth 4mm) base_height))
           (upper_block
             (translate 0 1mm (- base_height 1mm)
               (extrude (rounded-rect (- body_width 4mm) (- body_depth 4mm) 3mm)
                 (+ (- body_height base_height) 1mm))))
           (rear_lip
             (translate 0 (- (/ body_depth 2) 4mm) (- body_height 1mm)
               (extrude (rounded-rect (- body_width 8mm) 5mm 2mm) 4mm)))
           (body
             (chamfer 1.2mm :edges "bottom"
               (union base_plinth upper_block rear_lip)))
           (cable_channels
             (repeat-union i slot_count
               (let* ((x (* (- i (/ (- slot_count 1) 2)) slot_pitch))
                      (entry_slot
                        (translate x (- channel_y 12mm) base_height
                          (box mouth_gap 24mm (+ body_height 6mm))))
                      (cable_bore
                        (translate x channel_y base_height
                          (cylinder channel_r (+ body_height 6mm))))
                      (lead_in
                        (translate x (- (- (/ body_depth 2)) 1mm) base_height
                          (rotate 0 0 45deg
                            (box (* mouth_gap 1.35) (* mouth_gap 1.35) (+ body_height 6mm))))))
                 (union entry_slot cable_bore lead_in)))))
      (difference body cable_channels)))

  (verify
    (tag single-connected-body)
    (intent "Plinth, upper block, and rear lip must fuse into one solid")
    (metric pieces (stl connected-component-count))
    (expect pieces (= 1)))

  (verify
    (tag watertight-mesh)
    (intent "Exported STL must have zero non-manifold edges")
    (metric bad_edges (stl non-manifold-edge-count))
    (expect bad_edges (= 0)))

  (verify
    (tag grounded-base)
    (intent "Flat bottom must sit cleanly on the print bed")
    (metric contact (stl bed-contact-area-ratio cable_comb))
    (expect contact (>= 0.25))))
```

[Download Weighted Desk Cable Comb](/docs/examples/d91bc9592b9c-01-cable-comb.ecky)

### Workbench experiments {#cable-comb-experiments}

1. **Scale the comb:** open the model and change `slot_count` from `5` to `7`, and `cable_diameter` from `5.5` to `7.0`. Predict before rendering: the plinth widens symmetrically on both sides, the five slots become seven, and every channel mouth widens proportionally without colliding with the outer end margins.
2. **Watch `verify` catch an overlap bug:** temporarily change the Z translation of `rear_lip` from `(- body_height 1mm)` to `(+ body_height 2mm)`. Render and run verification. The geometry still builds, but `single-connected-body` fails because the mesh now contains two disconnected shells. Restore `(- body_height 1mm)`.
3. **Inspect cutter overshoot:** change the cutter height from `(+ body_height 6mm)` to `(- body_height base_height)` so the top face of the cutter lands flush with the top of `upper_block`. Notice how flush coplanar cuts invite visual artifacts or zero-thickness caps. Restore the overshoot.
4. **Print check:** slice at 0.2 mm layer height with 3 perimeters and 20% gyroid infill (or add a pause to drop M6 nuts or steel washers inside a cavity if you want extra desk weight).
## Chapter 2: Sketches, Profiles, and Hollowing

Boxes and cylinders only get you halfway to parts people want to touch. Real enclosures, cases, and trays start in two dimensions: an outer contour with generous corner radii, an inset wall derived cleanly from that contour, and a mating lid whose registration lip tracks the exact interior opening.

In this chapter we build a **Valet Catchall Tray & Lipped Lid** for keys, coins, and a watch. It introduces the clean separation between `Sketch` values (flat 2D geometry in XY) and `Solid` values (3D volume), plus the discipline of driving a two-part sliding fit from a single named clearance parameter.

![Studio render of the Valet Catchall Tray with its lipped lid seated on top](/docs/assets/craft/8e115c4e4b07-02-valet-tray-assembled.png)

### Separate 2D sketches from 3D solids {#sketches-vs-solids}

Ecky enforces a clear type boundary between a 2D `Sketch` and a 3D `Solid`. Operations like `rounded-rect`, `circle`, `polygon`, `offset`, and `profile` return a `Sketch`. They have no thickness until you pass them into a 3D operation such as `extrude`, `revolve`, `loft`, or `sweep`.

Why keep sketches first-class? Because a single profile can drive four different features in exact alignment:

```scheme
(outer_profile (rounded-rect tray_width tray_depth corner_radius))
(cavity_profile (offset (- wall) outer_profile))
(lip_outer (offset (- lid_clearance) cavity_profile))
(lip_inner (offset (- lip_wall) lip_outer))
```

Read those four lines as a chain of concentric contours:

1. `outer_profile` defines the tray's footprint (`124 × 82 mm` with `11 mm` rounded corners).
2. `cavity_profile` shrinks that outline inward by `wall` (`3 mm`). Crucially, `offset` shrinks the corner radius by the exact same `3 mm` automatically—keeping wall thickness uniform around every curved corner!
3. `lip_outer` shrinks `cavity_profile` inward by `lid_clearance` (`0.35 mm` per side).
4. `lip_inner` shrinks `lip_outer` inward by `lip_wall` (`2.4 mm`) to form the hollow registration ring.

![Cross-section diagram showing tray wall thickness, floor thickness, lid registration lip, and radial lid_clearance](/docs/assets/diagrams/993621095ff8-clearance-and-shell.svg)

If you later thicken `wall` from `3 mm` to `4.5 mm`, you do not touch the lid code at all. `cavity_profile`, `lip_outer`, and `lip_inner` all contract together, preserving the exact `0.35 mm` radial gap around the entire perimeter.

Three sketch tools keep complex enclosures compact without extra 3D glue:

- **Per-corner radii (`:radii`):** when bottom and top corners need different radii (for instance a contoured device shell), pass `:radii '(r-bl r-br r-tr r-tl)` to `rounded-rect` or per-vertex `:radii '(r0 r1 ...)` to `rounded-polygon` (`0` leaves a corner sharp).
- **2D sketch booleans and vertical planes (`:plane`):** combine coplanar sketches directly with `union`, `difference`, `intersection`, or `xor` before `extrude`, or place side-wall cutouts directly on `yz` / `xz` (`(extrude (slot-overall 14mm 6mm :plane yz) 10mm :symmetric #t)`) so `extrude` follows the plane normal without manual rotation.
- **Conditional features (`(empty)`):** when an optional rib, detent, or boss is guarded by `(if (> bump 0) ... (empty))`, `(empty)` acts as an identity operand in `union`, `difference` cutters, `compound`, and transforms.

Reference: [rounded-rect](/docs/primitive-solids-and-sketches/#rounded-rect), [empty](/docs/primitive-solids-and-sketches/#empty), [offset](/docs/extrusion-paths-and-surfaces/#offset), [profile](/docs/primitive-solids-and-sketches/#profile), [extrude](/docs/extrusion-paths-and-surfaces/#extrude).

### Cut a clean cavity, add a divider and finger scoop {#tray-features}

Building the tray is a three-step sculpture:

1. Extrude `outer_profile` to `tray_height` and chamfer the bottom perimeter (`1.2 mm`) for clean bed release.
2. Subtract `cavity_profile` starting at `Z = floor_t` (`3 mm`), overshooting the top by `2 mm` so the tray opens cleanly.
3. Union an interior divider wall that sits `0.5 mm` into the floor and stops below `(- tray_height lip_height 2mm)` so it clears the lid's registration lip when closed! Finally, subtract a horizontal cylinder centered on the front rim to form an ergonomic thumb scoop for lifting the lid.

```scheme
(divider
  (translate divider_x 0 (- floor_t 0.5mm)
    (box 2.6mm (- tray_depth (* wall 2) -1mm) (- tray_height floor_t lip_height 2mm))))
(thumb_scoop
  (translate 0 (- (/ tray_depth 2)) tray_height
    (rotate 90deg 0 0
      (cylinder 9mm (+ wall 6mm) :align '(center center center)))))
```

Notice the arithmetic on the divider width: `(- tray_depth (* wall 2) -1mm)`. That `-1mm` adds `0.5 mm` of penetration into both the front and back tray walls so the divider fuses solidly into the perimeter rather than kissing it.

### Build the lid with `profile :outer :holes` {#profile-with-holes}

The lid cap has three details:

- A solid chamfered plate (`extrude outer_profile lid_top_t`).
- A shallow top valet dish (`recess_groove`) recessed `1 mm` into the lid's outer face using `(offset -6mm outer_profile)` so small items rest on top without rolling off.
- The hollow registration lip, extruded in one shot using `(profile :outer lip_outer :holes lip_inner)` rather than building a solid block and subtracting a second core.

```scheme
(registration_lip
  (translate 0 0 (- lid_top_t 0.8mm)
    (extrude (profile :outer lip_outer :holes lip_inner) (+ lip_height 0.8mm))))
```

Whenever a hole is part of a 2D cross-section—washers, gaskets, hollow ribs, frames—prefer `(profile :outer ... :holes ...)` before `extrude`. It is faster for the B-Rep kernel and far clearer to read than nested 3D subtractions.

### Separate print layout from preview inspection {#layout-vs-view}

An assembled lid rests upside down on top of the tray, suspended in mid-air if exported directly to a slicer. Printed flat on its top face beside the tray, both parts need zero supports.

![Studio render of the Valet Catchall Tray and Lid laid flat side-by-side in supportless print layout](/docs/assets/craft/e66d27a65e67-02-valet-tray-print.png)

Ecky gives you two deliberately distinct tools for placement:

- **Export-changing parameter (`toggle print_layout`):** rotates the lid onto its flat face and translates it beside the tray (`+ tray_depth 14mm`). Because this lives inside `(part lid ...)`, it changes the exported STL/STEP coordinates. Flip `print_layout` to `true` before exporting for slicing.
- **Preview-only view (`view inspect_inside`):** lifts the lid vertically by `34mm` purely inside the viewport so you can inspect the divider and registration lip without ever mutating exported geometry:

```scheme
(view inspect_inside
  (offset-part lid 0 0 34mm))
```

> **Design rule:** Never rely on a `view` to position parts for printing, and never leave an exploded `translate` inside a `part` when you meant a temporary visual check.

Reference: [view](/docs/forms-and-structure/#view), [toggle](/docs/params-and-controls/#toggle).

### Complete model {#valet-tray-source}

```scheme
; Chapter 2 — Valet Catchall Tray & Lipped Lid
; 2D profiles, offsets, shelling, fillets, chamfers, and named fit clearances.

(model
  (meta :title "Valet Catchall Tray & Lid")
  (params
    (number tray_width 124mm :label "Tray width" :min 80 :max 180 :step 4)
    (number tray_depth 82mm :label "Tray depth" :min 56 :max 120 :step 4)
    (number tray_height 26mm :label "Tray height" :min 16 :max 42 :step 2)
    (number wall 3mm :label "Wall thickness" :min 2 :max 5 :step 0.5)
    (number corner_radius 11mm :label "Corner radius" :min 5 :max 20 :step 1)
    (number lid_clearance 0.35mm :label "Lid radial clearance" :min 0.15 :max 0.65 :step 0.05)
    (toggle print_layout false :label "Print layout (changes export)"))

  (let* ((floor_t 3mm)
         (lip_height 4.5mm)
         (lip_wall 2.4mm)
         (lid_top_t 3.2mm)
         (outer_profile (rounded-rect tray_width tray_depth corner_radius))
         (cavity_profile (offset (- wall) outer_profile))
         (lip_outer (offset (- lid_clearance) cavity_profile))
         (lip_inner (offset (- lip_wall) lip_outer))
         (divider_x (- (* tray_width 0.14))))

    (part tray
      (let* ((outer_solid
               (chamfer 1.2mm :edges "bottom"
                 (extrude outer_profile tray_height)))
             (cavity
               (translate 0 0 floor_t
                 (extrude cavity_profile (+ (- tray_height floor_t) 2mm))))
             (divider
               (translate divider_x 0 (- floor_t 0.5mm)
                 (box 2.6mm (- tray_depth (* wall 2) -1mm) (- tray_height floor_t lip_height 2mm))))
             (thumb_scoop
               (translate 0 (- (/ tray_depth 2)) tray_height
                 (rotate 90deg 0 0
                   (cylinder 9mm (+ wall 6mm) :align '(center center center))))))
        (difference (union (difference outer_solid cavity) divider) thumb_scoop)))

    (part lid
      (let* ((cap
               (chamfer 1.4mm :edges "top"
                 (extrude outer_profile lid_top_t)))
             (recess_groove
               (translate 0 0 (- lid_top_t 1mm)
                 (extrude (offset -6mm outer_profile) 2mm)))
             (cap_with_dish (difference cap recess_groove))
             (registration_lip
               (translate 0 0 (- lid_top_t 0.8mm)
                 (extrude (profile :outer lip_outer :holes lip_inner) (+ lip_height 0.8mm))))
             (lid_print_pose (union cap_with_dish registration_lip))
             (lid_assembled_pose
               (translate 0 0 (+ tray_height lid_top_t)
                 (rotate 180deg 0 0 lid_print_pose))))
        (if print_layout
          (translate 0 (+ tray_depth 14mm) 0 lid_print_pose)
          lid_assembled_pose))))

  (view inspect_inside
    (offset-part lid 0 0 34mm))

  (verify
    (tag two-separate-pieces)
    (intent "Tray and lid must remain two separate solids")
    (metric pieces (stl connected-component-count))
    (expect pieces (= 2)))

  (verify
    (tag closed-surfaces)
    (intent "Both tray and lid must be watertight")
    (metric bad_edges (stl non-manifold-edge-count))
    (expect bad_edges (= 0))))
```

[Download Valet Catchall Tray & Lid](/docs/examples/2c4a5d1f6b7c-02-valet-tray.ecky)

### Workbench experiments {#valet-tray-experiments}

1. **Stress-test wall thickness:** increase `wall` from `3.0` to `4.5` while `print_layout` is `false`. Activate the `inspect_inside` view and verify that the lid's registration lip shrunk inward automatically alongside the tray cavity.
2. **Switch between inspection and slicing:** toggle `print_layout` on and off. Observe how the lid flips 180° around X so its chamfered cap lies flat on `Z = 0` with the lip pointing upward—zero overhangs, zero supports.
3. **Break the divider clearance on purpose:** remove `lip_height` from the divider's height formula so the divider rises to the rim. In assembled mode, the lid's inner lip now collides with the divider! If you unioned them in a collision check, `connected-component-count` would drop from 2 to 1. Restore the clearance.
4. **Tune the sliding fit:** for a loose drop-on lid in PLA/PETG, `0.35 mm` radial clearance works cleanly on most 0.4 mm nozzle printers; for a snug friction fit, try `0.20–0.25 mm` on a quick 10 mm tall corner test cut first.
## Chapter 3: Curves, Profiles, and Swept Form

Extruding a flat profile along Z produces prismatic parts—walls are vertical, cross-sections stay constant. Yet many of the most satisfying physical objects taper, flare, spin around a central axis, or bend gracefully through three-dimensional space.

In this chapter we design a **Fluted Pour-Over Coffee Dripper & Carafe Collar**. It combines four distinct 3D surface generators in one cohesive object: `revolve` for the conical brewer body, `torus` for a smooth drinking-grade upper rim, `sweep` along a cubic `bezier-path` for the curved handle, and `loft` to transition the hexagonal carafe collar cleanly into a circular dripper seat.

![Studio render of the Fluted Pour-Over Coffee Dripper with interior extraction ribs, swept curved handle, and hexagonal carafe collar](/docs/assets/craft/aefe1f54e8ec-03-pour-over-funnel.png)

### Spin a 2D wall cross-section with `revolve` {#revolve-cone}

Think of `revolve` as a virtual wood lathe. You draw a closed 2D cross-section in the XZ half-plane (`x >= 0`), and Ecky spins that profile around the Z axis by a chosen angle (`360deg` for a full vessel, or a partial sweep like `180deg` for a shroud or hood).

Rather than subtracting one solid cone from another, we describe the dripper's exact wall thickness directly as a four-point `polygon`:

```scheme
(cone_profile
  (polygon
    (list
      (list bottom_radius 0)
      (list (+ bottom_radius wall) 0)
      (list (+ top_radius wall) cone_height)
      (list top_radius cone_height))))
(cone_wall (revolve cone_profile 360deg))
```

Every point `(r z)` stays strictly positive in radius (`bottom_radius = 15mm`), so the revolved profile never crosses the axis of rotation and automatically leaves an open 30 mm extraction port at the bottom.

To turn the sharp top rim into a smooth lip that holds a paper filter cleanly, place a `torus` centered on the wall midline at `Z = cone_height`:

```scheme
(rim_lip
  (translate 0 0 cone_height
    (torus (+ top_radius (/ wall 2)) 2.4mm)))
```

Reference: [revolve](/docs/extrusion-paths-and-surfaces/#revolve), [polygon](/docs/primitive-solids-and-sketches/#polygon), [torus](/docs/primitive-solids-and-sketches/#torus).

### Compute trig once to align angled ribs {#radial-ribs}

A smooth interior cone lets wet filter paper seal flat against the wall, stalling coffee extraction. Real pour-over drippers feature interior vertical ribs that lift the paper slightly so air can escape downward.

To make every rib lie flush along the interior slope—even when you change `top_radius` or `cone_height`—derive the exact slant angle and slant length with `atan2` and `sqrt`:

```scheme
(cone_angle (rad->deg (atan2 (- top_radius bottom_radius) cone_height)))
(delta_r (- top_radius bottom_radius))
(slant_length (sqrt (+ (* delta_r delta_r) (* cone_height cone_height))))
```

> **Units reminder:** `atan2` returns radians; `rotate` expects degrees. Always wrap trig outputs in `rad->deg`, and trig inputs in `deg->rad`.

Then build one tilted cylinder slightly embedded into the inner wall (`+ bottom_radius 0.8mm`) and spin `rib_count` copies around Z:

```scheme
(single_rib
  (translate (+ bottom_radius 0.8mm) 0 4mm
    (rotate 0 cone_angle 0
      (cylinder 1.4mm (- slant_length 8mm)))))
(ribs
  (repeat-union i rib_count
    (rotate 0 0 (* i (/ 360deg rib_count)) single_rib)))
```

Because `cone_angle` and `slant_length` are computed from `top_radius`, `bottom_radius`, and `cone_height`, dragging the `Cone height` slider from 50 mm to 82 mm automatically stretches and tilts every single rib to stay seated along the inner wall.

### Sweep a profile along a 3D Bézier curve {#sweep-bezier}

A flat rectangular handle looks clumsy on a revolved vessel. With `bezier-path` and `sweep`, we pull a circular 7.6 mm cross-section smoothly along a cubic Bézier curve defined by four 3D control points `(start, control-1, control-2, end)`:

```scheme
(handle_z_top (- cone_height 7mm))
(handle_r_top (+ bottom_radius (* delta_r (/ handle_z_top cone_height)) (* wall 0.62)))
(handle_x_base (- flange_outer 8mm))
(handle_path
  (bezier-path
    (list
      (list handle_r_top 0 handle_z_top)
      (list (+ handle_r_top 42mm) 0 (- handle_z_top 12mm))
      (list handle_x_base 0 22mm)
      (list handle_x_base 0 2mm))))
(handle (sweep (circle 3.8mm) handle_path))
```

Notice the endpoints carefully:

- The top endpoint computes the cone wall radius at `handle_z_top` directly (`handle_r_top`), burying the start cap completely inside the sloped `3 mm` cone wall with an outward-angled tangent so nothing pokes through the inner filter surface.
- The bottom endpoint drops vertically (`handle_x_base` directly under its control point) to `Z = 2mm` inside the `4 mm` thick `base_flange`, keeping the entire circular end cap enclosed inside the disc with clean margin from the outer rim.
- The two middle control points sweep the handle smoothly outward for finger clearance without sharp kinks.

Reference: [bezier-path](/docs/extrusion-paths-and-surfaces/#bezier-path), [sweep](/docs/extrusion-paths-and-surfaces/#sweep).

### Blend dissimilar outlines with `loft` {#loft-collar}

Below the dripper flange sits a separate `carafe_collar` that centers the dripper on top of a mug or glass server. Its lower outer grip is a crisp hexagon (`regular-polygon 6 ...`) so it won't roll when set on a counter, while its upper rim transitions smoothly into a circle (`circle ...`) to meet the dripper's bottom spout:

```scheme
(collar_outer
  (loft collar_height
    (regular-polygon 6 (+ bottom_radius 15mm))
    (circle (+ bottom_radius 10mm))))
```

`(loft distance profile1 profile2 ...)` distributes the listed 2D profiles evenly across `distance` along Z and skins a smooth solid between them. Subtracting a centered bore cylinder (`+ bottom_radius 0.4mm`) opens the flow channel straight through.

> **Food-contact note:** Standard desktop FDM prints have microscopic layer seams that trap moisture and coffee oils. Treat this model as a parametric geometry study, or seal / cast / print in certified food-safe materials and process workflows before brewing hot beverages.

Reference: [loft](/docs/extrusion-paths-and-surfaces/#loft), [regular-polygon](/docs/primitive-solids-and-sketches/#regular-polygon).

### Complete model {#pour-over-source}

```scheme
; Chapter 3 — Fluted Pour-Over Coffee Dripper & Collar
; Revolve, loft, bezier-path sweep, torus rim, and radial extraction ribs.

(model
  (meta :title "Fluted Pour-Over Dripper")
  (params
    (number top_radius 52mm :label "Cone top radius" :min 40 :max 62 :step 2)
    (number cone_height 68mm :label "Cone height" :min 50 :max 82 :step 2)
    (number wall 3mm :label "Wall thickness" :min 2.2 :max 4.5 :step 0.2)
    (number rib_count 12 :label "Extraction ribs" :min 6 :max 18 :step 2))

  (let* ((bottom_radius 15mm)
         (collar_height 14mm)
         (flange_outer 48mm)
         (flange_thickness 4mm)
         (cone_angle (rad->deg (atan2 (- top_radius bottom_radius) cone_height)))
         (delta_r (- top_radius bottom_radius))
         (slant_length (sqrt (+ (* delta_r delta_r) (* cone_height cone_height)))))

    (part dripper
      (let* ((cone_profile
               (polygon
                 (list
                   (list bottom_radius 0)
                   (list (+ bottom_radius wall) 0)
                   (list (+ top_radius wall) cone_height)
                   (list top_radius cone_height))))
             (cone_wall (revolve cone_profile 360deg))
             (rim_lip
               (translate 0 0 cone_height
                 (torus (+ top_radius (/ wall 2)) 2.4mm)))
             (base_flange
               (extrude
                 (profile
                   :outer (circle flange_outer)
                   :holes (circle bottom_radius))
                 flange_thickness))
             (single_rib
               (translate (+ bottom_radius 0.8mm) 0 4mm
                 (rotate 0 cone_angle 0
                   (cylinder 1.4mm (- slant_length 8mm)))))
             (ribs
               (repeat-union i rib_count
                 (rotate 0 0 (* i (/ 360deg rib_count)) single_rib)))
             (handle_z_top (- cone_height 7mm))
             (handle_r_top (+ bottom_radius (* delta_r (/ handle_z_top cone_height)) (* wall 0.62)))
             (handle_x_base (- flange_outer 8mm))
             (handle_path
               (bezier-path
                 (list
                   (list handle_r_top 0 handle_z_top)
                   (list (+ handle_r_top 42mm) 0 (- handle_z_top 12mm))
                   (list handle_x_base 0 22mm)
                   (list handle_x_base 0 2mm))))
             (handle (sweep (circle 3.8mm) handle_path)))
        (union cone_wall rim_lip base_flange ribs handle)))

    (part carafe_collar
      (let* ((collar_outer
               (loft collar_height
                 (regular-polygon 6 (+ bottom_radius 15mm))
                 (circle (+ bottom_radius 10mm))))
             (collar_bore
               (translate 0 0 -1mm
                 (cylinder (+ bottom_radius 0.4mm) (+ collar_height 2mm)))))
        (translate -84mm 0 0
          (difference collar_outer collar_bore)))))

  (view seated_on_collar
    (offset-part carafe_collar 84mm 0 -14mm))

  (verify
    (tag dripper-and-collar)
    (intent "Dripper body and carafe collar remain two watertight parts")
    (metric pieces (stl connected-component-count))
    (expect pieces (= 2)))

  (verify
    (tag closed-mesh)
    (metric bad_edges (stl non-manifold-edge-count))
    (expect bad_edges (= 0))))
```

[Download Fluted Pour-Over Dripper](/docs/examples/b11dbd6f0d4c-03-pour-over-funnel.ecky)

### Workbench experiments {#pour-over-experiments}

1. **Change extraction geometry:** set `rib_count` to `18` and `cone_height` to `80`. Inspect the interior from above: all 18 ribs stay pinned cleanly along the steeper cone wall, and the handle's upper attachment follows `cone_height` automatically.
2. **Explore `loft` profiles:** swap `(regular-polygon 6 ...)` in `carafe_collar` to `(regular-polygon 8 ...)` or `(rounded-rect 44mm 44mm 8mm)`. Watch how `loft` blends arbitrary closed profiles smoothly into the circular top collar.
3. **Use the preview view:** activate `seated_on_collar` to slide the hexagonal carafe collar directly beneath the dripper spout for fit inspection while keeping both parts resting flat on `Z = 0` for printing.
4. **Watch for axis crossings in `revolve`:** temporarily set `bottom_radius` to `-2mm`. Observe how the kernel rejects a self-intersecting revolved profile—every vertex of a 360° revolve profile must remain on the non-negative side of the revolution axis (`x >= 0`). Restore `15mm`.
## Chapter 4: Components, Ports, and Assemblies

Once a design grows beyond a single part, inline geometry becomes brittle. Repeating a bracket or clip by hand multiplies magic offsets, and chaining nested `translate` and `rotate` calls to attach part B onto a side wall of part A turns every dimension tweak into a trigonometry puzzle.

Ecky solves both problems at the language level: **`define-component`** packages self-contained reusable geometry with a strict parameter contract, and **`ports` + `place-component`** mate parts face-to-face using typed coordinate frames—zero manual Euler-angle math.

![Studio render of the Modular Desk Caddy with a central bronze storage bin, slate steel side tray mated on the east rail, and sage tool hook mated on the west rail](/docs/assets/craft/54bbf02599bc-04-modular-caddy.png)

### Package closed geometry with `define-component` {#define-component}

A `define-component` block lives above `(model ...)`. It declares its name, its typed inputs with default values, optional `ports` and `verify` clauses, and the geometry expression it produces:

```scheme
(define-component tool-hook
  ((number reach 22mm) (number width 16mm) (number thickness 4mm))
  (ports
    (port mount
      :type "caddy-rail.v1"
      :frame (frame
        :origin '(0 0 0)
        :x-axis '(0 1 0)
        :z-axis '(-1 0 0))))
  (let* ((plate (box thickness width 20mm :align '(min center center)))
         (arm (translate (- thickness 0.6mm) 0 -6mm
           (box reach width thickness :align '(min center min))))
         (upturn (translate (+ thickness reach -4.6mm) 0 -6mm
           (box thickness width 14mm :align '(min center min)))))
    (union plate arm upturn)))
```

Components in Ecky are **lexically closed**. Inside `tool-hook`, the body can read only its own signature (`reach`, `width`, `thickness`), local `let*` bindings, and top-level immutable helpers. It **cannot** silently reach into the model's `(params ...)`.

That restriction is deliberate. If a component depended on an ambient global called `wall_t`, copying it into another file or publishing it to a package registry would silently break. Every dependency must travel visibly through the signature.

Reference: [define-component](/docs/components-and-ports/#define-component), [Closedness](/docs/components-and-ports/#closedness).

### Declare typed interfaces with `ports` and `frame` {#ports-and-frames}

Instead of remembering that `main_bin` has its right wall at `X = +bin_width / 2` and height `bin_height / 2`, we declare two named mounting ports directly on the part:

```scheme
(part main_bin
  (ports
    (port east-rail
      :type "caddy-rail.v1"
      :frame (frame
        :origin '(38 0 27)
        :x-axis '(0 1 0)
        :z-axis '(1 0 0)))
    (port west-rail
      :type "caddy-rail.v1"
      :frame (frame
        :origin '(-38 0 27)
        :x-axis '(0 -1 0)
        :z-axis '(-1 0 0))))
  (storage-bin :width 76mm :height 54mm))
```

Each port frame defines a right-handed local coordinate system at the mating surface:

- `:origin` is the point where the two parts meet.
- `:z-axis` is the outward normal pointing *away* from the solid.
- `:x-axis` is an in-plane reference axis orthogonal to `:z-axis` (controlling twist/roll alignment).
- `:y-axis` is derived automatically by the compiler as `z × x`.

![Technical diagram illustrating outward-facing port frames on a host bin and clip component, and :normal opposed head-to-head mating](/docs/assets/diagrams/5a06c006feab-port-frame-mating.svg)

### Mate parts cleanly with `place-component` {#place-component}

Now look how clean the assembly becomes inside `(model ...)`:

```scheme
(part east_tray
  (place-component (side-tray :width tray_width)
    :from mount
    :to (port-ref main_bin east-rail)
    :normal opposed
    :offset '(0 0 0.35)))

(part west_hook
  (place-component (tool-hook :reach hook_reach :width hook_width)
    :from mount
    :to (port-ref main_bin west-rail)
    :normal opposed
    :offset '(0 0 0.35)))
```

Read `:normal opposed` as "bring the two outward faces head-to-head so their Z normals point directly opposite each other." The `:offset '(0 0 0.35)` backs the mated module off by `0.35 mm` along the port's local Z normal—leaving an exact mechanical clearance gap without touching any world-space X/Y coordinates!

The compiler checks two invariants automatically at compile time:

1. **Interface compatibility:** both ports must share a compatible `:type` (`"caddy-rail.v1"` or an explicit `:compatible-with` list). Trying to mate an electrical socket to a mechanical rail fails compilation immediately.
2. **Orthogonal frames:** zero-length or non-orthogonal `:x-axis` / `:z-axis` vectors are rejected before rendering ever starts.

Change `tray_width` or `hook_reach` in the controls: each attachment recomputes its own geometry and port origin while staying locked to `main_bin`'s side walls with its exact `0.35 mm` gap intact.

Reference: [ports](/docs/components-and-ports/#ports), [frame](/docs/components-and-ports/#frame), [place-component](/docs/components-and-ports/#place-component).

### Reuse across projects with Cairn packages {#cairn-packages}

Local `define-component` blocks keep one `.ecky` file clean. When a proven hinge, clip, or hardware bracket belongs in *ten* projects, publish or install it as an exact **Cairn** package and bring it into your model with `import-component`:

```scheme
(import-component rail-clip
  :package "workshop/caddy-clips"
  :version "1.2.0"
  :export "clip")
```

Cairn resolves packages against a committed `ecky.lock.edn` lockfile pointing to exact content-addressed digests in the local store. Compilation never reaches out to the network, never interprets floating semver ranges like `^1.0`, and never silently converts exact STEP-backed components into lossy meshes. See the [Live package references](/docs/components-and-ports/#live-package-references) section and the [Cairn guide](../../cairn.md) for registry publishing and lock workflows.

### Complete model {#modular-caddy-source}

```scheme
; Chapter 4 — Modular Grid Caddy with Typed Port Mating
; Closed components, typed ports, right-handed frames, and place-component.

(define-component storage-bin
  ((number width 76mm) (number depth 64mm) (number height 54mm) (number wall 2.8mm))
  (ports
    (port east-rail
      :type "caddy-rail.v1"
      :frame (frame
        :origin (list (/ width 2) 0 (/ height 2))
        :x-axis '(0 1 0)
        :z-axis '(1 0 0)))
    (port west-rail
      :type "caddy-rail.v1"
      :frame (frame
        :origin (list (- (/ width 2)) 0 (/ height 2))
        :x-axis '(0 -1 0)
        :z-axis '(-1 0 0))))
  (let* ((outer (rounded-rect width depth 7mm))
         (inner (offset (- wall) outer))
         (shell_body
           (difference
             (chamfer 1mm :edges "bottom" (extrude outer height))
             (translate 0 0 wall (extrude inner (+ (- height wall) 2mm)))))
         (rail_socket
           (box 2.4mm 26mm 16mm :align '(center center center)))
         (east_boss (translate (- (/ width 2) 0.8mm) 0 (/ height 2) rail_socket))
         (west_boss (translate (+ (- (/ width 2)) 0.8mm) 0 (/ height 2) rail_socket)))
    (union shell_body east_boss west_boss)))

(define-component side-tray
  ((number width 48mm) (number depth 54mm) (number height 24mm) (number wall 2.6mm))
  (ports
    (port mount
      :type "caddy-rail.v1"
      :frame (frame
        :origin '(0 0 0)
        :x-axis '(0 1 0)
        :z-axis '(-1 0 0))))
  (let* ((outer (rounded-rect width depth 6mm))
         (inner (offset (- wall) outer))
         (body
           (translate (/ width 2) 0 (- (/ height 2))
             (difference
               (extrude outer height)
               (translate 0 0 wall (extrude inner (+ (- height wall) 2mm))))))
         (hanger_tab
           (box wall 22mm 12mm :align '(min center center))))
    (union body hanger_tab)))

(define-component tool-hook
  ((number reach 22mm) (number width 16mm) (number thickness 4mm))
  (ports
    (port mount
      :type "caddy-rail.v1"
      :frame (frame
        :origin '(0 0 0)
        :x-axis '(0 1 0)
        :z-axis '(-1 0 0))))
  (let* ((plate (box thickness width 20mm :align '(min center center)))
         (arm (translate (- thickness 0.6mm) 0 -6mm
           (box reach width thickness :align '(min center min))))
         (upturn (translate (+ thickness reach -4.6mm) 0 -6mm
           (box thickness width 14mm :align '(min center min)))))
    (union plate arm upturn)))

(model
  (meta :title "Modular Desk Caddy")
  (params
    (number tray_width 48mm :label "Side tray width" :min 34 :max 72 :step 2)
    (number hook_reach 22mm :label "Tool hook reach" :min 14 :max 36 :step 2)
    (number hook_width 16mm :label "Tool hook width" :min 10 :max 26 :step 2))

  (part main_bin
    (ports
      (port east-rail
        :type "caddy-rail.v1"
        :frame (frame
          :origin '(38 0 27)
          :x-axis '(0 1 0)
          :z-axis '(1 0 0)))
      (port west-rail
        :type "caddy-rail.v1"
        :frame (frame
          :origin '(-38 0 27)
          :x-axis '(0 -1 0)
          :z-axis '(-1 0 0))))
    (storage-bin :width 76mm :height 54mm))

  (part east_tray
    (place-component (side-tray :width tray_width)
      :from mount
      :to (port-ref main_bin east-rail)
      :normal opposed
      :offset '(0 0 0.35)))

  (part west_hook
    (place-component (tool-hook :reach hook_reach :width hook_width)
      :from mount
      :to (port-ref main_bin west-rail)
      :normal opposed
      :offset '(0 0 0.35)))

  (view exploded_assembly
    (offset-part east_tray 18mm 0 0)
    (offset-part west_hook -18mm 0 0))

  (verify
    (tag three-mated-modules)
    (intent "Main bin, side tray, and cable hook stay three distinct modules")
    (metric pieces (stl connected-component-count))
    (expect pieces (= 3)))

  (verify
    (tag watertight-modules)
    (metric bad_edges (stl non-manifold-edge-count))
    (expect bad_edges (= 0))))
```

[Download Modular Desk Caddy](/docs/examples/857eb4d8087b-04-modular-caddy.ecky)

### Workbench experiments {#modular-caddy-experiments}

1. **Resize attached modules:** drag `tray_width` from `48` to `70` and `hook_reach` from `22` to `34`. Because `side-tray` anchors its mounting face at local origin `'(0 0 0)`, the widening tray grows cleanly outward without ever encroaching on `main_bin`.
2. **Test type safety:** change `tool-hook`'s port `:type` from `"caddy-rail.v1"` to `"hook-rail.v2"`. Compilation immediately refuses the mismatched mate instead of silently placing geometry in the wrong spot. Restore `"caddy-rail.v1"`.
3. **Rotate with `:roll`:** add `:roll 180deg` to `west_hook`'s `place-component` call. The hook flips upside-down cleanly around the port's normal axis without disturbing its wall position.
4. **Inspect the clearance gap:** toggle the `exploded_assembly` preview view to pull both side attachments 18 mm outward, then turn it off and inspect the `0.35 mm` `clip_gap` separating the modules.
## Chapter 5: Moving Fits, Threads, and Calibration Coupons

A static enclosure forgives a 0.2 mm error. A threaded lid does not. Too tight, and the cap locks half a turn in and shears off in your hand; too loose, and the flanks barely engage and rattle open in a backpack.

In this chapter we build a **Knurled Threaded Filter Case** sized for camera lens filters, spare SD cards, or small hardware—alongside a **fast 8 mm calibration ring pair** that lets you dial in thread clearance on your own printer in twelve minutes before committing to the full container.

![Studio render of the Knurled Threaded Filter Case laid flat in print layout showing the fluted barrel with male threads and open-side-up threaded cap](/docs/assets/craft/35b26f4df134-05-threaded-case-print.png)

### Why printable threads differ from metal fasteners {#printable-threads}

Standard machine screws use sharp 60° V-profiles with fine pitches (0.8 mm to 1.25 mm). On a 0.4 mm FDM nozzle printing 0.2 mm layers, a 60° overhang droops and a fine pitch bridges poorly across curved walls.

Printable threads use three deliberate adaptations:

1. **Coarse pitch (`3 mm`):** every turn has 15 full layers at 0.2 mm layer height, giving strong inter-layer bonding along the thread root.
2. **Trapezoidal flanks:** a wider `:base-width 1.65mm` narrowing to `:crest-width 0.55mm` over `:depth 1.15mm` keeps flank overhangs near 45° so the threads print cleanly without support material.
3. **Explicit radial clearance (`thread_clearance`):** instead of shrinking the male core secretly, we keep the male barrel at its nominal radius and expand the female cap cutter by one named clearance parameter (`0.35 mm` default).

![Cross-section diagram showing printable trapezoidal thread pitch and radial clearance alongside split-pin snap-fit barb geometry](/docs/assets/diagrams/d28b396188a5-thread-and-snap-profile.svg)

### Share nominal dimensions, expand only the female cutter {#mating-threads}

Look at the male barrel component (`threaded-barrel`) and the female cap component (`threaded-cap`):

```scheme
;; Male thread on barrel
(thread
  :radius outer_r
  :pitch thread_pitch
  :length (+ thread_h 0.6mm)
  :depth thread_depth
  :base-width 1.65mm
  :crest-width 0.55mm)

;; Female thread cutter inside cap
(union
  (cylinder (+ outer_r thread_clearance) (+ thread_h 3mm))
  (thread
    :radius outer_r
    :pitch thread_pitch
    :length (+ thread_h 2.4mm)
    :depth thread_depth
    :base-width 1.65mm
    :crest-width 0.55mm
    :female #t
    :clearance thread_clearance))
```

Notice the symmetry: both calls pass the **exact same** `:radius outer_r`, `:pitch`, `:depth`, `:base-width`, and `:crest-width`. Adding `:female #t :clearance thread_clearance` tells Ecky to construct the matching relief ridge cutter offset radially by `thread_clearance`. Unioning that ridge cutter with the slightly oversized minor-diameter bore cylinder `(+ outer_r thread_clearance)` produces one clean internal thread cutter to subtract from `cap_blank`.

> **ISO shortcut:** When you need standard metric hardware (such as an M8 or M12 bolt hole) rather than a large container lid, Ecky also provides `(thread :iso "M8" :length 20)` and `(tapped-hole :iso "M8" :length 14)`. Both decode pitch and minor/major diameters automatically.

Reference: [thread](/docs/threads-meshes-and-procedural-ops/#thread), [tapped-hole](/docs/threads-meshes-and-procedural-ops/#tapped-hole), [helical-ridge](/docs/threads-meshes-and-procedural-ops/#helical-ridge).

### Add tactile grip flutes and verify both poses {#grip-and-poses}

Smooth round cylinders are miserable to unscrew with cold or wet fingers. Around both the lower barrel and the screw cap, a `repeat-union` loop cuts 24 shallow cylindrical flutes spaced every `15deg`:

```scheme
(grip_flutes
  (repeat-union i flute_count
    (rotate 0 0 (* i (/ 360deg flute_count))
      (translate (+ cap_outer_r 0.1mm) 0 2mm
        (cylinder 0.9mm (- cap_height 4mm))))))
```

Stopping the flutes `2 mm` short of both ends keeps the bottom chamfer crisp and prevents ragged flute tips at the rim.

![Studio render of the Knurled Threaded Filter Case in assembled closed pose](/docs/assets/craft/d9cb275beaba-05-threaded-case-assembled.png)

Toggle `print_layout` to switch between printing (cap resting flat on its roof, threads opening upward—zero supports) and assembled inspection (cap inverted 180° and threaded onto the barrel). Use `(view unscrewed_check ...)` to lift the cap in the viewport without altering export coordinates.

### Print the fit coupon before the full case {#fit-coupon}

Never wait two hours for a full enclosure just to discover your matte PLA swells 0.1 mm more than your PETG. Before slicing `05-threaded-case.ecky`, open and print its companion calibration pair: two open 8 mm tall rings sharing the exact thread geometry, pitch, and `thread_clearance` parameter.

![Studio render of the Thread Calibration Fit Coupon showing the 8 mm male and female test rings side by side](/docs/assets/craft/dca949a31691-05-fit-coupon.png)

```scheme
; Chapter 5 Fit Coupon — Fast Thread Calibration Ring Pair
; Print this 8 mm tall pair first to dial in thread_clearance on your filament.

(model
  (meta :title "Thread Calibration Fit Coupon")
  (params
    (number inner_radius 22mm :label "Inner radius" :min 15 :max 34 :step 1)
    (number thread_clearance 0.35mm :label "Thread radial clearance" :min 0.2 :max 0.55 :step 0.05))

  (let* ((outer_r (+ inner_radius 3mm))
         (pitch 3mm)
         (depth 1.15mm)
         (ring_h 8mm)
         (spacing (+ (* (+ outer_r 6mm) 2) 8mm)))

    (part male_ring
      (difference
        (union
          (cylinder (+ outer_r 1.2mm) 2.2mm)
          (translate 0 0 1.4mm
            (thread
              :radius outer_r
              :pitch pitch
              :length (- ring_h 1.4mm)
              :depth depth
              :base-width 1.65mm
              :crest-width 0.55mm)))
        (translate 0 0 -1mm
          (cylinder inner_radius (+ ring_h 2mm)))))

    (part female_ring
      (translate spacing 0 0
        (difference
          (cylinder (+ outer_r depth 3.2mm) ring_h)
          (translate 0 0 -1mm
            (union
              (cylinder (+ outer_r thread_clearance) (+ ring_h 2mm))
              (thread
                :radius outer_r
                :pitch pitch
                :length (+ ring_h 2mm)
                :depth depth
                :base-width 1.65mm
                :crest-width 0.55mm
                :female #t
                :clearance thread_clearance)))))))

  (verify
    (tag two-coupon-rings)
    (metric pieces (stl connected-component-count))
    (expect pieces (= 2)))

  (verify
    (tag watertight-coupon)
    (metric bad_edges (stl non-manifold-edge-count))
    (expect bad_edges (= 0))))
```

[Download Thread Calibration Fit Coupon](/docs/examples/8820b7b1bf73-05-fit-coupon.ecky)

Print the pair at your target layer height (0.16 mm or 0.20 mm), let both rings cool completely to room temperature, and twist them together:

- **Locks after half a turn:** increase `thread_clearance` in `+0.05 mm` steps (`0.40 mm`, `0.45 mm`).
- **Spins with noticeable lateral wobble:** decrease `thread_clearance` to `0.25–0.30 mm`.
- **Smooth, zero-slop engagement:** carry that exact number straight into `05-threaded-case.ecky`.

### Complete model {#threaded-case-source}

```scheme
; Chapter 5 — Knurled Threaded Filter Case
; Printable trapezoidal threads, radial grip flutes, and a named fit clearance.

(define-component threaded-barrel
  ((number inner_r 22mm)
   (number wall 3mm)
   (number floor_t 3.2mm)
   (number barrel_h 24mm)
   (number thread_h 11mm)
   (number thread_pitch 3mm)
   (number thread_depth 1.15mm))
  (let* ((outer_r (+ inner_r wall))
         (flute_count 24)
         (lower_body (cylinder (+ outer_r 1.4mm) (- barrel_h thread_h)))
         (grip_flutes
           (repeat-union i flute_count
             (rotate 0 0 (* i (/ 360deg flute_count))
               (translate (+ outer_r 1.5mm) 0 1.2mm
                 (cylinder 0.85mm (- barrel_h thread_h 2.4mm))))))
         (threaded_neck
           (translate 0 0 (- barrel_h thread_h 0.6mm)
             (thread
               :radius outer_r
               :pitch thread_pitch
               :length (+ thread_h 0.6mm)
               :depth thread_depth
               :base-width 1.65mm
               :crest-width 0.55mm)))
         (interior
           (translate 0 0 floor_t
             (cylinder inner_r (+ barrel_h 4mm)))))
    (difference (union lower_body threaded_neck) grip_flutes interior)))

(define-component threaded-cap
  ((number inner_r 22mm)
   (number wall 3mm)
   (number roof_t 3.2mm)
   (number thread_h 11mm)
   (number thread_pitch 3mm)
   (number thread_depth 1.15mm)
   (number thread_clearance 0.35mm))
  (let* ((outer_r (+ inner_r wall))
         (cap_outer_r (+ outer_r thread_depth 3.2mm))
         (cap_height (+ thread_h roof_t 1.6mm))
         (flute_count 24)
         (cap_blank
           (chamfer 1.2mm :edges "bottom"
             (cylinder cap_outer_r cap_height)))
         (grip_flutes
           (repeat-union i flute_count
             (rotate 0 0 (* i (/ 360deg flute_count))
               (translate (+ cap_outer_r 0.1mm) 0 2mm
                 (cylinder 0.9mm (- cap_height 4mm))))))
         (female_thread_cutter
           (translate 0 0 roof_t
             (union
               (cylinder (+ outer_r thread_clearance) (+ thread_h 3mm))
               (thread
                 :radius outer_r
                 :pitch thread_pitch
                 :length (+ thread_h 2.4mm)
                 :depth thread_depth
                 :base-width 1.65mm
                 :crest-width 0.55mm
                 :female #t
                 :clearance thread_clearance)))))
    (difference cap_blank grip_flutes female_thread_cutter)))

(model
  (meta :title "Knurled Threaded Filter Case")
  (params
    (number inner_radius 22mm :label "Inner radius" :min 15 :max 34 :step 1)
    (number thread_clearance 0.35mm :label "Thread radial clearance" :min 0.2 :max 0.55 :step 0.05)
    (toggle print_layout true :label "Print layout (changes export)"))

  (let* ((wall 3mm)
         (barrel_h 24mm)
         (thread_h 11mm)
         (roof_t 3.2mm)
         (cap_height (+ thread_h roof_t 1.6mm))
         (case_span (+ (* (+ inner_radius wall 4.5mm) 2) 10mm)))

    (part case_body
      (threaded-barrel :inner_r inner_radius :wall wall :barrel_h barrel_h :thread_h thread_h))

    (part screw_cap
      (let* ((cap (threaded-cap
                    :inner_r inner_radius
                    :wall wall
                    :roof_t roof_t
                    :thread_h thread_h
                    :thread_clearance thread_clearance)))
        (if print_layout
          (translate case_span 0 0 cap)
          (translate 0 0 (+ barrel_h roof_t 1.2mm)
            (rotate 180deg 0 0 cap))))))

  (view unscrewed_check
    (offset-part screw_cap 0 0 22mm))

  (verify
    (tag two-threaded-parts)
    (intent "Case body and screw cap must remain two distinct solids")
    (metric pieces (stl connected-component-count))
    (expect pieces (= 2)))

  (verify
    (tag closed-thread-surfaces)
    (metric bad_edges (stl non-manifold-edge-count))
    (expect bad_edges (= 0))))
```

[Download Knurled Threaded Filter Case](/docs/examples/2b1ee40c0fad-05-threaded-case.ecky)

### Workbench experiments {#threaded-case-experiments}

1. **Resize for a different object:** change `inner_radius` from `22` to `30` (a 60 mm interior pocket). Predict what stays invariant: wall thickness, thread pitch, thread depth, and radial clearance all remain unchanged while the barrel, flutes, cap, and print-layout spacing scale outward cleanly.
2. **Inspect thread engagement:** set `print_layout` to `false` and toggle `unscrewed_check` to watch how the male neck enters the female cap cavity.
3. **Check shell count:** run verification and confirm `two-threaded-parts` reports `2` and `closed-thread-surfaces` reports `0` non-manifold edges. Never fuse threaded mates into one part to silence a check—separate bodies are the whole point of a mechanism.
4. **Slicing note:** when exporting with `print_layout = true`, use "Split to Objects" in your slicer if you want to assign different filament colors to the barrel and cap, or configure `print.orca.json` for two-color 3MF export.
## Chapter 6: Print-in-Place Articulation

The previous chapter printed two separate parts and assembled them by hand. Print-in-place design pushes additive manufacturing one step further: interlocking parts are printed *already captured inside each other* in a single build, breaking free smoothly the moment the build plate cools.

In this chapter we engineer a **Print-in-Place Articulated Cable Chain**—an industrial drag-chain / flexible cable spine with a screw-down anchor head, five linked cable saddles, and a tapered `hull` tail end. Every joint is a captive ball-and-socket printed in a straight row, engineered from explicit angular clearance equations rather than guesswork.

![Studio render of the Print-in-Place Articulated Cable Chain showing the anchor head, five articulated cable-saddle links, and tapered tail end](/docs/assets/craft/ef92eb587020-06-articulated-chain.png)

### Anatomy of a captive ball-and-socket joint {#captive-joint-anatomy}

Look closely at the cross-section of two neighboring links. Link *N* carries a solid ball (`ball_r = 4.2 mm`) on a short obround neck; Link *N + 1* wraps a hollow cylindrical socket housing around that ball.

![Cross-section diagram of a print-in-place captive ball joint showing ball radius, spherical cavity clearance, unbroken upper and lower retaining lips, neck window, and flat bed clip](/docs/assets/diagrams/302fa08cef00-captive-ball-joint.svg)

Three simultaneous geometric constraints make the joint work:

| Derived binding | Formula | Physical job |
| --- | --- | --- |
| `cavity_r` | `(+ ball_r joint_clearance)` | Empty spherical shell around the ball (`4.75 mm` at `0.55 mm` clearance) so the links never fuse. |
| `throat_r` | `3.1 mm` (`< ball_r`) | Upper opening narrower than the ball diameter (`6.2 mm < 8.4 mm`) so the ball stays permanently captive. |
| `win_bot` / `win_top` | `1.8 mm` / `(- socket_h 1.8mm)` | Leaves unbroken 1.8 mm retaining lips below and above the side neck slot. |

If the neck slot cuts through either retaining lip, the cage spreads under load and pops open. If `cavity_r` drops too close to `ball_r`, filament bridging welds the ball to the socket wall during printing.

### Sweep a kinematic clearance envelope with `linspace` and `map` {#kinematic-envelope}

A straight rectangular slot lets the neck exit the socket, but the moment you bend the chain sideways the neck slams into the sharp corner of the slot wall.

Instead of approximating the side window with a single oversized box (which weakens the socket walls), we generate the exact swept fan swept out by the neck as it rotates from `-yaw_limit` (`-32deg`) to `+yaw_limit` (`+32deg`):

```scheme
(shape neck_cutter_base
  (translate (- cutter_len) 0 win_center
    (rotate 90deg 0 90deg
      (extrude
        (rounded-rect (* passage_half_w 2) win_h 1mm)
        cutter_len))))
(shape neck_window
  (translate socket_x 0 0
    (apply union
      (map (lambda (yaw) (rotate 0 0 yaw neck_cutter_base))
        (linspace (- yaw_limit) yaw_limit 7)))))
```

Read that expression from the inside out:

1. `(linspace (- yaw_limit) yaw_limit 7)` produces seven evenly spaced angles from `-32deg` to `+32deg` inclusive.
2. `(map (lambda (yaw) ...) ...)` rotates `neck_cutter_base` to each angle around Z.
3. `(apply union ...)` fuses all seven rotated cutters into one smooth fan-shaped passage before subtracting it from the socket housing.

A second derived cylinder, `body_relief_r`, trims the rear of the neighboring link housing using `cos` and `sin` of `pitch_limit` (`18deg`) so the outer socket cylinder clears the body during vertical pitch articulation too.

Reference: [linspace](/docs/core-expression-and-math-library/#linspace), [map](/docs/core-expression-and-math-library/#map), [apply](/docs/core-expression-and-math-library/#apply), [slot-overall](/docs/primitive-solids-and-sketches/#slot-overall).

### Anchor spheres to the print bed with `clip-plane` {#bed-adhesion}

A perfect sphere touches the print bed at a single mathematical point—zero area, instant detachment on layer three. Even a rounded link housing fails if its underside curves away too sharply from `Z = 0`.

Ecky's `clip-plane` trims any solid cleanly against an oriented half-space:

```scheme
(shape grounded_ball
  (union
    (clip-plane
      (translate ball_x 0 joint_z (sphere ball_r))
      :origin (list 0 0 ball_flat_z) :normal '(0 0 1) :keep "positive")
    (translate ball_x 0 0 (cylinder pedestal_r pedestal_h))))
```

Keeping `"positive"` above `Z = 0.7mm` flattens the steep overhang on the bottom of the ball, and a slim `pedestal` cylinder anchors that flat directly to `Z = 0`. Meanwhile, the socket's `bottom_throat_r` is sized from `pedestal_r` and `pitch_limit` so the socket clears the pedestal during printing and tilting while remaining strictly smaller than `ball_r`.

At the tail end of the chain, `(hull ...)` wraps two spheres of shrinking radius into a smooth aerodynamic taper, then `clip-plane` slices its underside flush with `Z = 0`:

```scheme
(shape tapered_nose
  (clip-plane
    (hull
      (translate 5mm 0 5.4mm (sphere 5.5mm))
      (translate 14mm 0 4.0mm (sphere 3.4mm)))
    :origin '(0 0 0) :normal '(0 0 1) :keep "positive"))
```

Reference: [clip-plane](/docs/booleans-and-transforms/#clip-plane), [hull](/docs/booleans-and-transforms/#hull), [linear-array](/docs/arrays-repetition-and-frames/#linear-array).

### Prove printability before exporting {#joint-coupon}

Notice two things in the `verify` clauses at the bottom of `06-articulated-chain.ecky`:

- `seven-moving-links` asserts `(stl connected-component-count) = 7` (1 anchor head + 5 middle links + 1 tail end). If any ball accidentally touches its socket wall, this count drops immediately.
- `grounded-links` asserts `(stl bed-contact-area-ratio middle_links) >= 0.12`, confirming the `clip-plane` flats actually put enough material on `Z = 0` to survive printing without a brim.

Before printing all seven links, calibrate `joint_clearance` with the two-link coupon—ten minutes of filament instead of an hour:

![Studio render of the Two-Link Captive Joint Coupon showing one ball link nested cleanly inside one socket link](/docs/assets/craft/110e3bfc200a-06-joint-coupon.png)

```scheme
; Chapter 6 Fit Coupon — Two-Link Captive Joint Test
; Print two links first to verify smooth articulation without fusing.

(define-component coupon-link
  ((number joint_clearance 0.55mm)
   (number yaw_limit 32deg)
   (number pitch_limit 18deg)
   (toggle has_socket true)
   (toggle has_ball true))
  (let* ((ball_r 4.2mm)
         (joint_z 5.4mm)
         (socket_wall 2.2mm)
         (cavity_r (+ ball_r joint_clearance))
         (socket_outer_r (+ cavity_r socket_wall))
         (socket_h 12.8mm)
         (throat_r 3.1mm)
         (socket_top_lever (- socket_h joint_z))
         (body_relief_r (+ joint_clearance
           (* socket_outer_r (cos (deg->rad pitch_limit)))
           (* socket_top_lever (sin (deg->rad pitch_limit)))))
         (ball_x 11.5mm)
         (socket_x -12.5mm)
         (neck_start 1.5mm)
         (neck_len (- ball_x neck_start))
         (neck_w 4.8mm)
         (neck_h 3.0mm)
         (win_bot 1.8mm)
         (win_top (- socket_h win_bot))
         (win_h (- win_top win_bot))
         (win_center (/ (+ win_top win_bot) 2))
         (passage_half_w (+ (/ neck_w 2) 1.2mm))
         (pedestal_r 1.5mm)
         (pedestal_h 1.4mm)
         (ball_flat_z 0.7mm)
         (bottom_throat_r (+ 0.35mm
           (* pedestal_r (cos (deg->rad pitch_limit)))
           (* joint_z (sin (deg->rad pitch_limit)))))
         (cutter_len 16mm))
    (build
      (shape housing
        (clip-plane
          (translate 0 0 5.4mm
            (chamfer 1.1mm :edges "top"
              (box 13mm 15mm 12.8mm :align '(center center center))))
          :origin '(0 0 0) :normal '(0 0 1) :keep "positive"))
      (shape body_relieved
        (if has_ball
          (difference housing
            (translate ball_x 0 -1mm (cylinder body_relief_r 16mm)))
          housing))
      (shape socket_shell
        (if has_socket
          (union body_relieved
            (translate socket_x 0 0 (cylinder socket_outer_r socket_h)))
          body_relieved))
      (shape socket_cavity
        (union
          (translate socket_x 0 joint_z (sphere cavity_r))
          (translate socket_x 0 joint_z (cylinder throat_r socket_h))
          (translate socket_x 0 -1mm (cylinder bottom_throat_r (+ win_bot 1mm)))))
      (shape neck_cutter_base
        (translate (- cutter_len) 0 win_center
          (rotate 90deg 0 90deg
            (extrude
              (rounded-rect (* passage_half_w 2) win_h 1mm)
              cutter_len))))
      (shape neck_window
        (translate socket_x 0 0
          (apply union
            (map (lambda (yaw) (rotate 0 0 yaw neck_cutter_base))
              (linspace (- yaw_limit) yaw_limit 7)))))
      (shape captive_socket
        (if has_socket
          (difference socket_shell socket_cavity neck_window)
          socket_shell))
      (shape grounded_ball
        (union
          (clip-plane
            (translate ball_x 0 joint_z (sphere ball_r))
            :origin (list 0 0 ball_flat_z) :normal '(0 0 1) :keep "positive")
          (translate ball_x 0 0 (cylinder pedestal_r pedestal_h))))
      (shape neck_bridge
        (translate neck_start 0 win_center
          (rotate 90deg 0 90deg
            (extrude (slot-overall neck_w neck_h) neck_len))))
      (result
        (if has_ball
          (union captive_socket neck_bridge grounded_ball)
          captive_socket)))))

(model
  (meta :title "Two-Link Captive Joint Coupon")
  (params
    (number joint_clearance 0.55mm :label "Joint radial clearance" :min 0.35 :max 0.8 :step 0.05))

  (part ball_link
    (coupon-link :joint_clearance joint_clearance :has_socket false))

  (part socket_link
    (translate 24mm 0 0
      (coupon-link :joint_clearance joint_clearance :has_ball false)))

  (verify
    (tag two-free-links)
    (metric pieces (stl connected-component-count))
    (expect pieces (= 2)))

  (verify
    (tag closed-coupon)
    (metric bad_edges (stl non-manifold-edge-count))
    (expect bad_edges (= 0))))
```

[Download Two-Link Captive Joint Coupon](/docs/examples/ba1aeaabe1a5-06-joint-coupon.ecky)

### Complete model {#articulated-chain-source}

```scheme
; Chapter 6 — Print-in-Place Articulated Cable Chain
; Captive ball-and-socket links, swept yaw windows, clip-plane flats, and bed-contact verification.

(define-component chain-link
  ((number joint_clearance 0.55mm)
   (number yaw_limit 32deg)
   (number pitch_limit 18deg)
   (toggle has_socket true)
   (toggle has_ball true))
  (let* ((ball_r 4.2mm)
         (joint_z 5.4mm)
         (socket_wall 2.2mm)
         (cavity_r (+ ball_r joint_clearance))
         (socket_outer_r (+ cavity_r socket_wall))
         (socket_h 12.8mm)
         (throat_r 3.1mm)
         (socket_top_lever (- socket_h joint_z))
         (body_relief_r (+ joint_clearance
           (* socket_outer_r (cos (deg->rad pitch_limit)))
           (* socket_top_lever (sin (deg->rad pitch_limit)))))
         (ball_x 11.5mm)
         (socket_x -12.5mm)
         (neck_start 1.5mm)
         (neck_len (- ball_x neck_start))
         (neck_w 4.8mm)
         (neck_h 3.0mm)
         (win_bot 1.8mm)
         (win_top (- socket_h win_bot))
         (win_h (- win_top win_bot))
         (win_center (/ (+ win_top win_bot) 2))
         (passage_half_w (+ (/ neck_w 2) 1.2mm))
         (pedestal_r 1.5mm)
         (pedestal_h 1.4mm)
         (ball_flat_z 0.7mm)
         (bottom_throat_r (+ 0.35mm
           (* pedestal_r (cos (deg->rad pitch_limit)))
           (* joint_z (sin (deg->rad pitch_limit)))))
         (cutter_len 16mm))
    (build
      (shape housing
        (clip-plane
          (translate 0 0 5.4mm
            (chamfer 1.1mm :edges "top"
              (box 13mm 15mm 12.8mm :align '(center center center))))
          :origin '(0 0 0) :normal '(0 0 1) :keep "positive"))
      (shape saddle_cut
        (translate 0 0 9.6mm
          (rotate 0 90deg 0
            (cylinder 3.4mm 16mm :align '(center center center)))))
      (shape body_sculpted
        (difference housing saddle_cut))
      (shape body_relieved
        (if has_ball
          (difference body_sculpted
            (translate ball_x 0 -1mm (cylinder body_relief_r 16mm)))
          body_sculpted))
      (shape socket_shell
        (if has_socket
          (union body_relieved
            (translate socket_x 0 0 (cylinder socket_outer_r socket_h)))
          body_relieved))
      (shape socket_cavity
        (union
          (translate socket_x 0 joint_z (sphere cavity_r))
          (translate socket_x 0 joint_z (cylinder throat_r socket_h))
          (translate socket_x 0 -1mm (cylinder bottom_throat_r (+ win_bot 1mm)))))
      (shape neck_cutter_base
        (translate (- cutter_len) 0 win_center
          (rotate 90deg 0 90deg
            (extrude
              (rounded-rect (* passage_half_w 2) win_h 1mm)
              cutter_len))))
      (shape neck_window
        (translate socket_x 0 0
          (apply union
            (map (lambda (yaw) (rotate 0 0 yaw neck_cutter_base))
              (linspace (- yaw_limit) yaw_limit 7)))))
      (shape captive_socket
        (if has_socket
          (difference socket_shell socket_cavity neck_window)
          socket_shell))
      (shape grounded_ball
        (union
          (clip-plane
            (translate ball_x 0 joint_z (sphere ball_r))
            :origin (list 0 0 ball_flat_z) :normal '(0 0 1) :keep "positive")
          (translate ball_x 0 0 (cylinder pedestal_r pedestal_h))))
      (shape neck_bridge
        (translate neck_start 0 win_center
          (rotate 90deg 0 90deg
            (extrude (slot-overall neck_w neck_h) neck_len))))
      (result
        (if has_ball
          (union captive_socket neck_bridge grounded_ball)
          captive_socket)))))

(model
  (meta :title "Print-in-Place Articulated Cable Chain")
  (params
    (number link_count 5 :label "Middle links" :min 2 :max 8 :step 1 :frozen true)
    (number joint_clearance 0.55mm :label "Joint radial clearance" :min 0.35 :max 0.8 :step 0.05)
    (number yaw_limit 32deg :label "Side sweep angle" :min 20 :max 40 :step 4)
    (number pitch_limit 18deg :label "Vertical sweep angle" :min 12 :max 24 :step 3))

  (let* ((link_pitch 24mm))
    (part anchor_head
      (build
        (shape root
          (chain-link
            :joint_clearance joint_clearance
            :yaw_limit yaw_limit
            :pitch_limit pitch_limit
            :has_socket false
            :has_ball true))
        (shape mount_tab
          (difference
            (translate -13mm 0 0 (extrude (rounded-rect 16mm 18mm 4mm) 4.2mm))
            (translate -15mm 0 -1mm (cylinder 2.2mm 7mm))))
        (result (union root mount_tab))))

    (part middle_links
      (translate link_pitch 0 0
        (linear-array link_count link_pitch 0 0
          (chain-link
            :joint_clearance joint_clearance
            :yaw_limit yaw_limit
            :pitch_limit pitch_limit))))

    (part tail_end
      (translate (* (+ link_count 1) link_pitch) 0 0
        (build
          (shape root
            (chain-link
              :joint_clearance joint_clearance
              :yaw_limit yaw_limit
              :pitch_limit pitch_limit
              :has_ball false))
          (shape tapered_nose
            (clip-plane
              (hull
                (translate 5mm 0 5.4mm (sphere 5.5mm))
                (translate 14mm 0 4.0mm (sphere 3.4mm)))
              :origin '(0 0 0) :normal '(0 0 1) :keep "positive"))
          (result (union root tapered_nose))))))

  (verify
    (tag seven-moving-links)
    (intent "Anchor head, 5 middle links, and tail end must stay 7 separate moving solids")
    (metric pieces (stl connected-component-count))
    (expect pieces (= 7)))

  (verify
    (tag closed-chain-surfaces)
    (metric bad_edges (stl non-manifold-edge-count))
    (expect bad_edges (= 0)))

  (verify
    (tag grounded-links)
    (intent "Every link must maintain flat bed contact for reliable printing")
    (metric contact (stl bed-contact-area-ratio middle_links))
    (expect contact (>= 0.12))))
```

[Download Print-in-Place Articulated Cable Chain](/docs/examples/be0aae8cf5ae-06-articulated-chain.ecky)

### Workbench experiments {#articulated-chain-experiments}

1. **Inspect the clearance gap up close:** open `06-joint-coupon.ecky`, orbit directly overhead looking down the socket throat, and watch the ball sit centered with uniform empty space on all sides. Increase `joint_clearance` from `0.55` to `0.75` and note that the cavity expands while the ball stays fixed at `4.2 mm`.
2. **Test the bed-contact verifier:** in a copy of `06-articulated-chain.ecky`, lift `middle_links` by `0.5 mm` in Z. Verification catches the floating array via `bed-contact-area-ratio`. Restore `0`.
3. **Simulate a real collision:** temporarily change `link_pitch` from `24mm` to `21mm`. The neighboring housings now collide into each other and `seven-moving-links` fails because separate components merge. Restore `24mm`.
4. **Print check:** slice with 0.2 mm layers, 3 walls, **no supports**, and ensure "Detect thin walls" is on. Let the bed cool completely before gently flexing each joint side-to-side.
## Chapter 7: Procedural Geometry and Textured Walls

So far every surface we created was a classic engineering primitive: planes, cylinders, cones, fillets, helices. Yet because `.ecky` is a real functional language—with `lambda`, `map`, `for-compound`, trigonometric functions, deterministic hash noise, and native Voronoi tessellation—you can drive organic, sculptural, and acoustic/ventilation surfaces from compact mathematical rules.

In this chapter we build a three-part **Voronoi Lantern & Fluted Diffuser**: a helically twisted tea-light diffuser generated with `sampled-radial-loft`, an exact cellular perforated light screen built from `voronoi-cells` and `voronoi-cell`, and a chamfered base plinth with embossed `text`.

![Studio render of the Voronoi Lantern & Fluted Diffuser showing the helically fluted diffuser vessel, exact Voronoi perforated light screen, and stamped base plinth](/docs/assets/craft/48fe45ab6dad-07-voronoi-lantern.png)

### Sculpt continuous waves with `sampled-radial-loft` {#sampled-radial-loft}

A standard `revolve` keeps every horizontal cross-section circular. A `sampled-radial-loft` lets the radius be an arbitrary function of both the angle `theta` (in radians, `0..2π`) and the normalized height `fz` (`0..1`):

```scheme
(outer_vessel
  (sampled-radial-loft (theta z fz)
    :height height
    :z-steps 28
    :theta-steps 80
    :radius (+ base_radius
      (* 4.5mm (sin (* fz 3.14159265)))
      (* 1.6mm (smoothstep 0 0.18 fz)
        (sin (+ (* theta flute_count) (* fz 2.6)))))))
```

Break that radius formula into its three layered terms:

1. `base_radius` (`26 mm`): the base cylinder radius at `Z = 0` and `Z = height`.
2. `(* 4.5mm (sin (* fz pi)))`: a gentle barrel belly that swells outward by 4.5 mm at mid-height (`fz = 0.5`) and returns cleanly to `base_radius` at both rims.
3. `(* 1.6mm (smoothstep 0 0.18 fz) (sin (+ (* theta flute_count) (* fz 2.6))))`: ten smooth vertical ribs (`flute_count = 10`) that fade in cleanly above the base collar via `smoothstep` and twist steadily by `2.6` radians (~149°) as height climbs from bottom to top, keeping the bottom rim circular so it drops cleanly into `seat_pocket`.

To hollow the vessel into a translucent shade with a 3.5 mm floor, subtract a slightly smaller `sampled-radial-loft` starting at `Z = 3.5 mm` with `(- base_radius wall)` and slightly gentler flute amplitude so the inner wall never punches through the outer flutes.

Reference: [sampled-radial-loft](/docs/threads-meshes-and-procedural-ops/#sampled-radial-loft), [sin](/docs/core-expression-and-math-library/#sin), [pi](/docs/core-expression-and-math-library/#pi).

### Cut exact Voronoi cells without hand-tracing polygons {#voronoi-cells}

Organic perforated screens—speaker grilles, lamp shades, ventilated enclosures, lightweight panels—are painful to draw by hand in GUI CAD because every polygonal rib has to keep a uniform minimum wall width.

Ecky splits exact bounded Voronoi perforation into two clean primitives:

1. `(voronoi-cells rows cols dx dy amount seed)` generates a deterministic list of jittered 2D seed points. Passing the same integer `pattern_seed` always reproduces the exact same geometry—no random drift between saves or machines!
2. `(voronoi-cell sites idx bound_w bound_h inset)` computes the exact convex Voronoi polygon around site `idx`, clipped to the rectangular domain `bound_w × bound_h` and inset uniformly by `inset` (`1.35 mm`), guaranteeing a crisp `2.7 mm` minimum strut between every neighboring aperture!

```scheme
(sites (voronoi-cells 4 4 10mm 11mm 2.4mm pattern_seed))

(cell_cutters
  (for-compound (idx 16)
    (let* ((sx (list-ref (list-ref sites idx) 0))
           (sy (list-ref (list-ref sites idx) 1)))
      (translate (+ screen_x sx) sy -1mm
        (extrude
          (voronoi-cell sites idx (- panel_w 8mm) (- panel_h 8mm) 1.35mm)
          5.2mm)))))
```

Because `voronoi-cell` returns each inset polygon relative to `sites[idx]`, positioning each cutter with `(list-ref (list-ref sites idx) 0)` and `(list-ref (list-ref sites idx) 1)` directly from `sites` keeps every neighboring rib exactly `2.7 mm` wide with zero overlap. Notice also the boolean pattern: `for-compound` collects all 16 extruded cell prisms into a **single compound cutter**, and `(difference panel_blank cell_cutters)` performs **one n-ary subtraction**. That runs an order of magnitude faster than subtracting 16 cells one-by-one in a nested loop, and keeps the B-Rep topology clean.

Reference: [voronoi-cell](/docs/threads-meshes-and-procedural-ops/#voronoi-cell), [voronoi-cells](/docs/core-expression-and-math-library/#voronoi-cells), [for-compound](/docs/arrays-repetition-and-frames/#for-compound), [smoothstep](/docs/core-expression-and-math-library/#smoothstep).

### Emboss text and understand analytic vs. mesh outputs {#text-and-meshes}

On the chamfered `base_plinth`, we recess a seat pocket (`+ base_radius 0.5mm`) for the fluted diffuser and stamp an embossed maker mark cleanly on the front rim ledge:

```scheme
(maker_stamp
  (translate 0 (- (+ base_radius 5.0mm)) (- plinth_h 0.5mm)
    (extrude (text "ECKY" 3.8mm) 1.3mm)))
```

Just like sketches, `(text ...)` returns a 2D `Sketch` that you position and extrude—sinking it `0.6 mm` below the plinth top so it fuses cleanly into the solid.

Ecky also provides mesh-path procedural operators when you want fine continuous surface relief rather than crisp analytic B-Rep cuts:

- **`wall-pattern`** applies periodic implicit displacement fields (`gyroid`, `cellular`, `diamond`, `fbm`, `hammered`, `ribs`, `rings`, `spiral`, `schwarz-p`, `schwarz-d`, `neovius`) across a shell surface.
- **`protrude`** and **`heightfield`** turn grayscale raster images into continuous 3D reliefs and lithophanes.
- **`mesh` and `polyhedron`** construct custom validated indexed triangle geometry directly from vertex and triangle lists.

> **Export truth:** Operations that stay on the analytic B-Rep path (like `sampled-radial-loft`, `voronoi-cell`, and `text`) retain exact curved surfaces and export cleanly to **both STL and STEP**. Mesh-only operators (`wall-pattern`, `heightfield`, `protrude`, `mesh`) produce high-resolution STL meshes rather than analytic STEP NURBS surfaces. Choose the representation that matches how you plan to manufacture the part.

Reference: [text](/docs/primitive-solids-and-sketches/#text), [wall-pattern](/docs/threads-meshes-and-procedural-ops/#wall-pattern), [protrude](/docs/threads-meshes-and-procedural-ops/#protrude).

### Complete model {#voronoi-lantern-source}

```scheme
; Chapter 7 — Sculpted Fluted Vessel & Voronoi Lantern Screen
; Sampled radial lofts, Voronoi cellular cutouts, deterministic seeds, and embossed text.

(model
  (meta :title "Voronoi Lantern & Fluted Diffuser")
  (params
    (number height 78mm :label "Lantern height" :min 54 :max 110 :step 4)
    (number base_radius 26mm :label "Base radius" :min 20 :max 36 :step 2)
    (number flute_count 10 :label "Helical flutes" :min 6 :max 16 :step 2)
    (number pattern_seed 19 :label "Voronoi seed" :min 1 :max 99 :step 1))

  (let* ((wall 2.6mm)
         (plinth_h 7mm)
         (panel_w 46mm)
         (panel_h (- height plinth_h 12mm))
         (screen_x (+ base_radius 44mm))
         (sites (voronoi-cells 4 4 10mm 11mm 2.4mm pattern_seed)))

    (part fluted_diffuser
      (let* ((outer_vessel
               (sampled-radial-loft (theta z fz)
                 :height height
                 :z-steps 28
                 :theta-steps 80
                 :radius (+ base_radius
                   (* 4.5mm (sin (* fz 3.14159265)))
                   (* 1.6mm (smoothstep 0 0.18 fz)
                     (sin (+ (* theta flute_count) (* fz 2.6)))))))
             (inner_cavity
               (translate 0 0 3.5mm
                 (sampled-radial-loft (theta z fz)
                   :height (+ height 2mm)
                   :z-steps 20
                   :theta-steps 64
                   :radius (+ (- base_radius wall)
                     (* 4.5mm (sin (* fz 3.14159265)))
                     (* 1.1mm (smoothstep 0 0.18 fz)
                       (sin (+ (* theta flute_count) (* fz 2.6)))))))))
        (translate 0 0 (- plinth_h 2.4mm)
          (difference outer_vessel inner_cavity))))

    (part voronoi_screen
      (let* ((panel_blank
               (translate screen_x 0 0
                 (extrude (rounded-rect panel_w panel_h 4mm) 3.2mm)))
             (cell_cutters
               (for-compound (idx 16)
                 (let* ((sx (list-ref (list-ref sites idx) 0))
                        (sy (list-ref (list-ref sites idx) 1)))
                   (translate (+ screen_x sx) sy -1mm
                     (extrude
                       (voronoi-cell sites idx (- panel_w 8mm) (- panel_h 8mm) 1.35mm)
                       5.2mm))))))
        (difference panel_blank cell_cutters)))

    (part base_plinth
      (let* ((disc
               (chamfer 1.2mm :edges "top"
                 (cylinder (+ base_radius 9mm) plinth_h)))
             (seat_pocket
               (translate 0 0 (- plinth_h 2.5mm)
                 (cylinder (+ base_radius 0.5mm) 4mm)))
             (maker_stamp
               (translate 0 (- (+ base_radius 5.0mm)) (- plinth_h 0.5mm)
                 (extrude (text "ECKY" 3.8mm) 1.3mm))))
        (difference (union disc maker_stamp) seat_pocket))))

  (verify
    (tag three-lantern-parts)
    (intent "Fluted diffuser, Voronoi screen panel, and base plinth stay three separate solids")
    (metric pieces (stl connected-component-count))
    (expect pieces (= 3)))

  (verify
    (tag watertight-lantern)
    (metric bad_edges (stl non-manifold-edge-count))
    (expect bad_edges (= 0))))
```

[Download Voronoi Lantern & Fluted Diffuser](/docs/examples/876a6d6130bd-07-voronoi-lantern.ecky)

### Workbench experiments {#voronoi-lantern-experiments}

1. **Explore deterministic seeds:** change `pattern_seed` from `19` to `42`, then back to `19`. Every Voronoi cell reshapes immediately while keeping the outer 4 mm frame and 2.7 mm minimum strut width intact—and returning to `19` reproduces the exact byte-for-byte geometry.
2. **Tune the helical twist:** change `flute_count` from `10` to `16` and increase `height` to `96`. Observe how the twisted flutes tighten across the taller silhouette while the plinth seat pocket stays matched to `base_radius`.
3. **Swap `voronoi-cell` inset:** reduce the inset argument from `1.35mm` to `0.85mm` for delicate gossamer ribs, or raise it to `2.0mm` for a heavier architectural screen.
4. **Print check:** print `fluted_diffuser` in translucent natural PETG or matte ivory PLA (2 perimeters, 0% infill, LED tea-light only—never an open flame!).
## Chapter 8: Verification, Analysis, and Production Export

A pretty viewport screenshot is not engineering evidence. Before a load-bearing bracket goes on a wall, you want three guarantees: its dimensions and slots adjust cleanly without tearing the gusset, its boundary faces are explicitly named so a finite-element solver can check stress under load, and your CLI or 3MF build exports reproducible artifacts without manual clicking.

In this final chapter we build a **Gusseted Cantilever Shelf Bracket** that ties together semantic `feature` declarations, adjustable `slot-center-to-center` wall slots, durable `tag-face` selectors, an authored linear-static FEM `analysis` study, multi-clause `verify` contracts, and headless CLI / Orca 3MF production export.

![Studio render of the Gusseted Cantilever Shelf Bracket showing the wall mounting plate with vertical slots, weight-relieved triangular gusset, and shelf screw holes](/docs/assets/craft/846778779c79-08-cantilever-bracket.png)

### Declare semantic features and symmetric gussets {#feature-and-gusset}

Instead of a bare `(part bracket ...)`, we declare a semantic `feature` naming its engineering role and the primary parameters that govern it:

```scheme
(feature bracket
  :role "structural-support"
  :params (arm_length back_height width plate_t rib_t)
  ...)
```

A `feature` produces the exact same renderable solid as a `part`, while attaching structured metadata for workbench grouping, inspection tools, and external agents.

Look at how the diagonal structural gusset and its triangular weight-relief pocket are built:

```scheme
(gusset_outer
  (let* ((half_y (- (/ width 2) (/ rib_t 2)))
         (one_rib
           (rotate 90deg 0 0
             (extrude
               (polygon
                 (list
                   (list (- plate_t 1mm) 0mm)
                   (list (- arm_length 8mm) (- back_height plate_t -1mm))
                   (list (- plate_t 1mm) (- back_height plate_t -1mm))))
               rib_t
               :symmetric #t))))
    (union
      (translate 0 (- half_y) 0 one_rib)
      (translate 0 half_y 0 one_rib))))
```

Passing `:symmetric #t` to `extrude` extrudes half of `rib_t` in each direction from each rib's centerline, then mirrors the two side gussets to `±half_y` so they sit flush with the bracket's outer edges regardless of whether `rib_t` is `3 mm` or `8 mm`. Rotating `90deg` around X stands the XY triangle upright into the XZ plane—overlapping `wall_plate` and `shelf_arm` by `1 mm` along both legs before `union` fuses them cleanly down to `Z = 0`.

For wall fastening, vertical oblong slots built with `(slot-center-to-center 8mm 5.4mm)` let you level a shelf ±4 mm after drilling the wall anchors:

```scheme
(wall_slots
  (repeat-union i 2
    (let* ((z (+ 22mm (* i 44mm))))
      (translate -1mm 0 z
        (rotate 0 90deg 0
          (extrude (slot-center-to-center 8mm 5.4mm) (+ plate_t 3mm)))))))
```

Reference: [feature](/docs/forms-and-structure/#feature), [extrude](/docs/extrusion-paths-and-surfaces/#extrude), [slot-center-to-center](/docs/primitive-solids-and-sketches/#slot-center-to-center).

### Tag boundary faces and author an `analysis` contract {#tag-and-analysis}

To evaluate how a PETG shelf bracket handles a 60 N downward shelf load, a solver needs four explicit inputs: the part, its material properties, the fixed support faces, and the loaded faces.

First, bind durable face tags directly to the geometry using coarse directional selectors:

```scheme
(tag-face mounting_back :faces "x-min" bracket)
(tag-face load_shelf :faces "top" bracket)
```

Then wire those tags into a declarative `(analysis ...)` block inside the same `.ecky` file:

```scheme
(analysis bracket-static
  (linear-static :part bracket)
  (material petg-printed
    :young-modulus 2100MPa
    :poisson-ratio 0.35
    :density 1270kg-per-m3
    :yield-strength 45MPa)
  (volume-mesh :element tet4 :size 4mm)
  (fixed :faces (tag mounting_back))
  (surface-force :faces (tag load_shelf) :total [0N 0N (- load_n)])
  (solve :method sparse-direct))
```

Notice how `load_n` is declared in `(params ...)` with `:unit "N"`. Changing the load slider from `60 N` to `120 N` updates the study boundary condition directly—no external spreadsheet, no re-picking faces in a separate meshing tool after every geometry edit.

> **Engineering honesty:** Linear-static isotropic FEM treats printed PETG as a uniform solid. Real 3D prints are anisotropic and weakest across layer lines (`Z`). Print brackets **flat on their side** (so continuous perimeter loops run straight along both the wall plate, shelf arm, and diagonal gusset!) and validate critical loads physically.

Reference: [tag-face](/docs/forms-and-structure/#tag-face), [analysis](/docs/verify-and-analysis-clauses/#analysis).

### Write layered `verify` contracts with severities {#verify-severities}

In production parts, separate hard blockers (`severity error`) from advisory checks (`severity warning`):

```scheme
(verify
  (tag single-structural-part)
  (intent "Wall plate, shelf arm, and gusset must form one continuous solid")
  (severity error)
  (metric pieces (stl connected-component-count))
  (expect pieces (= 1)))

(verify
  (tag step-export-ready)
  (intent "Analytic B-Rep bracket retains exact STEP surfaces for engineering export")
  (severity error)
  (metric has_step (manifest has-step))
  (expect has_step (= true)))

(verify
  (tag stable-print-foot)
  (intent "Wall plate edge or print orientation maintains clean bed contact")
  (severity warning)
  (metric contact (stl bed-contact-area-ratio bracket))
  (expect contact (>= 0.08)))
```

Every `verify` clause documents *why* it exists (`intent`), how strongly it gates export (`severity`), what runtime metric it inspects (`metric`), and what predicate passes (`expect`). When a check only applies in one mode (such as print layout versus assembled preview), gate it with `(when (not assembly-preview))` or `:when (not assembly-preview)` using boolean parameter names plus `not`, `and`, or `or`; a false gate records explicit `skipped` evidence instead of a false failure. For pure parameter-space bounds before rendering, declare `:relations` in `(params ...)` with compound arithmetic expressions such as `(< (+ lip_overlap clearance) wall)`.

### Compile, render, and package from the command line {#cli-production}

Everything you build in the desktop workbench is equally reproducible from the `ecky` CLI—ideal for batch variants, version control, and automated checks:

```bash
# 1. Fast compile check (validates syntax, types, and port contracts)
ecky check 08-cantilever-bracket.ecky

# 2. Native Direct OCCT render with parameter overrides to STL + exact STEP
ecky render --backend native 08-cantilever-bracket.ecky \
  --param arm_length=140 \
  --param plate_t=8 \
  --stl bracket-140.stl \
  --step bracket-140.step \
  --json

# 3. Package rendered STLs into a slicer-ready Orca 3MF project
ecky print-3mf print.orca.json bracket-140.3mf bracket=bracket-140.stl
```

`ecky check` validates source compilation; `ecky render` builds exact STEP and tessellated STL artifacts; and `ecky print-3mf` merges your parts with an Orca printer/filament profile and optional layer pauses or filament changes.

### Complete model {#cantilever-bracket-source}

```scheme
; Chapter 8 — Gusseted Cantilever Shelf Bracket with FEM Analysis
; Semantic features, adjustable mounting slots, topology tags, verify contracts, and linear-static analysis.

(model
  (meta :title "Gusseted Cantilever Shelf Bracket")
  (params
    (number arm_length 115mm :label "Shelf arm length" :min 80 :max 160 :step 5)
    (number back_height 95mm :label "Wall plate height" :min 70 :max 135 :step 5)
    (number width 34mm :label "Bracket width" :min 24 :max 48 :step 2)
    (number plate_t 7mm :label "Plate thickness" :min 5 :max 12 :step 0.5)
    (number rib_t 4.5mm :label "Side gusset thickness" :min 3 :max 8 :step 0.5)
    (number load_n 60 :label "Design shelf load (N)" :min 20 :max 200 :step 10 :unit "N"))

  (tag-face mounting_back :faces "x-min" bracket)
  (tag-face load_shelf :faces "top" bracket)

  (feature bracket
    :role "structural-support"
    :params (arm_length back_height width plate_t rib_t)
    (let* ((wall_plate
             (box plate_t width back_height :align '(min center min)))
           (shelf_arm
             (translate 0 0 (- back_height plate_t)
               (box arm_length width plate_t :align '(min center min))))
           (gusset_outer
             (let* ((half_y (- (/ width 2) (/ rib_t 2)))
                    (one_rib
                      (rotate 90deg 0 0
                        (extrude
                          (polygon
                            (list
                              (list (- plate_t 1mm) 0mm)
                              (list (- arm_length 8mm) (- back_height plate_t -1mm))
                              (list (- plate_t 1mm) (- back_height plate_t -1mm))))
                          rib_t
                          :symmetric #t))))
               (union
                 (translate 0 (- half_y) 0 one_rib)
                 (translate 0 half_y 0 one_rib))))
           (relief_cut
             (rotate 90deg 0 0
               (extrude
                 (polygon
                   (list
                     (list (+ plate_t 12mm) 32mm)
                     (list (- arm_length 34mm) (- back_height plate_t 11mm))
                     (list (+ plate_t 12mm) (- back_height plate_t 11mm))))
                 (+ width 6mm)
                 :symmetric #t)))
           (raw_bracket
             (difference (union wall_plate shelf_arm gusset_outer) relief_cut))
           (wall_slots
             (repeat-union i 2
               (let* ((z (+ 22mm (* i 44mm))))
                 (translate -1mm 0 z
                   (rotate 0 90deg 0
                     (extrude (slot-center-to-center 8mm 5.4mm) (+ plate_t 3mm)))))))
           (shelf_holes
             (repeat-union i 2
               (let* ((x (+ 34mm (* i (- arm_length 54mm)))))
                 (translate x 0 (- back_height plate_t 1mm)
                   (cylinder 2.6mm (+ plate_t 3mm)))))))
      (difference raw_bracket wall_slots shelf_holes)))

  (analysis bracket-static
    (linear-static :part bracket)
    (material petg-printed
      :young-modulus 2100MPa
      :poisson-ratio 0.35
      :density 1270kg-per-m3
      :yield-strength 45MPa)
    (volume-mesh :element tet4 :size 4mm)
    (fixed :faces (tag mounting_back))
    (surface-force :faces (tag load_shelf) :total [0N 0N (- load_n)])
    (solve :method sparse-direct))

  (verify
    (tag single-structural-part)
    (intent "Wall plate, shelf arm, and gusset must form one continuous solid")
    (severity error)
    (metric pieces (stl connected-component-count))
    (expect pieces (= 1)))

  (verify
    (tag watertight-bracket)
    (severity error)
    (metric bad_edges (stl non-manifold-edge-count))
    (expect bad_edges (= 0)))

  (verify
    (tag step-export-ready)
    (intent "Analytic B-Rep bracket retains exact STEP surfaces for engineering export")
    (severity error)
    (metric has_step (manifest has-step))
    (expect has_step (= true)))

  (verify
    (tag stable-print-foot)
    (intent "Wall plate edge or print orientation maintains clean bed contact")
    (severity warning)
    (metric contact (stl bed-contact-area-ratio bracket))
    (expect contact (>= 0.08))))
```

[Download Gusseted Cantilever Shelf Bracket](/docs/examples/e1821eec3776-08-cantilever-bracket.ecky)

### Workbench experiments {#cantilever-bracket-experiments}

1. **Generate a heavy-duty variant:** raise `arm_length` to `150`, `back_height` to `120`, `plate_t` to `9`, and `rib_t` to `8`. Confirm that the triangular weight-relief cutout scales cleanly inside the larger gusset and both shelf holes stay clear of the rib tip.
2. **Verify exact STEP preservation:** run model verification and confirm `step-export-ready` passes (`manifest has-step = true`). Export `.step` and inspect the analytic cylindrical holes and planar faces in any mechanical CAD viewer.
3. **Break the relief triangle:** increase the `relief_cut` height so it pierces through the top of the shelf arm. Observe how visual inspection and FEM mesh checks immediately reveal the compromised load path.
4. **Orient for anisotropic strength:** before slicing, rotate the exported STL `90deg` around X so the bracket prints flat on its side with continuous perimeters spanning the entire L-shape and diagonal strut.

---

You have now walked the complete arc of Ecky CAD: from overlapping primitives and concentric sketches, through revolved vessels, swept handles, typed component ports, printable threads, captive print-in-place joints, and exact Voronoi tessellations, to verified, FEM-annotated production hardware. Keep the [Language Reference](/docs/) open beside your editor as a fast dictionary whenever you design your next part.
