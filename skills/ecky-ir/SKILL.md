---
name: ecky-ir
description: Read and author Ecky IR source. Use when working with .ecky models, params, components, selectors, exact CAD ops, or verify clauses.
---

# Ecky IR

Use this skill for `.ecky` source work: write, review, refactor, or explain
Ecky models.

Read first:

- `public/docs/ecky-ir.md`
- `docs/books/ecky-ir/index.md`
- `docs/generated/ecky-agent-system-prompt.md`

## Core rules

- Output one complete `(model ...)` program. Never put `(define ...)` inside
  `(model ...)`; place reusable pure `(define ...)` helpers and
  `define-component` declarations above `(model ...)`.
- `params` are user-visible controls and model signature. Do not replace them
  with `let`. Declare cross-parameter invariants with `:relations` using `<`,
  `<=`, `>`, or `>=` — operands support parameter keys, numbers, and arithmetic
  expressions (`+`, `-`, `*`, `/`, `min`, `max`, `abs`, `sqrt`), e.g.
  `:relations ((< (+ lip-overlap clearance) wall))`.
- Use `let` / `let*` for local derived values only. `let` is parallel; use
  `let*` when later bindings depend on earlier ones.
- Keep part ids, feature ids, selector ids, and binding names stable.
- Prefer `repeat`, `(for-union (index count) body)`,
  `(for-compound (index count) body)`, array forms, or component instances for
  repeated geometry. For arbitrary lists, use
  `(apply union (map (lambda (x) ...) items))` — never `(for-union (range n) (lambda ...))`.
- Use per-corner `:radii` on `rounded-rect` (`:radii '(r-bl r-br r-tr r-tl)`)
  and `rounded-polygon` (`:radii '(r0 r1 ...)`, `0` = sharp corner) instead of
  gluing separate profiles.
- Use `(empty)` as the neutral identity branch in `(if cond feature (empty))`
  inside `union`, `difference` cutters, `compound`, transforms, and `extrude`.
- Combine coplanar 2D sketches directly with `union`, `difference`,
  `intersection`, or `xor` before `extrude` (never mix `Sketch` and `Solid` in
  one boolean). Pass `:plane xy|yz|xz` to 2D sketch primitives (`circle`,
  `ellipse`, `rectangle`, `rounded-rect`, `rounded-polygon`, `polygon`,
  `slot-overall`, `slot-arc`, `profile`) or `extrude`; `extrude` follows the
  plane normal (`+Z` on `xy`, `+X` on `yz`, `-Y` on `xz`) without manual
  rotations.
- Name fit-critical dimensions and relations. Do not bury them in anonymous
  offsets.
- Keep `verify` clauses measurable. Gate mode-specific checks with
  `(when bool-expr)` or `:when bool-expr` (boolean params plus `not`, `and`,
  `or`). Fix geometry or parameters when a clause fails; do not weaken the
  check to make it pass.

## Language workflow

1. Identify the user-visible signature first: `params`, `feature :params`, or
   component signature entries.
2. Separate signature values from internal math. Signature values belong in
   `params`; derived values belong in `let*`.
3. Check op signatures in the reference before inventing syntax.
4. Respect backend support. If the active backend rejects an op, change the op
   or backend.
5. Prefer stable semantic bindings over topology indices.

## Good shape

```scheme
(model
  (params
    (number width 60mm :label "Width" :min 20 :max 120 :step 1)
    (number height 40mm :label "Height" :min 10 :max 80 :step 1)
    (number wall 3mm :label "Wall" :min 1.5 :max 8 :step 0.5)
    (number detent 0mm :label "Detent height" :min 0 :max 3 :step 0.5)
    :relations ((< (* 2 wall) width)))
  (verify
    (tag watertight)
    (metric bad-edges (stl non-manifold-edge-count))
    (expect bad-edges (= 0)))
  (part body
    (let* ((outer (rounded-rect width height :radii '(8mm 8mm 3mm 3mm)))
           (window (slot-overall 18mm 6mm :plane yz)))
      (union
        (difference
          (extrude outer 12mm)
          (translate 0 0 6mm (extrude window (+ width 4mm) :symmetric #t)))
        (if (> detent 0)
            (translate 0 0 12mm (box 6mm 6mm detent))
            (empty))))))
```

## Bad shape

- `let` used where the user should see a knob.
- hard-coded fit dimensions that should be adjustable.
- anonymous repeated geometry blocks copied by hand.
- raw topology ids treated as stable authoring intent.

