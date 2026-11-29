---
id: craft-01-first-part
title: Chapter 1: Solids, Axes, and Overlap
---

# Chapter 1: Solids, Axes, and Overlap

Every desk accumulates three or four USB cables that slide behind the table the moment you unplug a laptop. A weighted cable comb solves the problem cleanly: a low plinth that sits flat on the desk, an upper block cut with keyhole channels slightly narrower at the mouth than the cable jacket, and a raised rear lip that keeps connectors from tipping backward.

It is also the ideal first parametric part. There are no curved lofts or complex assemblies yet—just boxes, cylinders, transforms, booleans, and one loop—yet every habit you build here carries directly into multi-part mechanisms later in the book.

![Studio render of the Weighted Desk Cable Comb showing its beveled plinth, rear lip, and five keyhole cable channels](../assets/craft/01-cable-comb.png)

## Think in print-bed coordinates {#axes-and-origin}

Before writing a single primitive, anchor the coordinate system in your head. Imagine standing in front of a 3D printer build plate:

- **+X** runs left to right across the bed.
- **+Y** runs away from you toward the rear of the bed.
- **+Z** rises straight up from the build plate (`Z = 0`).

In Ecky, solid primitives follow a predictable default alignment: `(box w d h)` and `(cylinder r h)` center themselves on X and Y, while resting their bottom face flat on `Z = 0`. That default matches how parts print—most solids grow upward from the bed. When you want a different anchor, pass `:align '(x y z)` where each axis is `min`, `center`, or `max`.

![Diagram of right-handed Z-up print-bed axes, :align options along one axis, and boolean overlap versus coplanar touching](../assets/diagrams/axes-and-alignment.svg)

> **Design rule:** Always ask two questions before calling `union` or `difference`. First: do two joined solids actually share volume, or do their faces merely kiss? Coplanar kissing faces are numerically fragile and often leave two disconnected shells. Second: does every cutter overshoot the surface it pierces? Extending a cutter 1 mm past a face prevents paper-thin zero-thickness skins.

## Derive dimensions from physical inputs {#parametric-inputs}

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

## Stack overlapping solids, then dress the edges {#stacking-and-overlap}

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

## Repeat one keyhole cutter across the comb {#repeat-union}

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

## State what must stay true with `verify` {#verify-basics}

At the bottom of the model sit three `verify` clauses:

- `single-connected-body` asserts `(stl connected-component-count) = 1`. If you accidentally lift `rear_lip` above the body without overlap, this check catches the floating piece.
- `watertight-mesh` asserts `(stl non-manifold-edge-count) = 0`.
- `grounded-base` asserts `(stl bed-contact-area-ratio cable_comb) >= 0.25`, confirming the chamfered plinth still sits solidly on the print bed.

> **Important distinction:** Declaring a `verify` block writes the contract; running verification after rendering produces the evidence. A passing check verifies only what it measures—it proves the comb is watertight and connected, not that your specific USB-C cable snaps in with your favorite resistance.

Reference: [verify](/docs/verify-and-analysis-clauses/#verify), [metric](/docs/verify-and-analysis-clauses/#metric).

## Complete model {#cable-comb-source}

<!-- example: ../examples/craft/01-cable-comb.ecky -->

[Download Weighted Desk Cable Comb](../examples/craft/01-cable-comb.ecky)

## Workbench experiments {#cable-comb-experiments}

1. **Scale the comb:** open the model and change `slot_count` from `5` to `7`, and `cable_diameter` from `5.5` to `7.0`. Predict before rendering: the plinth widens symmetrically on both sides, the five slots become seven, and every channel mouth widens proportionally without colliding with the outer end margins.
2. **Watch `verify` catch an overlap bug:** temporarily change the Z translation of `rear_lip` from `(- body_height 1mm)` to `(+ body_height 2mm)`. Render and run verification. The geometry still builds, but `single-connected-body` fails because the mesh now contains two disconnected shells. Restore `(- body_height 1mm)`.
3. **Inspect cutter overshoot:** change the cutter height from `(+ body_height 6mm)` to `(- body_height base_height)` so the top face of the cutter lands flush with the top of `upper_block`. Notice how flush coplanar cuts invite visual artifacts or zero-thickness caps. Restore the overshoot.
4. **Print check:** slice at 0.2 mm layer height with 3 perimeters and 20% gyroid infill (or add a pause to drop M6 nuts or steel washers inside a cavity if you want extra desk weight).
