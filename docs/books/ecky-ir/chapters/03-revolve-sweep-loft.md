---
id: craft-03-revolve-sweep-loft
title: Chapter 3: Curves, Profiles, and Swept Form
---

# Chapter 3: Curves, Profiles, and Swept Form

Extruding a flat profile along Z produces prismatic parts—walls are vertical, cross-sections stay constant. Yet many of the most satisfying physical objects taper, flare, spin around a central axis, or bend gracefully through three-dimensional space.

In this chapter we design a **Fluted Pour-Over Coffee Dripper & Carafe Collar**. It combines four distinct 3D surface generators in one cohesive object: `revolve` for the conical brewer body, `torus` for a smooth drinking-grade upper rim, `sweep` along a cubic `bezier-path` for the curved handle, and `loft` to transition the hexagonal carafe collar cleanly into a circular dripper seat.

![Studio render of the Fluted Pour-Over Coffee Dripper with interior extraction ribs, swept curved handle, and hexagonal carafe collar](../assets/craft/03-pour-over-funnel.png)

## Spin a 2D wall cross-section with `revolve` {#revolve-cone}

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

## Compute trig once to align angled ribs {#radial-ribs}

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

## Sweep a profile along a 3D Bézier curve {#sweep-bezier}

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

## Blend dissimilar outlines with `loft` {#loft-collar}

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

## Complete model {#pour-over-source}

<!-- example: ../examples/craft/03-pour-over-funnel.ecky -->

[Download Fluted Pour-Over Dripper](../examples/craft/03-pour-over-funnel.ecky)

## Workbench experiments {#pour-over-experiments}

1. **Change extraction geometry:** set `rib_count` to `18` and `cone_height` to `80`. Inspect the interior from above: all 18 ribs stay pinned cleanly along the steeper cone wall, and the handle's upper attachment follows `cone_height` automatically.
2. **Explore `loft` profiles:** swap `(regular-polygon 6 ...)` in `carafe_collar` to `(regular-polygon 8 ...)` or `(rounded-rect 44mm 44mm 8mm)`. Watch how `loft` blends arbitrary closed profiles smoothly into the circular top collar.
3. **Use the preview view:** activate `seated_on_collar` to slide the hexagonal carafe collar directly beneath the dripper spout for fit inspection while keeping both parts resting flat on `Z = 0` for printing.
4. **Watch for axis crossings in `revolve`:** temporarily set `bottom_radius` to `-2mm`. Observe how the kernel rejects a self-intersecting revolved profile—every vertex of a 360° revolve profile must remain on the non-negative side of the revolution axis (`x >= 0`). Restore `15mm`.
