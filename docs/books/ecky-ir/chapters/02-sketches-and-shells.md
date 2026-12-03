---
id: craft-02-sketches-and-shells
title: Chapter 2: Sketches, Profiles, and Hollowing
---

# Chapter 2: Sketches, Profiles, and Hollowing

Boxes and cylinders only get you halfway to parts people want to touch. Real enclosures, cases, and trays start in two dimensions: an outer contour with generous corner radii, an inset wall derived cleanly from that contour, and a mating lid whose registration lip tracks the exact interior opening.

In this chapter we build a **Valet Catchall Tray & Lipped Lid** for keys, coins, and a watch. It introduces the clean separation between `Sketch` values (flat 2D geometry in XY) and `Solid` values (3D volume), plus the discipline of driving a two-part sliding fit from a single named clearance parameter.

![Studio render of the Valet Catchall Tray with its lipped lid seated on top](../assets/craft/02-valet-tray-assembled.png)

## Separate 2D sketches from 3D solids {#sketches-vs-solids}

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

![Cross-section diagram showing tray wall thickness, floor thickness, lid registration lip, and radial lid_clearance](../assets/diagrams/clearance-and-shell.svg)

If you later thicken `wall` from `3 mm` to `4.5 mm`, you do not touch the lid code at all. `cavity_profile`, `lip_outer`, and `lip_inner` all contract together, preserving the exact `0.35 mm` radial gap around the entire perimeter.

Three sketch tools keep complex enclosures compact without extra 3D glue:

- **Per-corner radii (`:radii`):** when bottom and top corners need different radii (for instance a contoured device shell), pass `:radii '(r-bl r-br r-tr r-tl)` to `rounded-rect` or per-vertex `:radii '(r0 r1 ...)` to `rounded-polygon` (`0` leaves a corner sharp).
- **2D sketch booleans and vertical planes (`:plane`):** combine coplanar sketches directly with `union`, `difference`, `intersection`, or `xor` before `extrude`, or place side-wall cutouts directly on `yz` / `xz` (`(extrude (slot-overall 14mm 6mm :plane yz) 10mm :symmetric #t)`) so `extrude` follows the plane normal without manual rotation.
- **Conditional features (`(empty)`):** when an optional rib, detent, or boss is guarded by `(if (> bump 0) ... (empty))`, `(empty)` acts as an identity operand in `union`, `difference` cutters, `compound`, and transforms.

Reference: [rounded-rect](/docs/primitive-solids-and-sketches/#rounded-rect), [empty](/docs/primitive-solids-and-sketches/#empty), [offset](/docs/extrusion-paths-and-surfaces/#offset), [profile](/docs/primitive-solids-and-sketches/#profile), [extrude](/docs/extrusion-paths-and-surfaces/#extrude).

## Cut a clean cavity, add a divider and finger scoop {#tray-features}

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

## Build the lid with `profile :outer :holes` {#profile-with-holes}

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

## Separate print layout from preview inspection {#layout-vs-view}

An assembled lid rests upside down on top of the tray, suspended in mid-air if exported directly to a slicer. Printed flat on its top face beside the tray, both parts need zero supports.

![Studio render of the Valet Catchall Tray and Lid laid flat side-by-side in supportless print layout](../assets/craft/02-valet-tray-print.png)

Ecky gives you two deliberately distinct tools for placement:

- **Export-changing parameter (`toggle print_layout`):** rotates the lid onto its flat face and translates it beside the tray (`+ tray_depth 14mm`). Because this lives inside `(part lid ...)`, it changes the exported STL/STEP coordinates. Flip `print_layout` to `true` before exporting for slicing.
- **Preview-only view (`view inspect_inside`):** lifts the lid vertically by `34mm` purely inside the viewport so you can inspect the divider and registration lip without ever mutating exported geometry:

```scheme
(view inspect_inside
  (offset-part lid 0 0 34mm))
```

> **Design rule:** Never rely on a `view` to position parts for printing, and never leave an exploded `translate` inside a `part` when you meant a temporary visual check.

Reference: [view](/docs/forms-and-structure/#view), [toggle](/docs/params-and-controls/#toggle).

## Complete model {#valet-tray-source}

<!-- example: ../examples/craft/02-valet-tray.ecky -->

[Download Valet Catchall Tray & Lid](../examples/craft/02-valet-tray.ecky)

## Workbench experiments {#valet-tray-experiments}

1. **Stress-test wall thickness:** increase `wall` from `3.0` to `4.5` while `print_layout` is `false`. Activate the `inspect_inside` view and verify that the lid's registration lip shrunk inward automatically alongside the tray cavity.
2. **Switch between inspection and slicing:** toggle `print_layout` on and off. Observe how the lid flips 180° around X so its chamfered cap lies flat on `Z = 0` with the lip pointing upward—zero overhangs, zero supports.
3. **Break the divider clearance on purpose:** remove `lip_height` from the divider's height formula so the divider rises to the rim. In assembled mode, the lid's inner lip now collides with the divider! If you unioned them in a collision check, `connected-component-count` would drop from 2 to 1. Restore the clearance.
4. **Tune the sliding fit:** for a loose drop-on lid in PLA/PETG, `0.35 mm` radial clearance works cleanly on most 0.4 mm nozzle printers; for a snug friction fit, try `0.20–0.25 mm` on a quick 10 mm tall corner test cut first.
