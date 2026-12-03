---
id: craft-08-verification-and-production
title: Chapter 8: Verification, Analysis, and Production Export
---

# Chapter 8: Verification, Analysis, and Production Export

A pretty viewport screenshot is not engineering evidence. Before a load-bearing bracket goes on a wall, you want three guarantees: its dimensions and slots adjust cleanly without tearing the gusset, its boundary faces are explicitly named so a finite-element solver can check stress under load, and your CLI or 3MF build exports reproducible artifacts without manual clicking.

In this final chapter we build a **Gusseted Cantilever Shelf Bracket** that ties together semantic `feature` declarations, adjustable `slot-center-to-center` wall slots, durable `tag-face` selectors, an authored linear-static FEM `analysis` study, multi-clause `verify` contracts, and headless CLI / Orca 3MF production export.

![Studio render of the Gusseted Cantilever Shelf Bracket showing the wall mounting plate with vertical slots, weight-relieved triangular gusset, and shelf screw holes](../assets/craft/08-cantilever-bracket.png)

## Declare semantic features and symmetric gussets {#feature-and-gusset}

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

## Tag boundary faces and author an `analysis` contract {#tag-and-analysis}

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

## Write layered `verify` contracts with severities {#verify-severities}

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

## Compile, render, and package from the command line {#cli-production}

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

## Complete model {#cantilever-bracket-source}

<!-- example: ../examples/craft/08-cantilever-bracket.ecky -->

[Download Gusseted Cantilever Shelf Bracket](../examples/craft/08-cantilever-bracket.ecky)

## Workbench experiments {#cantilever-bracket-experiments}

1. **Generate a heavy-duty variant:** raise `arm_length` to `150`, `back_height` to `120`, `plate_t` to `9`, and `rib_t` to `8`. Confirm that the triangular weight-relief cutout scales cleanly inside the larger gusset and both shelf holes stay clear of the rib tip.
2. **Verify exact STEP preservation:** run model verification and confirm `step-export-ready` passes (`manifest has-step = true`). Export `.step` and inspect the analytic cylindrical holes and planar faces in any mechanical CAD viewer.
3. **Break the relief triangle:** increase the `relief_cut` height so it pierces through the top of the shelf arm. Observe how visual inspection and FEM mesh checks immediately reveal the compromised load path.
4. **Orient for anisotropic strength:** before slicing, rotate the exported STL `90deg` around X so the bracket prints flat on its side with continuous perimeters spanning the entire L-shape and diagonal strut.

---

You have now walked the complete arc of Ecky CAD: from overlapping primitives and concentric sketches, through revolved vessels, swept handles, typed component ports, printable threads, captive print-in-place joints, and exact Voronoi tessellations, to verified, FEM-annotated production hardware. Keep the [Language Reference](/docs/) open beside your editor as a fast dictionary whenever you design your next part.
