---
id: craft-07-procedural-surfaces
title: Chapter 7: Procedural Geometry and Textured Walls
---

# Chapter 7: Procedural Geometry and Textured Walls

So far every surface we created was a classic engineering primitive: planes, cylinders, cones, fillets, helices. Yet because `.ecky` is a real functional language—with `lambda`, `map`, `for-compound`, trigonometric functions, deterministic hash noise, and native Voronoi tessellation—you can drive organic, sculptural, and acoustic/ventilation surfaces from compact mathematical rules.

In this chapter we build a three-part **Voronoi Lantern & Fluted Diffuser**: a helically twisted tea-light diffuser generated with `sampled-radial-loft`, an exact cellular perforated light screen built from `voronoi-cells` and `voronoi-cell`, and a chamfered base plinth with embossed `text`.

![Studio render of the Voronoi Lantern & Fluted Diffuser showing the helically fluted diffuser vessel, exact Voronoi perforated light screen, and stamped base plinth](../assets/craft/07-voronoi-lantern.png)

## Sculpt continuous waves with `sampled-radial-loft` {#sampled-radial-loft}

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

## Cut exact Voronoi cells without hand-tracing polygons {#voronoi-cells}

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

## Emboss text and understand analytic vs. mesh outputs {#text-and-meshes}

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

## Complete model {#voronoi-lantern-source}

<!-- example: ../examples/craft/07-voronoi-lantern.ecky -->

[Download Voronoi Lantern & Fluted Diffuser](../examples/craft/07-voronoi-lantern.ecky)

## Workbench experiments {#voronoi-lantern-experiments}

1. **Explore deterministic seeds:** change `pattern_seed` from `19` to `42`, then back to `19`. Every Voronoi cell reshapes immediately while keeping the outer 4 mm frame and 2.7 mm minimum strut width intact—and returning to `19` reproduces the exact byte-for-byte geometry.
2. **Tune the helical twist:** change `flute_count` from `10` to `16` and increase `height` to `96`. Observe how the twisted flutes tighten across the taller silhouette while the plinth seat pocket stays matched to `base_radius`.
3. **Swap `voronoi-cell` inset:** reduce the inset argument from `1.35mm` to `0.85mm` for delicate gossamer ribs, or raise it to `2.0mm` for a heavier architectural screen.
4. **Print check:** print `fluted_diffuser` in translucent natural PETG or matte ivory PLA (2 perimeters, 0% infill, LED tea-light only—never an open flame!).
