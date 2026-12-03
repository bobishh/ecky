# Ecky Language Reference

Exact forms, signatures, coordinate rules, selectors, components, and verification grammar for `.ecky` parametric CAD source.

## Operation Index

Every callable form and operation supported by the compiler. Select a name to jump straight to its signature and example.

<!-- ECKY_GENERATED_OP_INDEX_START -->
| Form | Reference |
| --- | --- |
| [`*`](#) | Core Expression and Math Library |
| [`+`](#) | Core Expression and Math Library |
| [`-`](#) | Core Expression and Math Library |
| [`/`](#) | Core Expression and Math Library |
| [`<`](#) | Core Expression and Math Library |
| [`<=`](#) | Core Expression and Math Library |
| [`=`](#) | Core Expression and Math Library |
| [`>`](#) | Core Expression and Math Library |
| [`>=`](#) | Core Expression and Math Library |
| [`abs`](#abs) | Core Expression and Math Library |
| [`analysis`](#analysis) | Verify and Analysis Clauses |
| [`and`](#and) | Core Expression and Math Library |
| [`append`](#append) | Core Expression and Math Library |
| [`apply`](#apply) | Core Expression and Math Library |
| [`arc-array`](#arc-array) | Arrays, Repetition, and Frames |
| [`atan`](#atan) | Core Expression and Math Library |
| [`atan2`](#atan2) | Core Expression and Math Library |
| [`attractor-field`](#attractor-field) | Threads, Meshes, and Procedural Ops |
| [`begin`](#begin) | Forms and Structure |
| [`bezier-path`](#bezier-path) | Extrusion, Paths, and Surfaces |
| [`box`](#box) | Primitive Solids and Sketches |
| [`bspline`](#bspline) | Extrusion, Paths, and Surfaces |
| [`build`](#build) | Forms and Structure |
| [`cell-distance2`](#cell-distance2) | Core Expression and Math Library |
| [`cellular`](#cellular) | Threads, Meshes, and Procedural Ops |
| [`chamfer`](#chamfer) | Extrusion, Paths, and Surfaces |
| [`circle`](#circle) | Primitive Solids and Sketches |
| [`clamp`](#clamp) | Core Expression and Math Library |
| [`clip-box`](#clip-box) | Booleans and Transforms |
| [`clip-plane`](#clip-plane) | Booleans and Transforms |
| [`common`](#common) | Booleans and Transforms |
| [`compound`](#compound) | Threads, Meshes, and Procedural Ops |
| [`concat-map`](#concat-map) | Core Expression and Math Library |
| [`cone`](#cone) | Primitive Solids and Sketches |
| [`cos`](#cos) | Core Expression and Math Library |
| [`cube`](#cube) | Core Expression and Math Library |
| [`cut`](#cut) | Booleans and Transforms |
| [`cylinder`](#cylinder) | Primitive Solids and Sketches |
| [`define`](#define) | Core Expression and Math Library |
| [`define-component`](#define-component) | Components and Ports |
| [`deg`](#deg) | Core Expression and Math Library |
| [`deg->rad`](#deg-rad) | Core Expression and Math Library |
| [`diamond`](#diamond) | Threads, Meshes, and Procedural Ops |
| [`diamond-field`](#diamond-field) | Threads, Meshes, and Procedural Ops |
| [`difference`](#difference) | Booleans and Transforms |
| [`draft`](#draft) | Extrusion, Paths, and Surfaces |
| [`ellipse`](#ellipse) | Primitive Solids and Sketches |
| [`empty`](#empty) | Primitive Solids and Sketches |
| [`empty?`](#empty) | Core Expression and Math Library |
| [`end`](#end) | Core Expression and Math Library |
| [`enumerate`](#enumerate) | Core Expression and Math Library |
| [`even?`](#even) | Core Expression and Math Library |
| [`extrude`](#extrude) | Extrusion, Paths, and Surfaces |
| [`false`](#false) | Core Expression and Math Library |
| [`fbm`](#fbm) | Threads, Meshes, and Procedural Ops |
| [`fbm2`](#fbm2) | Core Expression and Math Library |
| [`feature`](#feature) | Forms and Structure |
| [`fillet`](#fillet) | Extrusion, Paths, and Surfaces |
| [`filter`](#filter) | Core Expression and Math Library |
| [`flat-map`](#flat-map) | Core Expression and Math Library |
| [`floor`](#floor) | Core Expression and Math Library |
| [`fold`](#fold) | Core Expression and Math Library |
| [`for-compound`](#for-compound) | Arrays, Repetition, and Frames |
| [`for-union`](#for-union) | Arrays, Repetition, and Frames |
| [`fourier`](#fourier) | Threads, Meshes, and Procedural Ops |
| [`frame`](#frame) | Components and Ports |
| [`fuse`](#fuse) | Booleans and Transforms |
| [`grid-array`](#grid-array) | Arrays, Repetition, and Frames |
| [`groove`](#groove) | Extrusion, Paths, and Surfaces |
| [`gyroid`](#gyroid) | Threads, Meshes, and Procedural Ops |
| [`hammered`](#hammered) | Threads, Meshes, and Procedural Ops |
| [`hash-signed`](#hash-signed) | Core Expression and Math Library |
| [`hash01`](#hash01) | Core Expression and Math Library |
| [`heightfield`](#heightfield) | Threads, Meshes, and Procedural Ops |
| [`helical-ridge`](#helical-ridge) | Threads, Meshes, and Procedural Ops |
| [`henon-points`](#henon-points) | Core Expression and Math Library |
| [`hull`](#hull) | Booleans and Transforms |
| [`if`](#if) | Core Expression and Math Library |
| [`import-profile`](#import-profile) | Primitive Solids and Sketches |
| [`import-step`](#import-step) | Primitive Solids and Sketches |
| [`import-stl`](#import-stl) | Primitive Solids and Sketches |
| [`intersection`](#intersection) | Booleans and Transforms |
| [`invlerp`](#invlerp) | Core Expression and Math Library |
| [`jitter2`](#jitter2) | Core Expression and Math Library |
| [`jittered-grid`](#jittered-grid) | Core Expression and Math Library |
| [`lambda`](#lambda) | Core Expression and Math Library |
| [`lerp`](#lerp) | Core Expression and Math Library |
| [`let`](#let) | Forms and Structure |
| [`let*`](#let) | Forms and Structure |
| [`linear-array`](#linear-array) | Arrays, Repetition, and Frames |
| [`linspace`](#linspace) | Core Expression and Math Library |
| [`list`](#list) | Core Expression and Math Library |
| [`list?`](#list) | Core Expression and Math Library |
| [`location`](#location) | Arrays, Repetition, and Frames |
| [`loft`](#loft) | Extrusion, Paths, and Surfaces |
| [`logistic-bifurcation-points`](#logistic-bifurcation-points) | Core Expression and Math Library |
| [`lorenz-points`](#lorenz-points) | Core Expression and Math Library |
| [`make-face`](#make-face) | Primitive Solids and Sketches |
| [`map`](#map) | Core Expression and Math Library |
| [`max`](#max) | Core Expression and Math Library |
| [`mesh`](#mesh) | Threads, Meshes, and Procedural Ops |
| [`mesh-anchor`](#mesh-anchor) | Threads, Meshes, and Procedural Ops |
| [`meta`](#meta) | Forms and Structure |
| [`min`](#min) | Core Expression and Math Library |
| [`mirror`](#mirror) | Booleans and Transforms |
| [`neovius`](#neovius) | Threads, Meshes, and Procedural Ops |
| [`noise2`](#noise2) | Core Expression and Math Library |
| [`not`](#not) | Core Expression and Math Library |
| [`null?`](#null) | Core Expression and Math Library |
| [`odd?`](#odd) | Core Expression and Math Library |
| [`offset`](#offset) | Extrusion, Paths, and Surfaces |
| [`offset-rounded`](#offset-rounded) | Extrusion, Paths, and Surfaces |
| [`or`](#or) | Core Expression and Math Library |
| [`organic-loop`](#organic-loop) | Core Expression and Math Library |
| [`params`](#params) | Params and Controls |
| [`part`](#part) | Forms and Structure |
| [`path`](#path) | Extrusion, Paths, and Surfaces |
| [`path-frame`](#path-frame) | Arrays, Repetition, and Frames |
| [`pi`](#pi) | Core Expression and Math Library |
| [`place`](#place) | Arrays, Repetition, and Frames |
| [`place-component`](#place-component) | Components and Ports |
| [`plane`](#plane) | Arrays, Repetition, and Frames |
| [`polar-points`](#polar-points) | Core Expression and Math Library |
| [`polygon`](#polygon) | Primitive Solids and Sketches |
| [`polyhedron`](#polyhedron) | Threads, Meshes, and Procedural Ops |
| [`polyline`](#polyline) | Extrusion, Paths, and Surfaces |
| [`port`](#port) | Components and Ports |
| [`port-ref`](#port-ref) | Components and Ports |
| [`ports`](#ports) | Components and Ports |
| [`profile`](#profile) | Primitive Solids and Sketches |
| [`protrude`](#protrude) | Threads, Meshes, and Procedural Ops |
| [`quote`](#quote) | Core Expression and Math Library |
| [`rad`](#rad) | Core Expression and Math Library |
| [`rad->deg`](#rad-deg) | Core Expression and Math Library |
| [`radial-array`](#radial-array) | Arrays, Repetition, and Frames |
| [`range`](#range) | Core Expression and Math Library |
| [`rectangle`](#rectangle) | Primitive Solids and Sketches |
| [`reduce`](#reduce) | Core Expression and Math Library |
| [`regular-polygon`](#regular-polygon) | Primitive Solids and Sketches |
| [`remap`](#remap) | Core Expression and Math Library |
| [`repeat`](#repeat) | Arrays, Repetition, and Frames |
| [`repeat-compound`](#repeat-compound) | Arrays, Repetition, and Frames |
| [`repeat-pick`](#repeat-pick) | Arrays, Repetition, and Frames |
| [`repeat-union`](#repeat-union) | Arrays, Repetition, and Frames |
| [`result`](#result) | Forms and Structure |
| [`reverse`](#reverse) | Core Expression and Math Library |
| [`revolve`](#revolve) | Extrusion, Paths, and Surfaces |
| [`rib`](#rib) | Extrusion, Paths, and Surfaces |
| [`ribs`](#ribs) | Threads, Meshes, and Procedural Ops |
| [`ring`](#ring) | Primitive Solids and Sketches |
| [`rings`](#rings) | Threads, Meshes, and Procedural Ops |
| [`rossler-points`](#rossler-points) | Core Expression and Math Library |
| [`rotate`](#rotate) | Booleans and Transforms |
| [`rounded-polygon`](#rounded-polygon) | Primitive Solids and Sketches |
| [`rounded-rect`](#rounded-rect) | Primitive Solids and Sketches |
| [`sampled-radial-loft`](#sampled-radial-loft) | Threads, Meshes, and Procedural Ops |
| [`scale`](#scale) | Booleans and Transforms |
| [`schwarz-d`](#schwarz-d) | Threads, Meshes, and Procedural Ops |
| [`schwarz-p`](#schwarz-p) | Threads, Meshes, and Procedural Ops |
| [`shape`](#shape) | Forms and Structure |
| [`shell`](#shell) | Extrusion, Paths, and Surfaces |
| [`sin`](#sin) | Core Expression and Math Library |
| [`slot-arc`](#slot-arc) | Primitive Solids and Sketches |
| [`slot-center-point`](#slot-center-point) | Primitive Solids and Sketches |
| [`slot-center-to-center`](#slot-center-to-center) | Primitive Solids and Sketches |
| [`slot-overall`](#slot-overall) | Primitive Solids and Sketches |
| [`smoothstep`](#smoothstep) | Core Expression and Math Library |
| [`sphere`](#sphere) | Primitive Solids and Sketches |
| [`spiral`](#spiral) | Threads, Meshes, and Procedural Ops |
| [`square`](#square) | Core Expression and Math Library |
| [`start`](#start) | Core Expression and Math Library |
| [`superellipse-point`](#superellipse-point) | Core Expression and Math Library |
| [`surface-trim`](#surface-trim) | Threads, Meshes, and Procedural Ops |
| [`svg`](#svg) | Primitive Solids and Sketches |
| [`sweep`](#sweep) | Extrusion, Paths, and Surfaces |
| [`tag-edge`](#tag-edge) | Forms and Structure |
| [`tag-edges`](#tag-edges) | Forms and Structure |
| [`tag-face`](#tag-face) | Forms and Structure |
| [`tag-vertex`](#tag-vertex) | Forms and Structure |
| [`tan`](#tan) | Core Expression and Math Library |
| [`taper`](#taper) | Extrusion, Paths, and Surfaces |
| [`tapped-hole`](#tapped-hole) | Threads, Meshes, and Procedural Ops |
| [`tau`](#tau) | Core Expression and Math Library |
| [`text`](#text) | Primitive Solids and Sketches |
| [`thread`](#thread) | Threads, Meshes, and Procedural Ops |
| [`torus`](#torus) | Primitive Solids and Sketches |
| [`translate`](#translate) | Booleans and Transforms |
| [`trapezoid`](#trapezoid) | Primitive Solids and Sketches |
| [`true`](#true) | Core Expression and Math Library |
| [`twist`](#twist) | Extrusion, Paths, and Surfaces |
| [`union`](#union) | Booleans and Transforms |
| [`vec2`](#vec2) | Core Expression and Math Library |
| [`vec3`](#vec3) | Core Expression and Math Library |
| [`verify`](#verify) | Verify and Analysis Clauses |
| [`view`](#view) | Forms and Structure |
| [`voronoi-cell`](#voronoi-cell) | Threads, Meshes, and Procedural Ops |
| [`voronoi-cells`](#voronoi-cells) | Core Expression and Math Library |
| [`voronoi2`](#voronoi2) | Core Expression and Math Library |
| [`wall-pattern`](#wall-pattern) | Threads, Meshes, and Procedural Ops |
| [`wave-loop`](#wave-loop) | Core Expression and Math Library |
| [`wedge`](#wedge) | Primitive Solids and Sketches |
| [`xor`](#xor) | Booleans and Transforms |
| [`xy`](#xy) | Core Expression and Math Library |
| [`xz`](#xz) | Core Expression and Math Library |
| [`yz`](#yz) | Core Expression and Math Library |
| [`zero?`](#zero) | Core Expression and Math Library |
| [`zip`](#zip) | Core Expression and Math Library |
<!-- ECKY_GENERATED_OP_INDEX_END -->

## Language Overview

An `.ecky` file describes geometry with parenthesized expressions. A call starts with an operation name followed by its arguments: `(box 60 30 4)` creates a box; `(translate 10 0 0 (box 60 30 4))` moves it 10 mm along +X.

- **Units:** millimetres (`mm`) for lengths and degrees (`deg`) for geometric rotations. Trigonometric helpers (`sin`, `cos`, `tan`, `atan`, `atan2`) use radians; convert with `deg->rad` and `rad->deg`. A suffixed literal like `2cm` converts to `20` mm.
- **Coordinate frame:** right-handed Z-up (`+X` right, `+Y` away, `+Z` up from the `Z = 0` print bed).
- **Value kinds:** a `Solid` has volume; a `Sketch` is a flat planar profile in XY; a `Path` describes a 3D curve; a `Frame` defines an origin and orientation. Operations enforce their expected kinds—`extrude` requires a `Sketch`, while `translate` works on sketches, paths, and solids alike.

A complete file declares one `(model ...)` at the bottom. Reusable `(define ...)` helpers, `(define-component ...)` modules, and `(import-component ...)` references live before `model`.

```scheme
(model
  (meta :title "Mounting Plate")
  (params
    (number width 60mm :label "Width" :min 20 :max 120 :step 2))
  (part plate
    (box width 30mm 4mm)))
```

For a guided project-by-project walkthrough, start with [Chapter 1 of Parametric Craft](/docs/chapters/01-first-part/). Square brackets in signatures mark optional arguments; do not type the brackets.

## Forms and Structure

Top-level and model-level clauses organize parameters, reusable bindings, output parts, semantic tags, preview views, and checks.

### `model`

`(model clause...)` → root program.

Every `.ecky` file contains one `model` root. Valid direct clauses are `meta`, `params`, `let`, `let*`, `begin`, `part`, `feature`, `tag-face`, `tag-edge`, `tag-edges`, `tag-vertex`, `view`, `verify`, and `analysis`.

```scheme
(model
  (meta :title "Spacer")
  (params (number od 24mm :min 10 :max 60))
  (part body (cylinder (/ od 2) 10mm)))
```

### `meta`

`(meta key value)` → model metadata clause (produces no geometry).

Records literal metadata in Core IR. Use `(meta :title "Name")` to label exported documents and `(meta units strict)` to opt into dimensional checking. Values must be string, symbol, number, or boolean literals; duplicate keys reject.

```scheme
(model
  (meta :title "Bottle cage")
  (part body (box 20 20 5)))
```

### `begin`

`(begin clause...)` → model wrapper.

Groups multiple model clauses where a single clause position is expected, such as the branch of a model-level conditional.

```scheme
(model
  (begin
    (params (number w 40mm))
    (part body (box w 20mm 4mm))))
```

### `let`

`(let ((name value)...) body...)` → parallel local bindings.

Binds names simultaneously inside a model or geometry expression. Bindings in one `let` cannot reference each other; use `let*` when later bindings depend on earlier ones.

```scheme
(model
  (let ((r 12mm) (h 24mm))
    (part post (cylinder r h))))
```

### `let*`

`(let* ((name value)...) body...)` → sequential local bindings.

Evaluates each binding from top to bottom so later rules can derive from earlier bindings and parameters. Prefer `let*` for derived mechanical dimensions rather than repeating formulas.

```scheme
(model
  (let* ((outer_r 16mm)
         (wall 2.5mm)
         (inner_r (- outer_r wall)))
    (part tube (extrude (ring outer_r inner_r) 30mm))))
```

### `part`

`(part id [(ports ...)] geometry)` → named output solid, sketch, path, or compound.

Declares one named renderable part in the model manifest and exports. A part may optionally declare `ports` for face-to-face mating via `place-component`.

```scheme
(model
  (part base (box 60mm 40mm 6mm))
  (part cover (translate 0 0 6mm (box 60mm 40mm 3mm))))
```

### `feature`

`(feature id :role role [:params (key...)] geometry)` → semantically annotated part.

Renders identically to `part`, while attaching a semantic `:role` and optional list of primary governing `:params` for workbench grouping, inspection, and agent reasoning.

```scheme
(model
  (params (number span 90mm) (number thickness 6mm))
  (feature beam :role structural-support :params (span thickness)
    (box span 20mm thickness)))
```

### `build`

`(build (shape name expr)... (result expr))` → structured geometry pipeline.

Groups named intermediate `shape` stages inside a part or component, returning the final geometry from `result`.

```scheme
(build
  (shape blank (box 50 30 6))
  (shape bore (translate 0 0 -1 (cylinder 4 8)))
  (result (difference blank bore)))
```

### `shape`

`(shape name expr)` → named intermediate geometry stage inside `build`.

Binds `name` to the result of `expr` for later stages and `result` within the enclosing `build`.

### `result`

`(result expr)` → final geometry returned by a `build` block.

### `view`

`(view id (offset-part part-id dx dy dz)...)` → preview-only exploded or inspection layout.

Offsets named parts **only in the interactive viewport**. STL, STEP, and 3MF exports keep their normal part coordinates untouched.

```scheme
(model
  (part tray (box 80 60 20))
  (part lid (translate 0 0 20 (box 80 60 4)))
  (view peek_inside (offset-part lid 0 0 30mm)))
```

### `tag-face`

`(tag-face id :face|:faces selector target)` → durable face topology tag.

Names one or more faces on `target` using a semantic selector so downstream operations (`shell`, `analysis`) reference the face by name rather than brittle numeric indices.

```scheme
(model
  (tag-face mounting :faces "bottom" bracket)
  (part bracket (box 40 20 8)))
```

### `tag-edge`

`(tag-edge id :edge|:edges selector target)` → durable edge topology tag.

Names a stable edge selection on `target` for downstream `fillet`, `chamfer`, or analysis contracts.

```scheme
(model
  (tag-edge top_rim :edges "top" block)
  (part block (box 30 30 12)))
```

### `tag-edges`

`(tag-edges id :edge|:edges selector target)` → plural alias of `tag-edge`.

### `tag-vertex`

`(tag-vertex id :vertex selector target)` → durable vertex topology tag.

Names a stable vertex datum on `target`.

```scheme
(model
  (tag-vertex datum :vertex "top" post)
  (part post (cylinder 6 20)))
```

## Params and Controls

Declare editable workbench inputs inside `params`. Each key becomes a variable in model scope and an interactive control in the UI. A saved project can override source defaults with active parameter values.

### `params`

`(params decl... [:relations ((op expr-a expr-b)...)])` → model parameter block.

Declares user-visible controls and optional cross-parameter `:relations` constraints using `<`, `<=`, `>`, or `>=`. Relation operands accept parameter keys, numbers, and arithmetic expressions (`+`, `-`, `*`, `/`, `min`, `max`, `abs`, `sqrt`).

```scheme
(params
  (number wall 2.4mm :label "Wall" :min 1.2 :max 6 :step 0.2)
  (number outer_r 20mm :label "Outer radius" :min 10 :max 50 :step 1)
  :relations ((< (* 2 wall) outer_r)))
```

### `number`

`(number key default [:label text] [:min n] [:max n] [:step n] [:unit unit] [:frozen bool])` → numeric control.

Supported `:unit` values include `length`, `angle`, `ratio`, `count`, `text`, or physical unit strings such as `"N"` for engineering loads. Suffixed defaults (e.g. `12mm`, `45deg`) infer their base unit automatically.

```scheme
(number wall 2.4mm :label "Wall thickness" :min 1.2 :max 8 :step 0.2 :frozen #f)
```

### Units and suffixed literals

Bare lengths are millimetres; bare rotation angles are degrees. Suffixes convert explicitly into those base units:

| Literal | Base-unit value |
| --- | --- |
| `12mm` | 12 mm |
| `2.54cm` | 25.4 mm |
| `0.25in` | 6.35 mm |
| `45deg` | 45 degrees |
| `1.5708rad` | ~90 degrees |

Use bare numbers for counts, ratios, and grid dimensions.

### `toggle`

`(toggle key default [:label text] [:frozen bool])` → boolean switch control.

```scheme
(toggle print_layout #t :label "Print layout (changes export)")
```

### `select`

`(select key default :options ((option label value)...) [:label text] [:unit text] [:frozen bool])` → dropdown control.

```scheme
(select material "PETG"
  :label "Filament"
  :options ((option "PLA" "PLA") (option "PETG" "PETG") (option "ABS" "ABS")))
```

### `image`

`(image key default-path [:label text] [:frozen bool])` → raster or SVG file picker control.

```scheme
(image relief_map "assets/emblem.png" :label "Emblem image")
```

### `option`

`(option label value)` → choice entry inside `select :options`.

```scheme
(option "Medium (42 mm)" 42)
```

## Components and Ports

Components package reusable, closed geometry with an explicit parameter signature. Ports declare typed right-handed coordinate frames so parts mate face-to-face without manual Euler-angle math.

### `define-component`

`(define-component id (signature...) [(ports ...)] [(verify ...)] geometry)` → reusable top-level component.

Declared before `(model ...)`. Call it by name with keyword arguments inside any part or other component.

```scheme
(define-component knuckle
  ((number pin_d 8mm :label "Pin diameter" :min 4 :max 12 :step 0.5)
   (number clearance 0.3mm))
  (difference
    (cylinder (* 2 pin_d) 10mm)
    (translate 0 0 -1mm (cylinder (+ (/ pin_d 2) clearance) 12mm))))

(model
  (part hinge_a (knuckle :pin_d 6mm))
  (part hinge_b (knuckle)))
```

### Instantiation

- Arguments are keywords only: `(name :key value ...)`.
- Omitted keys use their declared defaults; entries without a default are required at every call site.
- Components may instantiate other components; recursion cycles are rejected and nesting is capped at depth 32.

### Closedness

A component body sees only its declared signature, its own local bindings (`let`, `let*`, `lambda`, `repeat`, `build`), and pure top-level helpers. Referencing a model `params` key directly inside a component is a compile error. Closedness guarantees a component can be copied between files or published to Cairn unchanged.

### Verify travel

`verify` clauses inside a `define-component` expand once per instantiation, with tags namespaced by the instantiating part key:

```scheme
(define-component pin ((number radius 2mm))
  (verify (tag pin_ok)
    (metric bad_edges (stl non-manifold-edge-count))
    (expect bad_edges (= 0)))
  (cylinder radius 10mm))
```

### `ports`

`(ports (port ...) ...)` → interface group inside `define-component` or `part`.

Declares one or more named mating interfaces on a component or part.

### `port`

`(port id :type type-id :frame frame [:compatible-with '(type-id ...)] [:params ((name value) ...)])` → typed local interface.

Declares one mating port with an explicit compatibility `:type` string and right-handed `:frame`.

### `frame`

`(frame :origin '(x y z) :x-axis '(x y z) :z-axis '(x y z))` → right-handed coordinate frame.

Defines the origin, in-plane X reference, and outward Z normal of a port. The compiler derives `y-axis = z-axis × x-axis` and rejects zero-length or non-orthogonal axes.

### `port-ref`

`(port-ref part-id port-id)` → target port reference used in `place-component :to`.

### `place-component`

`(place-component (component :param value ...) :from port-id :to (port-ref part-id port-id) :normal aligned|opposed [:roll degrees] [:offset '(x y z)] [:mirror none|x|y])` → mated solid.

Solves the rigid transform that aligns the component's `:from` port to the target's `:to` port without manual Euler rotations.

```scheme
(define-component clip ()
  (ports
    (port mount :type "rail.v1"
      :frame (frame :origin '(0 0 0) :x-axis '(0 1 0) :z-axis '(-1 0 0))))
  (box 6mm 18mm 12mm :align '(min center center)))

(model
  (part housing
    (ports
      (port east :type "rail.v1"
        :frame (frame :origin '(30 0 15) :x-axis '(0 1 0) :z-axis '(1 0 0))))
    (box 60mm 40mm 30mm))
  (part side_clip
    (place-component (clip) :from mount :to (port-ref housing east) :normal opposed :offset '(0 0 0.3))))
```

### Component Library Workflow (MCP)

External agents and MCP tools extract and reuse components by source:

1. `component_extract` — extracts a `partKey` into a closed `define-component`, lifting referenced model params into the signature and flagging non-scalar free references.
2. `component_search` — returns compact metadata headers (name, summary, param keys, tags).
3. `component_get` — returns complete copy-inline `define-component` source (vendor mode; no package lock created).

### Live package references

Use a live reference when the authored model must retain an installed package coordinate instead of vendoring source:

```scheme
(import-component
  "bike.bottle-holder-kit"
  :version "1.2.0"
  :component "bottle-cage"
  :as cage)

(model
  (part holder
    (cage :diameter 74)))
```

Package id, version, component id, and alias are mandatory literal values. Resolution is exact. No semver ranges, `latest`, network fallback, or transitive package lookup occurs.

Copy-inline and live reference are separate modes:

- `component_get` is vendor mode: paste closed source; no package dependency or dependency lock exists afterward.
- `import-component` is live mode: the committed model version owns a canonical exact lock containing package coordinates and payload digests.
- preview, render, export, reopen, and historical rerender read the appended lock and never update it.
- installing a newer package changes nothing until an explicit upgrade previews and appends a new model version. The old version keeps its old lock.

Payloads live once in the application-global content-addressed store. Models do not receive `node_modules`-style dependency trees. Uninstall removes package discovery; committed locks continue resolving their immutable payload digests. Garbage collection removes a payload only after installed coordinates, committed versions, and in-flight operations stop retaining it.

Filesystem projects mirror the canonical lock as `ecky.lock.edn`. Normal export references the global store. Portable export vendors locked payloads by digest; portable import verifies every digest before publishing anything.

STEP-backed live components preserve analytic BRep provenance and import through native Direct OCCT. This path never calls FreeCAD, converts through STL, invokes `solidify`, repairs geometry, or implicitly fuses multiple roots. STL remains the separate `import-stl` → `solidify` mesh bridge.

## Primitive Solids and Sketches

Solid primitives create 3D volume directly. Sketch primitives create 2D profiles in the XY plane for `extrude`, `revolve`, `loft`, or `sweep`. All dimensions are in millimetres.

### `box`

`(box width depth height [:align '(x y z)])` → `Solid`.

Centered on X and Y with bottom face on `Z = 0` by default (`:align '(center center min)`). All three dimensions must be positive.

```scheme
(model
  (part plate (box 60mm 30mm 4mm)))
```

### `sphere`

`(sphere radius [:align '(x y z)])` → `Solid`.

Centered on all three axes by default (`:align '(center center center)`). Takes radius, not diameter.

```scheme
(model
  (part ball (sphere 12mm)))
```

### `cylinder`

`(cylinder radius height [:align '(x y z)])` → `Solid`.

Axis along Z, centered on X and Y, base at `Z = 0`. Takes radius, not diameter. Cross-sections are always circular; for polygonal prisms, extrude `regular-polygon`.

```scheme
(model
  (part dowel (cylinder 6mm 30mm)))
```

### `cone`

`(cone radius1 radius2 height [:align '(x y z)])` → `Solid`.

Circular cone or frustum along Z from bottom `radius1` to top `radius2` over `height`. Set either radius to `0` for a sharp tip.

```scheme
(model
  (part funnel (cone 18mm 6mm 24mm)))
```

### `torus`

`(torus major-radius minor-radius)` → `Solid`.

Ring torus sweeping a circle of radius `minor-radius` around the Z axis at distance `major-radius`.

```scheme
(model
  (part gasket_ring (torus 24mm 3.5mm)))
```

### `wedge`

`(wedge dx dy dz xmin zmin xmax zmax [:align '(x y z)])` → `Solid`.

Tapered wedge or ramp solid: a `dx × dy × dz` base whose top face shrinks to the `xmin..xmax` / `zmin..zmax` window.

```scheme
(model
  (part ramp (wedge 30mm 20mm 16mm 6mm 0mm 24mm 16mm)))
```

### `circle`

`(circle radius [:plane xy|yz|xz])` → `Sketch`.

Circular 2D profile centered at the origin on `xy` (default), `yz`, or `xz`.

```scheme
(model
  (part disc (extrude (circle 18mm) 3mm)))
```

### `ring`

`(ring outer-radius inner-radius)` → `Sketch`.

Annular 2D profile with circular outer loop and centered circular hole (`inner-radius < outer-radius`).

```scheme
(model
  (part washer (extrude (ring 14mm 5mm) 2.5mm)))
```

### `ellipse`

`(ellipse rx ry [:plane xy|yz|xz])` → `Sketch`.

Elliptical 2D profile centered at the origin with semi-axes `rx` and `ry` on `xy` (default), `yz`, or `xz`.

```scheme
(model
  (part oval_knob (extrude (ellipse 16mm 10mm) 8mm)))
```

### `rectangle`

`(rectangle width height [:plane xy|yz|xz])` → `Sketch`.

Centered 2D rectangle on `xy` (default), `yz`, or `xz`.

```scheme
(model
  (part shim (extrude (rectangle 40mm 20mm) 2mm)))
```

### `rounded-rect`

`(rounded-rect width height radius [:plane xy|yz|xz])` or `(rounded-rect width height :radii '(r-bl r-br r-tr r-tl) [:plane xy|yz|xz])` → `Sketch`.

Centered 2D rectangle with a uniform corner `radius` or per-corner `:radii` in CCW order `(r-bl r-br r-tr r-tl)` (`0` produces a sharp corner). Optional `:plane` places the profile on `xy` (default), `yz`, or `xz`.

```scheme
(model
  (part card_base (extrude (rounded-rect 85mm 54mm :radii '(10mm 10mm 2.5mm 2.5mm)) 3mm)))
```

### `regular-polygon`

`(regular-polygon sides radius [:rotation deg])` → `Sketch`.

Regular *n*-sided polygon inscribed in a circle of circumradius `radius`.

```scheme
(model
  (part hex_nut (extrude (regular-polygon 6 8mm) 6mm)))
```

### `trapezoid`

`(trapezoid bottom top height [:skew s])` → `Sketch`.

2D trapezoid profile with parallel `bottom` and `top` widths separated by `height` along Y, with optional horizontal `:skew`. Ideal for dovetail cross-sections.

```scheme
(model
  (part dovetail_rail (extrude (trapezoid 14mm 20mm 6mm) 40mm)))
```

### `polygon`

`(polygon points [:plane xy|yz|xz])` → `Sketch`.

Closed 2D polygon from an ordered list of `(x y)` pairs (at least 3 non-collinear points, non-self-intersecting) on `xy` (default), `yz`, or `xz`.

```scheme
(model
  (part gusset (extrude (polygon ((0 0) (35 0) (0 25))) 4mm)))
```

### `rounded-polygon`

`(rounded-polygon points radius [segments] [:plane xy|yz|xz])` or `(rounded-polygon points :radii '(r0 r1 ...) [:plane xy|yz|xz])` → `Sketch`.

Closed 2D polygon with corners rounded uniformly by `radius` or per-vertex via `:radii` (`0` keeps a vertex sharp). Optional `:plane` places the profile on `xy` (default), `yz`, or `xz`.

```scheme
(model
  (part pad (extrude (rounded-polygon ((0 0) (40 0) (32 24) (0 24)) :radii '(4mm 4mm 1mm 1mm)) 4mm)))
```

### `slot-overall`

`(slot-overall length width [:plane xy|yz|xz])` → `Sketch`.

Obround (stadium) 2D profile defined by its total end-to-end `length` and `width`. Pass `:plane yz` or `:plane xz` to place the slot directly on a vertical side wall; `extrude` automatically extrudes along the profile's plane normal.

```scheme
(model
  (part link_bar (extrude (slot-overall 48mm 12mm) 4mm)))
```

### `empty`

`(empty)` → neutral empty geometry (`Solid` or `Sketch`).

Identity element for conditional geometry inside `(if cond feature (empty))`. Neutral in `union`, `difference` cutters, and `compound`, and propagates empty through transforms and `extrude`.

```scheme
(model
  (params (number bump 0mm :min 0 :max 4 :step 0.5))
  (part body
    (union
      (box 20mm 20mm 6mm)
      (if (> bump 0) (translate 0 0 6mm (box 4mm 4mm bump)) (empty)))))
```

### `slot-center-to-center`

`(slot-center-to-center separation width)` → `Sketch`.

Obround 2D profile defined by the center-to-center `separation` between its two semicircular ends and overall `width`. Ideal for adjustable fastener slots.

```scheme
(model
  (part mount_slot (extrude (slot-center-to-center 12mm 5.4mm) 6mm)))
```

### `slot-center-point`

`(slot-center-point cx cy px py width)` → `Sketch`.

Obround 2D profile running from center `(cx cy)` to endpoint `(px py)` with overall `width`.

```scheme
(model
  (part angled_slot (extrude (slot-center-point 0 0 18 10 6) 5mm)))
```

### `slot-arc`

`(slot-arc radius start-deg end-deg width [:plane xy|yz|xz])` → `Sketch`.

Curved annular slot following a circular arc of `radius` from `start-deg` to `end-deg`, thickened by `width`, on `xy` (default), `yz`, or `xz`. Ideal for rotary adjustment slots.

```scheme
(model
  (part swivel_slot (extrude (slot-arc 24mm 0deg 60deg 6mm) 5mm)))
```

### `profile`

`(profile :outer outer-sketch [:holes hole-or-list] [:plane xy|yz|xz])` or `(profile loop1 loop2 ... [:plane xy|yz|xz])` → `Sketch`.

Combines one outer 2D boundary with one or more enclosed holes before extrusion, optionally oriented onto `yz` or `xz`.

```scheme
(model
  (part flange
    (extrude
      (profile :outer (rounded-rect 60mm 40mm 6mm) :holes (circle 10mm))
      5mm)))
```

### `make-face`

`(make-face wire1 wire2 ...)` → `Sketch`.

Builds a planar face from closed wire loops. Use `profile` when explicitly pairing an outer contour and inner holes.

### `text`

`(text value size [:font selector])` → `Sketch`.

Generates a 2D text profile at height `size`. Optional `:font` names an installed system font family or absolute `.ttf`/`.otf` path.

```scheme
(model
  (part badge (extrude (text "ECKY" 12mm :font "Arial") 2mm)))
```

### `svg`

`(svg path-or-data)` → `Sketch`.

Imports planar contours from an SVG file or inline path data for extrusion or cutting.

### `import-profile`

`(import-profile path)` → `Sketch`.

Imports exact planar profile regions (outer and inner wires) from a content-addressed STEP profile asset on the native Direct OCCT path. Positive `offset` expands outer boundaries and shrinks holes.

### `import-step`

`(import-step path)` → `Solid`.

Imports an exact analytic STEP payload directly through native Direct OCCT without mesh conversion.

### `import-stl`

`(import-stl path [:target-triangles n :max-error d [:preserve-boundaries #t|#f]])` → imported mesh geometry.

Reads triangle mesh geometry from an STL file. Optional preparation keywords derive a bounded indexed mesh while retaining the raw source. Importing STL does not reconstruct analytic NURBS surfaces; an eligible closed mesh can pass through `solidify` for downstream solid operations.

## Booleans and Transforms

Boolean operators combine, subtract, intersect, or wrap solids — or combine coplanar 2D `Sketch` profiles before extrusion (mixing `Sketch` and `Solid` operands in one boolean is rejected). Transforms relocate, orient, scale, or reflect geometry. Expressions evaluate from the inside out: `(translate 20 0 0 (rotate 0 0 45 shape))` rotates first around the origin, then translates.

### `union`

`(union shape1 shape2 ...)` → `Solid | Sketch`.

Fuses overlapping solids into one connected solid, or unions coplanar 2D sketches into one planar profile. Solids that do not overlap remain disconnected components inside the result. `(empty)` acts as an identity operand. Use `compound` when grouping parts that must stay separate.

### `fuse`

Alias of `union`.

### `difference`

`(difference base cutter1 cutter2 ...)` → `Solid | Sketch`.

Subtracts all cutter solids from `base` (or subtracts coplanar 2D cutter sketches from a 2D `Sketch` before `extrude`). `(empty)` cutters are ignored. Extend 3D through-cutters at least 1 mm past both entry and exit faces to prevent zero-thickness residual skins.

```scheme
(model
  (part plate
    (extrude
      (difference
        (rounded-rect 60mm 30mm 4mm)
        (slot-overall 24mm 8mm))
      4mm)))
```

### `cut`

Alias of `difference`.

### `intersection`

`(intersection shape1 shape2 ...)` → `Solid | Sketch`.

Retains only the volume shared by all supplied solids, or the overlapping area shared by coplanar 2D sketches.

### `common`

Alias of `intersection`.

### `xor`

`(xor shape1 shape2 ...)` → `Solid | Sketch`.

Retains regions belonging to an odd number of solid or coplanar 2D sketch inputs, removing shared overlap.

### `hull`

`(hull solid1 solid2 ...)` → `Solid` (native Direct OCCT).

Computes the 3D convex hull enclosing all child solids as a single closed B-Rep solid. Ideal for smooth tapered arms, fairings, and organic handles.

```scheme
(model
  (part lever
    (hull
      (cylinder 8mm 6mm)
      (translate 40mm 0 0 (cylinder 4mm 6mm)))))
```

### `clip-box`

`(clip-box shape :x '(min max) :y '(min max) :z '(min max))` → `Solid`.

Trims geometry to an axis-aligned bounding volume. All three axis ranges (`:x`, `:y`, `:z`) are required.

```scheme
(model
  (part slice
    (clip-box (sphere 20mm) :x '(-25 25) :y '(-25 25) :z '(0 25))))
```

### `clip-plane`

`(clip-plane shape :origin '(x y z) :normal '(x y z) [:keep "positive"|"negative"])` → `Solid`.

Slices geometry against an oriented half-space plane. Quote `:keep` as `"positive"` (the half-space along `normal`) or `"negative"`. Ideal for creating flat print-bed contact pads on spheres and curved forms.

```scheme
(model
  (part flat_dome
    (clip-plane (translate 0 0 8mm (sphere 12mm))
      :origin '(0 0 0) :normal '(0 0 1) :keep "positive")))
```

### `translate`

`(translate dx dy dz shape)` → same geometry kind as `shape`.

Moves geometry by `(dx, dy, dz)` millimetres.

### `rotate`

`(rotate rx ry rz shape)` → same geometry kind as `shape`.

Rotates geometry in degrees around the X, Y, and Z axes through the origin.

### `scale`

`(scale factor shape)` or `(scale sx sy sz shape)` → same geometry kind as `shape`.

Scales geometry about the origin uniformly or per-axis.

### `mirror`

`(mirror axis offset shape)` → same geometry kind as `shape`.

Reflects geometry across the plane perpendicular to `"x"`, `"y"`, or `"z"` at `offset`.

```scheme
(model
  (part pair
    (union
      (translate 12mm 0 0 (box 8mm 16mm 6mm))
      (mirror "x" 0 (translate 12mm 0 0 (box 8mm 16mm 6mm))))))
```

## Extrusion, Paths, and Surfaces

Operations that turn 2D sketches and 3D paths into solids, hollow shells, beveled edges, or offset outlines.

### `extrude`

`(extrude sketch-or-image height [:plane xy|yz|xz] [:symmetric #t|#f] [:width w] [:depth d] [:fit contain|stretch] [:threshold 0..1] [:foreground dark|light])` → `Solid`.

Extrudes a planar `Sketch` along its plane normal (`+Z` on `xy`, `+X` on `yz`, `-Y` on `xz`, or half in each direction when `:symmetric #t`). Pass `:plane yz` or `:plane xz` either on the sketch primitive or on `extrude` to cut or add features directly on vertical walls without manual rotations. When given a raster image path, traces foreground contours at `:threshold` before extruding; specifying one physical dimension preserves aspect ratio, while specifying both contains and centers unless `:fit stretch` is requested.

```scheme
(model
  (part fin
    (extrude (rounded-rect 40mm 20mm 4mm) 6mm :symmetric #t)))
```

### `revolve`

`(revolve sketch angle)` → `Solid`.

Revolves a closed 2D profile around the Z axis by `angle` degrees (`360deg` for a full revolution). Keep profile coordinates on the non-negative half-plane (`x >= 0`) to avoid self-intersection.

```scheme
(model
  (part cup_wall
    (revolve (polygon ((12 0) (15 0) (26 40) (23 40))) 360deg)))
```

### `loft`

`(loft distance profile1 profile2 ...)` → `Solid`.

Skins a smooth solid across `distance` along Z through two or more 2D sketch profiles.

```scheme
(model
  (part adapter
    (loft 30mm (circle 14mm) (regular-polygon 6 10mm))))
```

### `sweep`

`(sweep profile path)` → `Solid`.

Sweeps a 2D cross-section `profile` along a 3D `path` (`path`, `polyline`, or `bezier-path`).

```scheme
(model
  (part rail
    (sweep
      (circle 2.5mm)
      (bezier-path ((0 0 0) (0 0 18) (18 0 28) (36 0 28))))))
```

### `rib`

`(rib solid profile path)` → `Solid`.

Adds a swept structural rib: sweeps `profile` along `path` and unions the result onto `solid`.

```scheme
(model
  (part stiffened
    (rib (box 40mm 20mm 4mm) (circle 2mm) (path (0 0 4) (0 0 18)))))
```

### `groove`

`(groove solid profile path)` → `Solid`.

Removes a swept channel: sweeps `profile` along `path` and subtracts it from `solid`.

```scheme
(model
  (part slotted
    (groove (box 40mm 20mm 10mm) (circle 2.5mm) (path (-22 0 10) (22 0 10)))))
```

### `taper`

`(taper height scale sketch)` or `(taper height scale-x scale-y sketch)` → `Solid`.

Extrudes `sketch` over `height` while scaling its top cross-section.

```scheme
(model
  (part frustum (taper 24mm 0.65 (rounded-rect 30mm 20mm 4mm))))
```

### `twist`

`(twist height angle sketch)` → `Solid`.

Extrudes `sketch` over `height` while twisting cross-sections linearly through `angle` degrees.

```scheme
(model
  (part spire (twist 50mm 90deg (regular-polygon 5 14mm))))
```

### `draft`

`(draft angle solid)` → `Solid`.

Applies a mold-release draft taper of `angle` degrees to vertical faces of `solid`.

```scheme
(model
  (part molded_block (draft 2deg (box 30mm 20mm 14mm))))
```

### `shell`

`(shell thickness [:faces selector] solid)` → `Solid`.

Hollows `solid` to wall thickness `thickness`, opening the faces selected by `:faces` (coarse selectors like `"top"`, `tag-face` names via `(tag id)`, or exact `target-id:` handles).

```scheme
(model
  (part cup (shell 2.5mm :faces "top" (cylinder 20mm 45mm))))
```

### `offset`

`(offset distance sketch [:openings sketch-or-list])` → `Sketch`.

Expands (positive) or contracts (negative) a 2D sketch outline by `distance`.

```scheme
(model
  (part gasket
    (extrude
      (profile :outer (offset 3mm (rounded-rect 30mm 18mm 4mm))
               :holes (rounded-rect 30mm 18mm 4mm))
      3mm)))
```

### `offset-rounded`

`(offset-rounded distance sketch [:openings sketch-or-list])` → `Sketch`.

Offsets a 2D sketch using circular arc joins at convex corners.

### `fillet`

`(fillet radius [:edges selector] solid)` → `Solid`.

Rounds edges selected by `:edges` to constant `radius`. Keep `radius` strictly smaller than adjacent face widths.

```scheme
(model
  (part block (fillet 2mm :edges "top" (box 40mm 24mm 12mm))))
```

### `chamfer`

`(chamfer distance [:edges selector] solid)` → `Solid`.

Cuts a 45° bevel of size `distance` along edges selected by `:edges`.

```scheme
(model
  (part base (chamfer 1.2mm :edges "bottom" (box 40mm 24mm 12mm))))
```

### `path`

`(path point1 point2 ...)` or `(path point-list)` → `Path`.

Constructs a connected 3D polyline path through the given `(x y z)` points.

### `polyline`

Alias of `path`.

### `bezier-path`

`(bezier-path point-list)` → `Path`.

Builds a 3D cubic Bézier path from control points. Native Direct OCCT lowers each cubic segment at a fixed 16 samples.

### `bspline`

`(bspline point-list [:closed #t|#f] [:tangents points] [:tangent-scalars numbers])` → `Sketch`.

Constructs a smooth 2D B-spline curve through control points.

```scheme
(model
  (part organic_pad
    (extrude
      (bspline ((-14 -8) (-8 -14) (8 -14) (14 -8) (14 8) (8 14) (-8 14) (-14 8)) :closed #t)
      4mm)))
```

## Arrays, Repetition, and Frames

Forms that pattern repeated features without copy-pasting geometry, and coordinate frames that orient attachments onto arbitrary planes or curves.

### `linear-array`

`(linear-array count dx dy dz geometry)` → compound geometry.

Repeats `geometry` `count` times separated by step vector `(dx, dy, dz)` without fusing neighbors.

### `radial-array`

`(radial-array count angle-deg radius geometry)` → compound geometry.

Repeats `geometry` around the Z axis at radial offset `radius`, stepping by `angle-deg` degrees per copy.

### `grid-array`

`(grid-array rows cols dx dy geometry)` → compound geometry.

Repeats `geometry` across a 2D `rows × cols` grid with center spacings `dx` and `dy`.

### `arc-array`

`(arc-array count radius start-deg end-deg geometry)` → compound geometry.

Distributes `count` copies evenly along an arc of `radius` from `start-deg` to `end-deg`.

### `repeat`

`(repeat index count body)` → patterned geometry helper.

For solid output, prefer explicit `repeat-union` (fuse copies) or `repeat-compound` (keep copies separate).

### `repeat-union`

`(repeat-union index count body)` → `Solid`.

Evaluates `body` for `index = 0 .. count - 1` and unions all resulting solids in one fused operation.

```scheme
(model
  (part comb
    (repeat-union i 5
      (translate (* i 12mm) 0 0 (box 6mm 20mm 10mm)))))
```

### `repeat-compound`

`(repeat-compound index count body)` → compound solid.

Evaluates `body` for `index = 0 .. count - 1` and groups copies without boolean union—ideal for batch cutters passed to a single `difference` or separated print-kit parts.

### `repeat-pick`

`(repeat-pick index count predicate body)` → geometry.

Iterates `index = 0 .. count - 1` and returns the last instance where `predicate` evaluates true.

### `for-union`

`(for-union (index count) body)` → macro alias lowering to `repeat-union`.

### `for-compound`

`(for-compound (index count) body)` → macro alias lowering to `repeat-compound`.

### `plane`

`(plane [:origin '(x y z)] [:x '(x y z)] [:normal '(x y z)])` → `Frame`.

Creates a local coordinate frame (defaults: origin `(0 0 0)`, X `(1 0 0)`, normal `(0 0 1)`).

### `location`

`(location frame [:offset '(x y z)] [:rotate '(x y z)])` → `Frame`.

Derives a transformed frame from an existing frame.

### `path-frame`

`(path-frame path [:at start|end|t] [:up '(x y z)])` → `Frame`.

Computes a tangent-aligned local coordinate frame along `path` at `start`, `end`, or normalized parameter `t` (`0..1`).

### `place`

`(place frame shape [:offset '(x y z)] [:rotate '(x y z)])` → placed geometry.

Places `shape` into `frame`, applying optional local `:offset` and `:rotate` adjustments.

## Threads, Meshes, and Procedural Ops

Specialized mechanical, generative, raster, and direct triangle-mesh operations.

### `thread`

`(thread :radius r :pitch p :length len :depth d [:base-width w] [:crest-width w] [:female #t] [:clearance c] [:lefthand #t] [:iso "M8"])` → `Solid`.

Builds a printable helical thread: a core cylinder plus a trapezoidal `helical-ridge` (male), or a mating relief ridge cutter when `:female #t`. Pass `:iso "M8"` (or another standard metric size) to decode nominal radius and pitch automatically.

```scheme
(model
  (part bolt (thread :iso "M8" :length 18mm)))
```

### `tapped-hole`

`(tapped-hole :iso "M8" :length len [:radius r] [:pitch p] [:depth d] [:base-width w] [:crest-width w] [:lefthand #t])` → `Solid` cutter.

Generates a positive internal-thread cavity solid (minor-diameter bore cylinder unioned with the mating female helical relief ridge) ready to subtract via `difference`.

```scheme
(model
  (part block
    (difference
      (box 24mm 24mm 14mm)
      (translate 0 0 -1mm (tapped-hole :iso "M8" :length 16mm)))))
```

### `helical-ridge`

`(helical-ridge :radius r :pitch p :height h :base-width w :crest-width w :depth d [:female #t] [:clearance c] [:lefthand #t])` → `Solid`.

Low-level trapezoidal ridge swept along a cylindrical helix without a core cylinder.

### `sampled-radial-loft`

`(sampled-radial-loft (theta z fz) :height h :z-steps n :theta-steps n :radius expr [:z-map expr])` → `Solid`.

Evaluates `:radius` across polar angle `theta` (radians `0..2π`), height `z`, and normalized height `fz` (`0..1`), lofting the sampled rings into a continuous sculpted vessel.

```scheme
(model
  (part fluted_cup
    (sampled-radial-loft (theta z fz)
      :height 48mm :z-steps 20 :theta-steps 60
      :radius (+ 20mm (* 2mm (sin (+ (* theta 8) (* fz 2.5))))))))
```

### `voronoi-cell`

`(voronoi-cell sites index width height inset)` → `Sketch` (native Direct OCCT).

Computes one exact bounded convex Voronoi polygon around `sites[index]`, clipped to `width × height` and inset uniformly by `inset` mm (expressed relative to that site's coordinate). Pair with `voronoi-cells` for deterministic cellular perforations.

```scheme
(model
  (let* ((sites (voronoi-cells 3 3 12mm 12mm 1.5mm 23)))
    (part tile (extrude (voronoi-cell sites 4 40mm 40mm 1.2mm) 3mm))))
```

### `wall-pattern`

`(wall-pattern (:mode mode :depth n :uFreq n :vFreq n [:phase n] [:seed n]) target)` → mesh solid (native mesh path).

Applies a procedural implicit or noise displacement texture across a shell or solid wall. Output is mesh-only (STL).

```scheme
(model
  (part textured
    (wall-pattern (:mode gyroid :depth 0.6 :uFreq 4 :vFreq 5 :seed 7)
      (shell 2mm :faces "top" (cylinder 20mm 60mm)))))
```

Supported `:mode` symbols:

#### `gyroid`
Triply periodic gyroid minimal-surface implicit field.
#### `cellular`
Seeded cellular / Voronoi-like displacement field.
#### `diamond`
Cross-hatched diamond displacement field.
#### `diamond-field`
Periodic diamond implicit surface field.
#### `fbm`
Multi-octave fractal Brownian motion noise displacement.
#### `fourier`
Layered sine/cosine harmonic wave displacement.
#### `hammered`
Seeded hammered-metal dimple texture.
#### `neovius`
Triply periodic Neovius implicit surface field.
#### `ribs`
Straight periodic flutes along the U shell parameter.
#### `rings`
Horizontal periodic bands along the V shell parameter.
#### `schwarz-d`
Triply periodic Schwarz D implicit field.
#### `schwarz-p`
Triply periodic Schwarz P implicit field.
#### `spiral`
Helical spiral ribs across shell UV coordinates.
#### `attractor-field`
Seeded chaotic attractor displacement field.

### `mesh`

`(mesh :vertices ((x y z) ...) :triangles ((a b c) ...))` → triangle mesh (native mesh path).

Constructs bounded indexed triangle geometry. Open orientable surfaces are permitted; out-of-range indices, degenerate triangles, duplicate faces, non-manifold edges, or inconsistent winding are rejected.

```scheme
(model
  (part tri (mesh :vertices ((0 0 0) (20 0 0) (0 20 0)) :triangles ((0 1 2)))))
```

### `polyhedron`

`(polyhedron :vertices ((x y z) ...) :triangles ((a b c) ...))` → closed triangle solid (native mesh path).

Constructs a single closed, orientable, nonzero-volume solid from indexed vertices and triangles after strict topology validation.

```scheme
(model
  (part tetra
    (polyhedron
      :vertices ((0 0 0) (16 0 0) (0 16 0) (0 0 16))
      :triangles ((0 2 1) (0 1 3) (1 2 3) (2 0 3)))))
```

### `heightfield`

`(heightfield image-path :width w :depth d :relief-height h :base-thickness t [:invert #t|#f])` → mesh solid (native mesh path).

Maps pixel luminance of a staged raster image onto a solid relief with explicit base thickness and relief height.

### `protrude`

`(protrude image-path height [:width w] [:depth d] [:fit contain|stretch] [:foreground dark|light])` → mesh solid (native mesh path).

Raises continuous raster foreground coverage above `Z = 0`. Transparent pixels remain empty; specifying one physical dimension preserves aspect ratio, while specifying both contains and centers unless `:fit stretch` is given.

### `surface-trim`

`(surface-trim (import-stl path) :schema-version 1 :source-digest digest :loop (anchors...) :keep-seed anchor :path-mode "shortest"|"feature" :cap "open"|"flat"|"surface-fill")` → trimmed mesh.

Trims an imported triangle mesh along an anchored loop created by the workbench mesh-trim tool.

### `mesh-anchor`

`(mesh-anchor triangle-index b0 b1 b2)` → exact barycentric triangle seed used inside `surface-trim`.

### `compound`

`(compound shape1 shape2 ...)` → grouped geometry.

Groups multiple solids or sketches without boolean fusion.

### `hole`

`(hole :type solid|sketch|path|shape [:goal "description"])` → typed planning placeholder.

Accepted by the type checker during top-down sketching; deliberately rejected by lowerers until replaced with real geometry.

## Core Expression and Math Library

Pure functional helpers for deriving dimensions, transforming lists, sampling noise fields, and generating procedural point clouds. Trigonometric functions take and return radians.

### Expression & Function Forms

#### `define`
`(define name value)` or `(define (fn arg...) body)` — binds a pure helper constant or function before `(model ...)`.
#### `lambda`
`(lambda (arg...) body)` — creates an anonymous function for `map`, `filter`, or `fold`.
#### `if`
`(if condition then-expr else-expr)` — selects one branch from a boolean condition.
#### `quote`
`(quote value)` or `'value` — keeps lists or symbols unevaluated (e.g. `'(center center min)`).
#### `apply`
`(apply fn arg-list)` — invokes `fn` with arguments unpacked from a list (e.g. `(apply union cutters)`).

### Lists and Sequences

#### `list`
`(list v1 v2 ...)` — constructs a list.
#### `range`
`(range count)` or `(range start end)` — integer sequence `0 .. count - 1`.
#### `linspace`
`(linspace start end count)` — `count` evenly spaced numbers including both endpoints.
#### `map`
`(map fn list ...)` — transforms each element with `fn`.
#### `filter`
`(filter pred list)` — retains elements where `pred` returns true.
#### `fold`
`(fold fn init list)` — reduces a list into one accumulated value.
#### `reduce`
Alias of `fold`.
#### `flat-map`
`(flat-map fn list)` — maps each element to a list and concatenates the results.
#### `concat-map`
Alias of `flat-map`.
#### `enumerate`
`(enumerate list)` — pairs each 0-based index with its element.
#### `zip`
`(zip list-a list-b ...)` — combines corresponding items from lists into tuples.
#### `append`
`(append list1 list2 ...)` — concatenates lists.
#### `reverse`
`(reverse list)` — returns elements in reverse order.

### Arithmetic and Scalar Math

#### `+`
`(+ a b ...)` — adds numbers.
#### `-`
`(- a b ...)` — subtracts numbers or negates a single number.
#### `*`
`(* a b ...)` — multiplies numbers.
#### `/`
`(/ a b ...)` — divides numbers.
#### `abs`
`(abs x)` — absolute value.
#### `min`
`(min a b ...)` — smallest value.
#### `max`
`(max a b ...)` — largest value.
#### `floor`
`(floor x)` — rounds down toward negative infinity.
#### `clamp`
`(clamp x lo hi)` — constrains `x` to `[lo, hi]`.
#### `lerp`
`(lerp a b t)` — linear interpolation `a + (b - a) * t`.
#### `invlerp`
`(invlerp a b x)` — inverse linear interpolation factor.
#### `remap`
`(remap x in0 in1 out0 out1)` — maps `x` linearly from `[in0, in1]` to `[out0, out1]`.
#### `smoothstep`
`(smoothstep edge0 edge1 x)` — smooth Hermite transition in `0..1`.
#### `square`
`(square x)` — squares `x` (`x * x`).
#### `cube`
`(cube x)` — cubes `x` (`x * x * x`).
#### `sin`
`(sin rad)` — sine (radians).
#### `cos`
`(cos rad)` — cosine (radians).
#### `tan`
`(tan rad)` — tangent (radians).
#### `atan`
`(atan x)` — single-argument arctangent (returns radians).
#### `atan2`
`(atan2 y x)` — two-argument quadrant-aware arctangent (returns radians).
#### `deg->rad`
`(deg->rad degrees)` — converts degrees to radians.
#### `rad->deg`
`(rad->deg radians)` — converts radians to degrees.
#### `rad`
Alias of `deg->rad`.
#### `deg`
Alias of `rad->deg`.

### Comparisons and Predicates

#### `=`
`(= a b)` — equality test.
#### `<`
`(< a b)` — strictly less than.
#### `<=`
`(<= a b)` — less than or equal.
#### `>`
`(> a b)` — strictly greater than.
#### `>=`
`(>= a b)` — greater than or equal.
#### `and`
`(and a b ...)` — logical conjunction.
#### `or`
`(or a b ...)` — logical disjunction.
#### `not`
`(not a)` — logical negation.
#### `empty?`
`(empty? list)` — true when list has zero elements.
#### `null?`
Alias of `empty?`.
#### `list?`
`(list? v)` — true when `v` is a list.
#### `even?`
`(even? n)` — true when integer `n` is even.
#### `odd?`
`(odd? n)` — true when integer `n` is odd.
#### `zero?`
`(zero? n)` — true when `n = 0`.

### Deterministic Noise and Point Generators

#### `hash01`
`(hash01 x y seed)` — deterministic hash in `[0, 1]`.
#### `hash-signed`
`(hash-signed x y seed)` — deterministic hash in `[-1, 1]`.
#### `noise2`
`(noise2 x y seed)` — smooth 2D deterministic value noise.
#### `fbm2`
`(fbm2 x y seed octaves lacunarity gain)` — multi-octave 2D fractal Brownian motion.
#### `voronoi2`
`(voronoi2 x y seed)` — deterministic cellular field peaking near cell centers.
#### `cell-distance2`
`(cell-distance2 x y seed)` — distance to nearest jittered cellular site.
#### `vec2`
`(vec2 x y)` — constructs a 2D point `(x y)`.
#### `vec3`
`(vec3 x y z)` — constructs a 3D point `(x y z)`.
#### `jitter2`
`(jitter2 x y amount seed)` — deterministically offsets one 2D point.
#### `jittered-grid`
`(jittered-grid rows cols dx dy amount seed)` — 2D grid of jittered points.
#### `voronoi-cells`
`(voronoi-cells rows cols dx dy amount seed)` — deterministic site list paired with `voronoi-cell`.
#### `polar-points`
`(polar-points count radius)` — evenly spaced points around a circle.
#### `organic-loop`
`(organic-loop count radius amount seed)` — closed irregular radial point loop.
#### `wave-loop`
`(wave-loop count radius amplitude frequency phase)` — closed sinusoidal radial point loop.
#### `superellipse-point`
`(superellipse-point angle rx ry exponent)` — one point on a Lamé superellipse.
#### `lorenz-points`
`(lorenz-points count dt scale)` — deterministic Lorenz attractor trajectory points.
#### `rossler-points`
`(rossler-points count dt scale)` — deterministic Rössler attractor trajectory points.
#### `logistic-bifurcation-points`
`(logistic-bifurcation-points r-count samples transient scale)` — logistic map bifurcation point cloud.
#### `henon-points`
`(henon-points count scale)` — deterministic Hénon map points.

### Constants and Symbols

#### `pi`
Circle ratio `π ≈ 3.141592653589793`.
#### `tau`
Full-turn circle constant `2π ≈ 6.283185307179586`.
#### `true`
Boolean true constant (equivalent to `#t`).
#### `false`
Boolean false constant (equivalent to `#f`).
#### `xy`
Principal XY plane symbol.
#### `xz`
Principal XZ plane symbol.
#### `yz`
Principal YZ plane symbol.
#### `start`
Symbolic path start anchor for `path-frame :at`.
#### `end`
Symbolic path end anchor for `path-frame :at`.

## Selectors and Named Keywords

Selectors target edges or faces semantically so edits survive parametric rebuilds.

### Shared keyword value expectations

- `:offset`, `:rotate`, `:origin`, `:x`, `:normal` → 3D point `'(x y z)`
- `clip-box :x/:y/:z` → 2-item numeric range `'(min max)`
- `:openings` → sketch or list of sketches
- `:edges` → edge selector string, `(tag id)`, or `target-id:` handle
- `:faces` → face selector string, `(tag id)`, or `target-id:` handle

### `:align`

Supported on `box`, `sphere`, `cylinder`, and `cone`. Expects a 3-axis tuple where each axis is `min`, `center`, or `max`:

```scheme
(box 40mm 20mm 10mm :align '(min center max))
```

### Edge selectors

Used by `fillet`, `chamfer`, and `tag-edge`. Examples: `"top"`, `"bottom"`, `"front"`, `"axis-z"`, `"x-min+z-max"`, `"left+vertical"`, `"target-id:body:edge:..."`.

### Face selectors

Used by `shell` and `tag-face`. Examples: `"top"`, `"bottom"`, `"x-min"`, `"planar+normal-z+area-max"`, `"target-id:body:face:..."`.

### `path-frame :at`

Accepts `start`, `end`, or a numeric position `0..1`.

## Verify and Analysis Clauses

Executable contracts embedded directly inside `(model ...)` (or `define-component`) verify topology, bed contact, clearances, and engineering load cases.

### `verify`

`(verify (tag id) [(intent text)] [(severity error|warning)] [(when bool-expr) | :when bool-expr] (metric alias metric-expr) (expect alias predicate))` → runtime verification contract.

```scheme
(verify
  (tag watertight)
  (intent "Exported mesh must be closed with zero non-manifold edges")
  (severity error)
  (metric bad_edges (stl non-manifold-edge-count))
  (expect bad_edges (= 0)))
```

### `tag`

`(tag stable-id [target-selector...])` — stable identifier for a `verify` clause, optionally referencing named part or topology targets.

### `intent`

`(intent "why this requirement matters")` — human-readable engineering rationale shown alongside pass/fail evidence.

### `severity`

`(severity error|warning)` — `error` (default) blocks passing verification; `warning` records amber non-blocking diagnostics.

### `when`

`(when bool-expr)` (or `:when bool-expr`) — optional boolean gate evaluated from active parameters (supports boolean parameter names plus `not`, `and`, `or`). False returns explicit `skipped` evidence.

### `metric`

`(metric alias (namespace key [args...]))` — measures one runtime property:

- **Manifest:** `manifest has-step`, `manifest has-model-stl`, `manifest part-count`, `manifest edge-target-count`, `manifest face-target-count`, `manifest export-format-count`
- **STL mesh:** `stl triangle-count`, `stl connected-component-count`, `stl non-manifold-edge-count`, `stl overhang-face-count`, `stl bed-contact-area-ratio [part-id]`, `stl bed-contact-x-span-ratio [part-id]`, `stl bed-contact-y-span-ratio [part-id]`
- **Clearance:** `clearance min-distance selector-a selector-b`

### `expect`

`(expect alias (op literal))` — evaluates the measured metric against `=`, `>`, `>=`, `<`, or `<=`.

### `analysis`

`(analysis id (linear-static :part part-id) ...)` → declarative finite-element / engineering study contract.

Binds material properties, tetrahedral mesh controls, fixed boundary conditions, and applied surface forces to durable `tag-face` selectors right inside the CAD source:

```scheme
(model
  (params (number load_n 60 :min 10 :max 200 :step 10 :unit "N"))
  (tag-face mounting :faces "x-min" bracket)
  (tag-face load_pad :faces "top" bracket)
  (part bracket (box 80mm 24mm 10mm :align '(min center min)))
  (analysis bracket-static
    (linear-static :part bracket)
    (material petg-printed :young-modulus 2100MPa :poisson-ratio 0.35 :density 1270kg-per-m3 :yield-strength 45MPa)
    (volume-mesh :element tet4 :size 4mm)
    (fixed :faces (tag mounting))
    (surface-force :faces (tag load_pad) :total [0N 0N (- load_n)])
    (solve :method sparse-direct)))
```

## Bound Project Lifecycle

When you open a file-backed project in Ecky, its `.ecky` file is the authoritative source. Saving edits in Ecky or an external editor automatically records an immutable revision, compiles, and renders it; failed revisions stay in history with their diagnostics without stalling the watcher — saving a fix or reverting `model.ecky` to the last working source re-triggers sync and recovers automatically.

Changing a parameter's default in `(params ...)` updates that parameter's active value to the new default on the next sync/render, while preserving untouched user overrides on other parameters (within declared bounds). Export STL, STEP, or 3MF from a rendered revision; STEP availability reflects actual analytic B-Rep provenance rather than a hidden conversion. Use `view` with `offset-part` for exploded inspection without altering exported coordinates.

<!-- ECKY_GENERATED_SURFACE_REFERENCE_START -->
| Form | Kind | Signature | Backends | Description | Example |
| --- | --- | --- | --- | --- | --- |
| `*` | numericHelper | `(* a b...)` | freecad, mesh/native | Multiplies numbers. | `(* radius 2)` |
| `+` | numericHelper | `(+ a b...)` | freecad, mesh/native | Adds numbers. | `(+ width clearance)` |
| `-` | numericHelper | `(- a b...)` | freecad, mesh/native | Subtracts numbers or negates one number. | `(- outer inner)` |
| `/` | numericHelper | `(/ a b...)` | freecad, mesh/native | Divides numbers. | `(/ width 2)` |
| `<` | booleanHelper | `(< a b)` | freecad, mesh/native | Boolean predicate or comparator for conditionals and filtering. | `(< 2 1)` |
| `<=` | booleanHelper | `(<= a b)` | freecad, mesh/native | Boolean predicate or comparator for conditionals and filtering. | `(<= 2 1)` |
| `=` | booleanHelper | `(= a b)` | freecad, mesh/native | Boolean predicate or comparator for conditionals and filtering. | `(= 2 1)` |
| `>` | booleanHelper | `(> a b)` | freecad, mesh/native | Boolean predicate or comparator for conditionals and filtering. | `(> 2 1)` |
| `>=` | booleanHelper | `(>= a b)` | freecad, mesh/native | Boolean predicate or comparator for conditionals and filtering. | `(>= 2 1)` |
| `abs` | numericHelper | `(abs value)` | freecad, mesh/native | Returns absolute value. | `(abs offset)` |
| `analysis` | modelClause | `(analysis id analysis-clause...)` | freecad, mesh/native | Declares an authored FEM/engineering analysis contract tied to model parts and selector tags. | `(analysis load-case (linear-static :part body) (fixed :face-tag mounting) (solve :method direct))` |
| `and` | booleanHelper | `(and value...)` | freecad, mesh/native | Boolean predicate or comparator for conditionals and filtering. | `(and true false)` |
| `append` | expressionForm | `(append list...)` | freecad, mesh/native | Concatenates lists. | `(append front-points back-points)` |
| `apply` | expressionForm | `(apply fn args)` | freecad, mesh/native | Calls a function with arguments from a list. | `(apply union cutters)` |
| `arc-array` | cadOp | `(arc-array count radius start-angle end-angle geometry)` | freecad, mesh/native | Repeats geometry along an arc. | `(arc-array 8 30 0 180 notch)` |
| `atan` | numericHelper | `(atan value)` | freecad, mesh/native | Single-argument arctangent returning radians. | `(atan slope)` |
| `atan2` | numericHelper | `(atan2 y x)` | freecad, mesh/native | Two-argument arctangent returning radians. | `(atan2 y x)` |
| `attractor-field` | wallPatternMode | `attractor-field` | mesh/native | Seeded chaotic attractor-style field. | `(wall-pattern (:mode attractor-field :depth 0.6 :uFreq 5 :vFreq 5 :seed 7) target)` |
| `begin` | modelWrapper | `(begin clause...)` | freecad, mesh/native | Groups multiple model clauses where a single clause position is expected. | `(model (begin (params ...) (part body ...)))` |
| `bezier-path` | cadOp | `(bezier-path points)` | freecad, mesh/native | Builds a cubic Bézier path from control points; native lowering uses a fixed 16 samples per cubic, so the path is an approximation. | `(bezier-path ((0 0 0) (8 0 0) (8 8 12) (16 8 12)))` |
| `box` | cadOp | `(box x y z :align '(x y z))` | freecad, mesh/native | Creates an axis-aligned rectangular solid. | `(box 40 20 10 :align '(min center min))` |
| `bspline` | cadOp | `(bspline points :closed #t\|#f)` | freecad, mesh/native | Builds a 2D B-spline sketch from control points. | `(bspline points :closed #t)` |
| `build` | cadOp | `(build expr...)` | freecad, mesh/native | Build container for grouped construction forms. | `(build (shape body) (result body))` |
| `cell-distance2` | numericHelper | `(cell-distance2 x y seed)` | freecad, mesh/native | Distance-like deterministic value to nearest jittered cellular site. | `(cell-distance2 x y seed)` |
| `cellular` | wallPatternMode | `cellular` | mesh/native | Seeded cellular/Voronoi-like displacement field. | `(wall-pattern (:mode cellular :depth 0.6 :uFreq 5 :vFreq 5 :seed 7) target)` |
| `chamfer` | cadOp | `(chamfer distance [:edges selector] solid)` | freecad, mesh/native | Bevels edges of a solid. \`:edges\` accepts coarse selectors like \`bottom\`, \`front\`, \`axis-z\`, \`y-max\`, or \`x-min+z-max\`; exact backends also accept \`target-id:<id>\` and \`target-ids:<id>\|<id>\`. | `(chamfer 1 :edges "bottom" body)` |
| `circle` | cadOp | `(circle radius [:plane xy\|yz\|xz])` | freecad, mesh/native | Creates a circular sketch/profile on XY (default), YZ, or XZ. | `(circle 20)` |
| `clamp` | numericHelper | `(clamp value min max)` | freecad, mesh/native | Constrains value to a numeric interval. | `(clamp depth 0 3)` |
| `clip-box` | cadOp | `(clip-box geometry :x '(min max) :y '(min max) :z '(min max))` | freecad, mesh/native | Clips geometry by an axis-aligned box; all three ranges are required. | `(clip-box body :x '(0 100) :y '(-30 30) :z '(0 40))` |
| `clip-plane` | cadOp | `(clip-plane geometry :origin '(x y z) :normal '(x y z) [:keep "positive"\|"negative"])` | freecad, mesh/native | Clips geometry against an oriented plane. \`:keep\` is text; quote it to avoid unresolved local symbols. | `(clip-plane body :origin '(0 0 10) :normal '(0 0 1) :keep "positive")` |
| `common` | cadOp | `(common shape...)` | freecad, mesh/native | Keeps shared volume of solids or shared area of coplanar 2D sketches. | `(common a b)` |
| `compound` | cadOp | `(compound geometry...)` | freecad, mesh/native | Groups geometry without fusing into one solid. | `(compound body bolts)` |
| `concat-map` | expressionForm | `(concat-map fn list)` | freecad, mesh/native | Maps each item to a list and concatenates the results. | `(flat-map (lambda (i) (list i (- i))) (range 3))` |
| `cone` | cadOp | `(cone r1 r2 height)` | freecad, mesh/native | Creates a circular cone or tapered cylinder along local Z. | `(cone 12 6 30)` |
| `cos` | numericHelper | `(cos radians)` | freecad, mesh/native | Trigonometric helper using radians. | `(cos (deg->rad 45))` |
| `cube` | numericHelper | `(cube value)` | freecad, mesh/native | Raises a number to a small fixed power. | `(cube radius)` |
| `cut` | cadOp | `(cut base cutter...)` | freecad, mesh/native | Subtracts cutter solids or coplanar 2D sketches from a base. | `(cut body hole)` |
| `cylinder` | cadOp | `(cylinder radius height)` | freecad, mesh/native | Creates a circular cylinder along local Z. For a polygonal prism, extrude a regular-polygon. | `(cylinder 8 30)` |
| `define` | expressionForm | `(define name value)` | freecad, mesh/native | Defines a helper value or function in expression scope. | `(define wall 2)` |
| `define-component` | componentPlacementForm | `(define-component id (signature...) [(ports ...)] [(verify ...)] geometry)` | freecad, mesh/native | Declares closed reusable local geometry and optional ports. | `(define-component latch () (ports (port mount :type "mount.v1" :frame (frame :origin '(0 0 0) :x-axis '(1 0 0) :z-axis '(0 0 1)))) (box 20 4 2))` |
| `deg` | numericHelper | `(deg radians)` | freecad, mesh/native | Converts radians to degrees. | `(deg angle-rad)` |
| `deg->rad` | numericHelper | `(deg->rad degrees)` | freecad, mesh/native | Converts degrees to radians. | `(deg->rad 90)` |
| `diamond` | wallPatternMode | `diamond` | mesh/native | Cross-hatched diamond displacement field. | `(wall-pattern (:mode diamond :depth 0.6 :uFreq 5 :vFreq 5 :seed 7) target)` |
| `diamond-field` | wallPatternMode | `diamond-field` | mesh/native | Alias-style diamond periodic implicit field. | `(wall-pattern (:mode diamond-field :depth 0.6 :uFreq 5 :vFreq 5 :seed 7) target)` |
| `difference` | cadOp | `(difference base cutter...)` | freecad, mesh/native | Subtracts cutter solids or coplanar 2D sketches from a base. | `(difference body hole)` |
| `draft` | cadOp | `(draft angle solid)` | freecad, mesh/native | Applies a draft angle to a solid. | `(draft 2deg body)` |
| `ellipse` | cadOp | `(ellipse rx ry [:plane xy\|yz\|xz])` | freecad, mesh/native | Creates an elliptical 2D profile with radii along local X and Y on XY (default), YZ, or XZ. | `(ellipse 10 4)` |
| `empty` | cadOp | `(empty)` | freecad, mesh/native | Empty geometry identity element for conditional features. Neutral in \`union\`, \`difference\` cutters, \`compound\`, and propagates empty through transforms and \`extrude\`. | `(union body (if (> bump 0) (box 4 4 bump) (empty)))` |
| `empty?` | booleanHelper | `(empty? value)` | freecad, mesh/native | Boolean predicate or comparator for conditionals and filtering. | `(empty? '())` |
| `end` | coreConstant | `end` | freecad, mesh/native | Symbolic endpoint accepted by path-frame \`:at\`. | `(path-frame rail :at end :up '(0 0 1))` |
| `enumerate` | expressionForm | `(enumerate list)` | freecad, mesh/native | Pairs each index with its list item. | `(map (lambda ((index value)) (list index value)) (enumerate (range 4)))` |
| `even?` | booleanHelper | `(even? number)` | freecad, mesh/native | Boolean predicate or comparator for conditionals and filtering. | `(even? 2)` |
| `extrude` | cadOp | `(extrude sketch-or-image height [:plane xy\|yz\|xz] [:symmetric #t\|#f] [:width w] [:depth d] [:fit contain\|stretch] [:threshold 0..1] [:foreground dark\|light])` | freecad, mesh/native | Extrudes a planar sketch along its plane normal (+Z on XY, +X on YZ, -Y on XZ; \`:plane\` can also orient an XY sketch at extrude time), or traces raster foreground coverage into contours before the same extrusion. One raster dimension preserves source aspect ratio; two contain and center by default. \`:fit stretch\` explicitly fills a non-matching box. | `(extrude (slot-overall 16mm 6mm :plane yz) 10mm :symmetric #t)` |
| `false` | coreConstant | `false` | freecad, mesh/native | Boolean constant equivalent to \`#t\` or \`#f\`. | `(if false body fallback)` |
| `fbm` | wallPatternMode | `fbm` | mesh/native | Fractal noise displacement field. | `(wall-pattern (:mode fbm :depth 0.6 :uFreq 5 :vFreq 5 :seed 7) target)` |
| `fbm2` | numericHelper | `(fbm2 x y seed octaves lacunarity gain)` | freecad, mesh/native | fractal Brownian motion built from deterministic noise2 octaves. | `(fbm2 x y seed 4 2.0 0.5)` |
| `feature` | modelClause | `(feature id :role role [:params (key...)] geometry)` | freecad, mesh/native | Declares renderable geometry plus semantic role and primary control metadata. | `(feature shell :role enclosure :params (width wall) (box width 40 wall))` |
| `fillet` | cadOp | `(fillet radius [:edges selector] solid)` | freecad, mesh/native | Rounds edges of a solid. \`:edges\` accepts coarse selectors like \`top\`, \`left\`, \`axis-z\`, \`x-min\`, or \`x-min+z-max\`; exact backends also accept \`target-id:<id>\` and \`target-ids:<id>\|<id>\`. | `(fillet 2 :edges "x-min+z-max" body)` |
| `filter` | expressionForm | `(filter fn list)` | freecad, mesh/native | Keeps list items where predicate returns true. | `(filter (lambda (i) (even? i)) (range 8))` |
| `flat-map` | expressionForm | `(flat-map fn list)` | freecad, mesh/native | Maps each item to a list and concatenates the results. | `(flat-map (lambda (i) (list i (- i))) (range 3))` |
| `floor` | numericHelper | `(floor value)` | freecad, mesh/native | Rounds down to an integer-valued number. | `(floor segments)` |
| `fold` | expressionForm | `(fold fn initial list)` | freecad, mesh/native | Reduces a list into a single accumulated value. | `(fold + 0 (range 5))` |
| `for-compound` | cadOp | `(for-compound (index count) body)` | freecad, mesh/native | Loops \`index\` from \`0\` to \`count - 1\`, evaluates \`body\`, and compounds the results (macro alias for \`repeat-compound\`). | `(for-compound (i 6) (translate (* i 10) 0 0 (box 4 4 4)))` |
| `for-union` | cadOp | `(for-union (index count) body)` | freecad, mesh/native | Loops \`index\` from \`0\` to \`count - 1\`, evaluates \`body\`, and unions the results (macro alias for \`repeat-union\`). | `(for-union (i 6) (translate (* i 10) 0 0 (box 4 4 4)))` |
| `fourier` | wallPatternMode | `fourier` | mesh/native | Layered sine/cosine Fourier-style displacement field. | `(wall-pattern (:mode fourier :depth 0.6 :uFreq 5 :vFreq 5 :seed 7) target)` |
| `frame` | componentPlacementForm | `(frame :origin '(x y z) :x-axis '(x y z) :z-axis '(x y z))` | freecad, mesh/native | Defines origin/x/z; derives y as z cross x. | `(frame :origin '(50 0 15) :x-axis '(0 1 0) :z-axis '(1 0 0))` |
| `fuse` | cadOp | `(fuse shape...)` | freecad, mesh/native | Boolean union/fuse of solids or coplanar 2D sketches. | `(fuse a b c)` |
| `grid-array` | cadOp | `(grid-array rows cols dx dy geometry)` | freecad, mesh/native | Repeats geometry on a 2D grid. | `(grid-array 3 5 12 12 hole)` |
| `groove` | cadOp | `(groove solid profile path)` | freecad, mesh/native | Removes material: sweeps \`profile\` along \`path\` and subtracts it from \`solid\`. | `(groove (box 20 20 20) (circle 3) (path (0 0 0) (0 0 30)))` |
| `gyroid` | wallPatternMode | `gyroid` | mesh/native | triply periodic gyroid implicit field. | `(wall-pattern (:mode gyroid :depth 0.6 :uFreq 5 :vFreq 5 :seed 7) target)` |
| `hammered` | wallPatternMode | `hammered` | mesh/native | Seeded hammered texture using deterministic noise. | `(wall-pattern (:mode hammered :depth 0.6 :uFreq 5 :vFreq 5 :seed 7) target)` |
| `hash-signed` | numericHelper | `(hash-signed x y seed)` | freecad, mesh/native | Deterministic signed hash value for offsets and jitter. | `(hash-signed ix iy seed)` |
| `hash01` | numericHelper | `(hash01 x y seed)` | freecad, mesh/native | Deterministic hash value in the 0..1 range for procedural variation. | `(hash01 ix iy seed)` |
| `heightfield` | cadOp | `(heightfield image-path :width w :depth d :relief-height h :base-thickness t [:invert bool])` | mesh/native | Builds a raster heightfield with a positive base and relief height on the native mesh path. | `(heightfield image-path :width 40mm :depth 30mm :relief-height 4mm :base-thickness 2mm :invert #f)` |
| `helical-ridge` | cadOp | `(helical-ridge :radius r :pitch p :height h :base-width w :crest-width w :depth d [:female #t] [:clearance c] [:lefthand #t])` | freecad, mesh/native | Creates a printable trapezoid ridge swept along a cylindrical helix. | `(helical-ridge :radius 32 :pitch 5.25 :height 16.8 :base-width 1.45 :crest-width 0.55 :depth 1.5)` |
| `henon-points` | pointListHelper | `(henon-points count scale)` | freecad, mesh/native | Samples deterministic Henon map points. | `(henon-points 100 12)` |
| `hull` | cadOp | `(hull solid...)` | mesh/native | Convex hull of the child solids as a single closed BREP solid. | `(hull (sphere 6) (translate 30 0 0 (sphere 6)))` |
| `if` | expressionForm | `(if condition then else)` | freecad, mesh/native | Chooses between two expressions from a boolean condition. | `(if useCap (sphere r) (cylinder r h))` |
| `import-profile` | cadOp | `(import-profile path)` | mesh/native | Imports exact planar profile regions with their outer and inner wires from a content-addressed STEP asset. Positive offsets expand outer boundaries and shrink holes. | `(import-profile "/absolute/path/profile-assets/<digest>.step")` |
| `import-step` | cadOp | `(import-step path)` | mesh/native | Imports an exact STEP payload through native Direct OCCT. | `(import-step "/absolute/path/component.step")` |
| `import-stl` | cadOp | `(import-stl path [:target-triangles n :max-error d [:preserve-boundaries #t\|#f]])` | freecad, mesh/native | Imports an STL file as geometry. Optional preparation keywords keep the raw source and derive a bounded indexed mesh. | `(import-stl "/tmp/part.stl" :target-triangles 4000 :max-error 0.05 :preserve-boundaries #t)` |
| `intersection` | cadOp | `(intersection shape...)` | freecad, mesh/native | Keeps shared volume of solids or shared area of coplanar 2D sketches. | `(intersection a b)` |
| `invlerp` | numericHelper | `(invlerp start end value)` | freecad, mesh/native | Maps a value from an interval to its unbounded interpolation factor. | `(invlerp 0 100 height)` |
| `jitter2` | pointListHelper | `(jitter2 x y amount seed)` | freecad, mesh/native | Returns a deterministic jittered 2D point from a base coordinate. | `(jitter2 10 20 2 seed)` |
| `jittered-grid` | pointListHelper | `(jittered-grid rows cols dx dy amount seed)` | freecad, mesh/native | Builds a deterministic grid of jittered 2D points. | `(jittered-grid 4 6 12 12 2 seed)` |
| `lambda` | expressionForm | `(lambda (arg...) body)` | freecad, mesh/native | Creates an anonymous function for map/filter/fold helpers. | `(lambda (i) (translate (* i pitch) 0 0 cutter))` |
| `lerp` | numericHelper | `(lerp a b t)` | freecad, mesh/native | Linear interpolation from a to b by t. | `(lerp 10 20 0.25)` |
| `let` | modelWrapper | `(let ((name value)...) clause...)` | freecad, mesh/native | Binds model-level constants for following clauses; bindings in one let are parallel. | `(model (let ((r 20)) (part body (sphere r))))` |
| `let*` | modelWrapper | `(let* ((name value)...) clause...)` | freecad, mesh/native | Sequential model-level binding form; later bindings can use earlier bindings. | `(model (let* ((r 20) (h (* r 3))) (part body (cylinder r h))))` |
| `linear-array` | cadOp | `(linear-array count dx dy dz geometry)` | freecad, mesh/native | Repeats geometry in a linear sequence. | `(linear-array 4 12 0 0 rib)` |
| `linspace` | expressionForm | `(linspace start end count)` | freecad, mesh/native | Builds evenly spaced samples including endpoints. | `(linspace 0 360 12)` |
| `list` | expressionForm | `(list value...)` | freecad, mesh/native | Builds a list value. | `(list x y z)` |
| `list?` | booleanHelper | `(list? value)` | freecad, mesh/native | Boolean predicate or comparator for conditionals and filtering. | `(list? '())` |
| `location` | cadOp | `(location frame :offset '(x y z) :rotate '(x y z))` | freecad, mesh/native | Creates a placement from a frame and optional local transform. | `(location (plane :origin '(80 0 6)) :rotate '(0 90 0))` |
| `loft` | cadOp | `(loft distance profile1 profile2 ...)` | freecad, mesh/native | Creates a solid through at least two sketch profiles across the given distance. | `(loft 30mm (circle 10mm) (rounded-rect 12mm 8mm 2mm))` |
| `logistic-bifurcation-points` | pointListHelper | `(logistic-bifurcation-points r-count samples transient scale)` | freecad, mesh/native | Builds deterministic points from the logistic map bifurcation diagram. | `(logistic-bifurcation-points 24 8 16 30)` |
| `lorenz-points` | pointListHelper | `(lorenz-points count dt scale)` | freecad, mesh/native | Samples a deterministic Lorenz attractor projection. | `(lorenz-points 80 0.01 4)` |
| `make-face` | cadOp | `(make-face sketch)` | freecad, mesh/native | Turns a closed sketch into a face-like profile for downstream ops. | `(make-face (polygon points))` |
| `map` | expressionForm | `(map fn list ...)` | freecad, mesh/native | Transforms each list item with a function. | `(map (lambda (i) (* i 10)) (range 4))` |
| `max` | numericHelper | `(max a b...)` | freecad, mesh/native | Returns largest number. | `(max wall 1.2)` |
| `mesh` | cadOp | `(mesh :vertices ((x y z) ...) :triangles ((a b c) ...))` | mesh/native | Creates bounded indexed triangle geometry. Open orientable surfaces are allowed; invalid indices, degenerate faces, duplicates, non-manifold edges, or inconsistent winding reject. | `(mesh :vertices ((0 0 0) (10 0 0) (0 10 0)) :triangles ((0 1 2)))` |
| `mesh-anchor` | cadOp | `(mesh-anchor triangle-index barycentric-0 barycentric-1 barycentric-2)` | mesh/native | Declares one exact triangle seed used inside a native mesh \`surface-trim\` path. | `(mesh-anchor 42 0.2 0.3 0.5)` |
| `meta` | modelClause | `(meta key value)` | freecad, mesh/native | Stores literal model metadata in Core IR; \`:title\` labels the exported document and \`units strict\` enables dimensional checks. | `(meta :title "Bottle cage")` |
| `min` | numericHelper | `(min a b...)` | freecad, mesh/native | Returns smallest number. | `(min wall max-wall)` |
| `mirror` | cadOp | `(mirror axis offset geometry)` | freecad, mesh/native | Mirrors geometry across the \`x\`, \`y\`, or \`z\` plane at offset. | `(mirror "x" 0 body)` |
| `neovius` | wallPatternMode | `neovius` | mesh/native | Triply periodic Neovius implicit field. | `(wall-pattern (:mode neovius :depth 0.6 :uFreq 5 :vFreq 5 :seed 7) target)` |
| `noise2` | numericHelper | `(noise2 x y seed)` | freecad, mesh/native | smooth deterministic value noise sampled at 2D coordinates. | `(noise2 (* x 0.1) (* y 0.1) seed)` |
| `not` | booleanHelper | `(not value)` | freecad, mesh/native | Boolean predicate or comparator for conditionals and filtering. | `(not false)` |
| `null?` | booleanHelper | `(null? value)` | freecad, mesh/native | Boolean predicate or comparator for conditionals and filtering. | `(null? '())` |
| `odd?` | booleanHelper | `(odd? number)` | freecad, mesh/native | Boolean predicate or comparator for conditionals and filtering. | `(odd? 2)` |
| `offset` | cadOp | `(offset distance sketch)` | freecad, mesh/native | Offsets a sketch/profile by distance. | `(offset 2 profile)` |
| `offset-rounded` | cadOp | `(offset-rounded distance sketch)` | freecad, mesh/native | Offsets a sketch with rounded joins where supported. | `(offset-rounded 2 profile)` |
| `or` | booleanHelper | `(or value...)` | freecad, mesh/native | Boolean predicate or comparator for conditionals and filtering. | `(or true false)` |
| `organic-loop` | pointListHelper | `(organic-loop count radius amount seed)` | freecad, mesh/native | Builds a deterministic irregular loop around a radius. | `(organic-loop 32 30 4 seed)` |
| `params` | modelClause | `(params control... [:relations ((op expr-a expr-b)...)])` | freecad, mesh/native | Declares user-visible controls, default parameter values, and optional cross-parameter \`:relations\` constraints (\`<\`, \`<=\`, \`>\`, \`>=\`) supporting parameter keys, numbers, and arithmetic expressions (\`+\`, \`-\`, \`*\`, \`/\`, \`min\`, \`max\`, \`abs\`, \`sqrt\`). | `(params (number wall 2mm :min 1 :max 6) (number radius 20mm :min 5 :max 80) :relations ((< (* 2 wall) radius)))` |
| `part` | modelClause | `(part id geometry)` | freecad, mesh/native | Declares a named renderable part from a solid, sketch, path, or compound expression. | `(part body (cylinder radius height))` |
| `path` | cadOp | `(path segment...)` | freecad, mesh/native | Builds a path from path segments. | `(path (polyline points))` |
| `path-frame` | cadOp | `(path-frame path :at start\|end\|t :up '(x y z))` | freecad, mesh/native | Computes a local frame along a path parameter. | `(path-frame rail :at end :up '(0 0 1))` |
| `pi` | numericConstant | `pi` | freecad, mesh/native | Built-in circle constant. | `(* radius pi)` |
| `place` | cadOp | `(place frame geometry :offset '(x y z) :rotate '(x y z))` | freecad, mesh/native | Places geometry in a local coordinate frame. | `(place end-frame (cylinder 4 18) :offset '(0 0 -9))` |
| `place-component` | componentPlacementForm | `(place-component (component :param value ...) :from port-id :to (port-ref part-id port-id) :normal aligned\|opposed [:roll degrees] [:offset '(x y z)] [:mirror none\|x\|y])` | freecad, mesh/native | Mates source and target ports without Euler math. | `(place-component (latch) :from mount :to (port-ref enclosure side-left-latch) :normal opposed)` |
| `plane` | cadOp | `(plane :origin '(x y z) :x '(x y z) :normal '(x y z))` | freecad, mesh/native | Creates a local coordinate plane. | `(plane :origin '(80 0 6) :normal '(0 0 1))` |
| `polar-points` | pointListHelper | `(polar-points count radius)` | freecad, mesh/native | Builds evenly spaced points around a circle. | `(polar-points 32 20)` |
| `polygon` | cadOp | `(polygon ((x y)...) [:plane xy\|yz\|xz])` | freecad, mesh/native | Creates a closed polygon sketch from 2D points. | `(polygon ((0 0) (40 0) (40 20) (0 20)))` |
| `polyhedron` | cadOp | `(polyhedron :vertices ((x y z) ...) :triangles ((a b c) ...))` | mesh/native | Creates one closed orientable indexed triangle solid after deterministic topology validation. | `(polyhedron :vertices ((0 0 0) (10 0 0) (0 10 0) (0 0 10)) :triangles ((0 2 1) (0 1 3) (1 2 3) (2 0 3)))` |
| `polyline` | cadOp | `(polyline points)` | freecad, mesh/native | Builds a connected line path from points. | `(polyline ((0 0) (10 0) (10 5)))` |
| `port` | componentPlacementForm | `(port id :type type-id :frame frame [:compatible-with '(type-id ...)] [:params ((name value) ...)])` | freecad, mesh/native | Declares one stable typed local interface. | `(port mount :type "mount.v1" :frame local-frame)` |
| `port-ref` | componentPlacementForm | `(port-ref part-id port-id)` | freecad, mesh/native | References one target port. | `(port-ref enclosure side-left-latch)` |
| `ports` | componentPlacementForm | `(ports (port ...) ...)` | freecad, mesh/native | Groups local interfaces. | `(ports (port mount :type "mount.v1" :frame local-frame))` |
| `profile` | cadOp | `(profile :outer sketch :holes sketch-or-list [:plane xy\|yz\|xz])` | freecad, mesh/native | Builds a face profile from an outer loop and optional hole loops on XY (default), YZ, or XZ. | `(profile :outer (circle 20) :holes (circle 6))` |
| `protrude` | cadOp | `(protrude image-path height [:width w] [:depth d] [:fit contain\|stretch] [:foreground dark\|light])` | mesh/native | Raises continuous raster foreground coverage above local Z=0. One physical dimension preserves source aspect ratio; two contain and center by default. \`:fit stretch\` explicitly fills a non-matching box. Transparent pixels remain empty; an internal closure epsilon stays below the authored base plane. | `(protrude image-path 4 :width 100 :depth 70 :fit contain :foreground dark)` |
| `quote` | expressionForm | `(quote value) or 'value` | freecad, mesh/native | Prevents evaluation of symbols/lists for literal data such as align tuples. | `'(center center min)` |
| `rad` | numericHelper | `(rad degrees)` | freecad, mesh/native | Converts degrees to radians. | `(rad 90)` |
| `rad->deg` | numericHelper | `(rad->deg radians)` | freecad, mesh/native | Converts radians to degrees. | `(rad->deg pi-angle)` |
| `radial-array` | cadOp | `(radial-array count radius geometry)` | freecad, mesh/native | Repeats geometry around a circle. | `(radial-array 12 30 spoke)` |
| `range` | expressionForm | `(range count)` | freecad, mesh/native | Builds integer indices from 0 to count - 1. | `(range 8)` |
| `rectangle` | cadOp | `(rectangle width height [:plane xy\|yz\|xz])` | freecad, mesh/native | Creates a rectangular sketch/profile on XY (default), YZ, or XZ. | `(rectangle 40 20)` |
| `reduce` | expressionForm | `(reduce fn initial list)` | freecad, mesh/native | Reduces a list into a single accumulated value. | `(fold + 0 (range 5))` |
| `regular-polygon` | cadOp | `(regular-polygon sides radius :rotation deg)` | freecad, mesh/native | Creates a regular n-gon 2D profile by side count and circumradius. | `(regular-polygon 6 10)` |
| `remap` | numericHelper | `(remap value in-start in-end out-start out-end)` | freecad, mesh/native | Linearly maps a value between two intervals. | `(remap height 0 100 1 3)` |
| `repeat` | cadOp | `(repeat index count body)` | freecad, mesh/native | Repeats \`body\` for \`index\` in \`0..count\` and combines the results. | `(repeat i 6 (translate (* i 10) 0 0 (box 4 4 4)))` |
| `repeat-compound` | cadOp | `(repeat-compound index count body)` | freecad, mesh/native | Repeats \`body\` for \`index\` in \`0..count\` and combines the results. | `(repeat-compound i 6 (translate (* i 10) 0 0 (box 4 4 4)))` |
| `repeat-pick` | cadOp | `(repeat-pick index count body)` | freecad, mesh/native | Repeats \`body\` for \`index\` in \`0..count\` for selector/collection expansion. | `(repeat-pick i 4 (translate (* i 10) 0 0 (box 4 4 4)))` |
| `repeat-union` | cadOp | `(repeat-union index count body)` | freecad, mesh/native | Repeats \`body\` for \`index\` in \`0..count\` and combines the results. | `(repeat-union i 6 (translate (* i 10) 0 0 (box 4 4 4)))` |
| `result` | cadOp | `(result geometry)` | freecad, mesh/native | Selects final geometry from a build context. | `(result body)` |
| `reverse` | expressionForm | `(reverse list)` | freecad, mesh/native | Returns list items in reverse order. | `(reverse points)` |
| `revolve` | cadOp | `(revolve sketch angle)` | freecad, mesh/native | Revolves a sketch profile around an axis. | `(revolve profile 360)` |
| `rib` | cadOp | `(rib solid profile path)` | freecad, mesh/native | Adds material: sweeps \`profile\` along \`path\` and unions it onto \`solid\`. | `(rib (box 20 20 20) (circle 3) (path (0 0 0) (0 0 30)))` |
| `ribs` | wallPatternMode | `ribs` | mesh/native | Straight rib pattern along the shell parameter direction. | `(wall-pattern (:mode ribs :depth 0.6 :uFreq 5 :vFreq 5 :seed 7) target)` |
| `ring` | cadOp | `(ring outer-radius inner-radius)` | freecad, mesh/native | Creates an annular sketch aliasing to a profile with one outer and one hole circle. | `(ring 20 10)` |
| `rings` | wallPatternMode | `rings` | mesh/native | Ring bands around the shell parameter direction. | `(wall-pattern (:mode rings :depth 0.6 :uFreq 5 :vFreq 5 :seed 7) target)` |
| `rossler-points` | pointListHelper | `(rossler-points count dt scale)` | freecad, mesh/native | Samples a deterministic Rossler attractor projection. | `(rossler-points 80 0.03 6)` |
| `rotate` | cadOp | `(rotate x-deg y-deg z-deg geometry)` | freecad, mesh/native | Rotates geometry in degrees around local axes. | `(rotate 0 0 45 body)` |
| `rounded-polygon` | cadOp | `(rounded-polygon points radius [segments] [:plane xy\|yz\|xz]) \| (rounded-polygon points :radii '(r0 r1 ...) [:plane xy\|yz\|xz])` | freecad, mesh/native | Creates a polygon profile with uniform or per-vertex rounded corners (0 for sharp vertices). | `(rounded-polygon ((0 0) (40 0) (32 24) (0 24)) :radii '(4 4 1 1))` |
| `rounded-rect` | cadOp | `(rounded-rect width height radius [:plane xy\|yz\|xz]) \| (rounded-rect width height :radii '(r-bl r-br r-tr r-tl) [:plane xy\|yz\|xz])` | freecad, mesh/native | Creates a rectangle profile with uniform or per-corner radii \`[r-bl, r-br, r-tr, r-tl]\` (0 for sharp corners). | `(rounded-rect 40 20 :radii '(10 10 2 2))` |
| `sampled-radial-loft` | cadOp | `(sampled-radial-loft (theta z fz) :height h :z-steps n :theta-steps n :radius expr :z-map expr?)` | freecad, mesh/native | Samples radial sections across height, then lofts the wires/faces into a solid. | `(sampled-radial-loft (theta z fz) :height 40 :z-steps 24 :theta-steps 72 :radius (+ 18 (* 2 (sin (+ (* theta 6) (* fz 3.141592653589793))))))` |
| `scale` | cadOp | `(scale x y z geometry)` | freecad, mesh/native | Scales geometry by XYZ factors. | `(scale 1 1 0.5 body)` |
| `schwarz-d` | wallPatternMode | `schwarz-d` | mesh/native | Triply periodic Schwarz D implicit field. | `(wall-pattern (:mode schwarz-d :depth 0.6 :uFreq 5 :vFreq 5 :seed 7) target)` |
| `schwarz-p` | wallPatternMode | `schwarz-p` | mesh/native | Triply periodic Schwarz P implicit field. | `(wall-pattern (:mode schwarz-p :depth 0.6 :uFreq 5 :vFreq 5 :seed 7) target)` |
| `shape` | cadOp | `(shape geometry)` | freecad, mesh/native | Marks or wraps a geometry expression in build contexts. | `(shape body)` |
| `shell` | cadOp | `(shell thickness [:faces selector] solid)` | freecad, mesh/native | Hollows or thickens a solid by wall thickness. Exact backends also accept \`:faces\` with \`target-id:<id>\` or \`target-ids:<id>\|<id>\` to choose shell opening faces. | `(shell 2 :faces "target-id:body:face:0-0-20:1256.637" (cylinder 20 80))` |
| `sin` | numericHelper | `(sin radians)` | freecad, mesh/native | Trigonometric helper using radians. | `(sin (deg->rad 45))` |
| `slot-arc` | cadOp | `(slot-arc radius start end width [:plane xy\|yz\|xz])` | freecad, mesh/native | Curved (annular) obround: a circular-arc centerline of given radius from \`start\` to \`end\` degrees, thickened by width, on XY (default), YZ, or XZ. | `(slot-arc 20 0 90 10)` |
| `slot-center-point` | cadOp | `(slot-center-point cx cy px py width)` | freecad, mesh/native | Obround 2D profile from a center point to an end point, with width. | `(slot-center-point 0 0 20 0 10)` |
| `slot-center-to-center` | cadOp | `(slot-center-to-center separation width)` | freecad, mesh/native | Obround 2D profile specified by the distance between the two end-arc centers. | `(slot-center-to-center 30 10)` |
| `slot-overall` | cadOp | `(slot-overall length width [:plane xy\|yz\|xz])` | freecad, mesh/native | Creates an obround (stadium) 2D profile of given overall length and width on XY (default), YZ, or XZ. | `(slot-overall 40 10 :plane yz)` |
| `smoothstep` | numericHelper | `(smoothstep edge0 edge1 x)` | freecad, mesh/native | Smooth Hermite interpolation useful for soft transitions. | `(smoothstep 0 1 t)` |
| `sphere` | cadOp | `(sphere radius)` | freecad, mesh/native | Creates a sphere. | `(sphere 12)` |
| `spiral` | wallPatternMode | `spiral` | mesh/native | Spiral rib pattern across shell parameters. | `(wall-pattern (:mode spiral :depth 0.6 :uFreq 5 :vFreq 5 :seed 7) target)` |
| `square` | numericHelper | `(square value)` | freecad, mesh/native | Raises a number to a small fixed power. | `(square radius)` |
| `start` | coreConstant | `start` | freecad, mesh/native | Symbolic endpoint accepted by path-frame \`:at\`. | `(path-frame rail :at start :up '(0 0 1))` |
| `superellipse-point` | pointListHelper | `(superellipse-point angle rx ry exponent)` | freecad, mesh/native | Samples one point from a superellipse. | `(superellipse-point (deg->rad 45) 30 20 4)` |
| `surface-trim` | cadOp | `(surface-trim ...)` | mesh/native | Supported \`.ecky\` surface entry. Read backend guide and validation errors for exact constraints. | `(surface-trim ...)` |
| `svg` | cadOp | `(svg path-or-data)` | freecad, mesh/native | Imports SVG profile/path data where backend lowering supports it. | `(svg iconData)` |
| `sweep` | cadOp | `(sweep profile path)` | freecad, mesh/native | Sweeps a profile along a path. | `(sweep (circle 2) rail)` |
| `tag-edge` | modelClause | `(tag-edge id :edge or :edges selector target)` | freecad, mesh/native | Names a stable edge selection for downstream operations and analysis. | `(tag-edge rim :edges "top" body)` |
| `tag-edges` | modelClause | `(tag-edges id :edge or :edges selector target)` | freecad, mesh/native | Names a stable edge selection for downstream operations and analysis. | `(tag-edges rim :edges "top" body)` |
| `tag-face` | modelClause | `(tag-face id :face or :faces selector target)` | freecad, mesh/native | Names a stable face selection for downstream operations and analysis. | `(tag-face mounting :faces "bottom" body)` |
| `tag-vertex` | modelClause | `(tag-vertex id :vertex selector target)` | freecad, mesh/native | Names a stable vertex selection for downstream operations and analysis. | `(tag-vertex datum :vertex "top" body)` |
| `tan` | numericHelper | `(tan radians)` | freecad, mesh/native | Trigonometric helper using radians. | `(tan (deg->rad 45))` |
| `taper` | cadOp | `(taper height scale sketch) or (taper height scale-x scale-y sketch)` | freecad, mesh/native | Extrudes a sketch while scaling the top section. | `(taper 30 0.7 0.7 (circle 12))` |
| `tapped-hole` | cadOp | `(tapped-hole :iso "M8" :length len [:radius r] [:pitch p] [:depth d] [:base-width w] [:crest-width w] [:lefthand #t])` | freecad, mesh/native | A tapped (internal female) thread cut as a positive cavity: a named-radius bore cylinder at the ISO minor diameter unioned with a helical relief ridge whose crest reaches the major diameter. \`:iso "M8"\` decodes a metric designation; an equal-nominal \`thread\` mates with it. | `(tapped-hole :iso "M8" :length 14)` |
| `tau` | numericConstant | `tau` | freecad, mesh/native | Built-in circle constant. | `(* radius tau)` |
| `text` | cadOp | `(text value size [:font selector])` | freecad, mesh/native | Creates a text profile. \`:font\` selects the face for this call before downstream extrusion. | `(extrude (text "A" 12 :font "Arial") 2)` |
| `thread` | cadOp | `(thread :radius r :pitch p :length len :depth d [:base-width w] [:crest-width w] [:female #t] [:clearance c] [:lefthand #t] [:iso "M4"])` | freecad, mesh/native | Parametric helical thread: a core cylinder plus a \`helical-ridge\` (male), or a ridge cutter (\`:female\`). \`:iso "M4"\` decodes a metric designation into pitch/radius. | `(thread :radius 8 :pitch 2 :length 16 :depth 1)` |
| `torus` | cadOp | `(torus major minor)` | freecad, mesh/native | Creates a ring torus: tube of radius \`minor\` swept at distance \`major\` from the Z axis. | `(torus 20 5)` |
| `translate` | cadOp | `(translate x y z geometry)` | freecad, mesh/native | Moves geometry by XYZ offset. | `(translate 10 0 0 body)` |
| `trapezoid` | cadOp | `(trapezoid bottom top height :skew s)` | freecad, mesh/native | Creates a trapezoid 2D profile (parallel bottom/top widths, given height, optional skew). | `(trapezoid 20 10 8 :skew 3)` |
| `true` | coreConstant | `true` | freecad, mesh/native | Boolean constant equivalent to \`#t\` or \`#f\`. | `(if true body fallback)` |
| `twist` | cadOp | `(twist height angle sketch)` | freecad, mesh/native | Extrudes a sketch while rotating sections along height. | `(twist 40 90 profile)` |
| `union` | cadOp | `(union shape...)` | freecad, mesh/native | Boolean union/fuse of solids or coplanar 2D sketches. | `(union a b c)` |
| `vec2` | pointListHelper | `(vec2 x y)` | freecad, mesh/native | Constructs a two-coordinate point list. | `(vec2 10 20)` |
| `vec3` | pointListHelper | `(vec3 x y z)` | freecad, mesh/native | Constructs a three-coordinate point list. | `(vec3 10 20 30)` |
| `verify` | modelClause | `(verify (tag id) [(intent text)] [(severity error\|warning)] [(when bool-expr) \| :when bool-expr] (metric id metric-expr) (expect id predicate))` | freecad, mesh/native | Declares one conditional runtime check with intent, severity, optional \`(when ...)\` / \`:when\` boolean gate, and typed evidence. | `(verify (tag mesh-clean) (when (not assembly-preview)) (metric bad-edges (stl non-manifold-edge-count)) (expect bad-edges (= 0)))` |
| `view` | modelClause | `(view id (offset-part part dx dy dz)...) ` | freecad, mesh/native | Declares a preview-only exploded or print-layout view without changing export geometry. | `(view print-layout (offset-part lid 90 0 0) (offset-part body 0 0 0))` |
| `voronoi-cell` | cadOp | `(voronoi-cell sites index width height inset)` | mesh/native | Creates one exact bounded Voronoi polygon, uniformly inset and expressed relative to its selected site. | `(voronoi-cell (voronoi-cells 3 3 12 12 1.5 23) 4 40 40 1.2)` |
| `voronoi-cells` | pointListHelper | `(voronoi-cells rows cols dx dy amount seed)` | freecad, mesh/native | Builds jittered grid points suitable as Voronoi-ish perforation centers. | `(voronoi-cells 4 6 14 12 2 seed)` |
| `voronoi2` | numericHelper | `(voronoi2 x y seed)` | freecad, mesh/native | Deterministic cellular field: high near cell centers, lower near cell borders. | `(voronoi2 (* x 0.15) (* y 0.15) seed)` |
| `wall-pattern` | cadOp | `(wall-pattern (:mode mode :depth n :uFreq n :vFreq n :seed n) shell-target)` | mesh/native | Applies mesh/eckyRust procedural displacement/perforation-style wall patterns to supported shell surface targets. | `(wall-pattern (:mode gyroid :depth 0.6 :uFreq 4 :vFreq 5) (shell 2 (cylinder 20 80)))` |
| `wave-loop` | pointListHelper | `(wave-loop count radius amplitude frequency phase)` | freecad, mesh/native | Builds a circular wave profile. | `(wave-loop 48 20 3 5 0)` |
| `wedge` | cadOp | `(wedge dx dy dz xmin zmin xmax zmax :align '(x y z))` | freecad, mesh/native | Creates a wedge/ramp solid: a dx×dy×dz box whose top face is shrunk to the xmin..xmax / zmin..zmax window. | `(wedge 20 10 20 5 5 15 15)` |
| `xor` | cadOp | `(xor shape...)` | freecad, mesh/native | Boolean exclusive-or for solids or coplanar 2D sketches where supported. | `(xor a b)` |
| `xy` | coreConstant | `xy` | freecad, mesh/native | Symbolic principal plane value. | `(list xy)` |
| `xz` | coreConstant | `xz` | freecad, mesh/native | Symbolic principal plane value. | `(list xz)` |
| `yz` | coreConstant | `yz` | freecad, mesh/native | Symbolic principal plane value. | `(list yz)` |
| `zero?` | booleanHelper | `(zero? number)` | freecad, mesh/native | Boolean predicate or comparator for conditionals and filtering. | `(zero? 2)` |
| `zip` | expressionForm | `(zip list-a list-b)` | freecad, mesh/native | Pairs items from two lists by index. | `(map (lambda ((x y)) (list x y)) (zip xs ys))` |
<!-- ECKY_GENERATED_SURFACE_REFERENCE_END -->

<!-- ECKY_AGENT_REFERENCE_START -->
# Ecky language reference

Current fileExtension: `.ecky`.
Current sourceLanguage: `ecky`.

Return one complete `(model ...)` program. Use millimetres for length and degrees for angles. Suffixed literals convert into those base units; they do not provide dimensional type checking.

## Program structure

- Put reusable pure `(define ...)` helpers and `define-component` declarations before `(model ...)`.
- Direct `model` clauses are `params`, `verify`, `part`, `feature`, `meta`,
  `tag-vertex`, `tag-face`, `tag-edge`, `tag-edges`, `view`, and `analysis`.
- `meta` stores literal model metadata; it creates no geometry. Use
  `(meta :title "Name")` for the exported document label and
  `(meta units strict)` for dimensional checking. Values must be string,
  symbol, number, or boolean literals; duplicate keys reject.
- `component_get` is vendor mode: paste its closed `define-component` source;
  it creates no package dependency.
- `(import-component "package.id" :version "1.2.0" :component "component-id"
  :as alias)` is live mode. Use literal exact coordinates and the committed
  exact dependency lock; never use ranges, `latest`, or implicit upgrades.
- Never put `define` inside `model`. Use `let*` inside a part when later values depend on earlier values or parameters.
- Give every part a stable key. Use `build`, named `shape` stages, and one `result` when a part needs intermediate geometry.
- Keep `ui_spec`, `initial_params`, and source parameter keys aligned. Use `number`, `select`, `toggle`, or `image`; never invent parameter forms.

```scheme
(model
  (params
    (number width 60 :label "Width" :min 20 :max 120 :step 1)
    (number thickness 4 :label "Thickness" :min 1 :max 12 :step 0.5))
  (part plate
    (let* ((hole-r 3))
      (build
        (shape blank (extrude (rounded-rect width 36 4) thickness))
        (shape bore (translate 0 0 -0.5 (cylinder hole-r (+ thickness 1))))
        (result (difference blank bore))))))
```

## Parameters and derived values

- Parameter declarations accept `:label`; numbers also accept `:min`, `:max`,
  `:step`, and `:unit`; selects accept `:options`; every control accepts
  `:frozen`. Suffixed numeric defaults infer their unit.
- Put cross-parameter bounds in `:relations`, for example
  `(params ... :relations ((< (+ lip-overlap clearance) 6.5)))`. Supported
  relation operators are `<`, `<=`, `>`, and `>=`, and operands accept
  parameter keys, numbers, and arithmetic expressions (`+`, `-`, `*`, `/`,
  `min`, `max`, `abs`, `sqrt`).
- Editing a parameter's default in `(params ...)` adopts the new default in
  active thread parameters on the next sync/render, while untouched parameters
  preserve their active overrides within declared bounds. Use
  `params_preview_render` to test temporary overrides without changing source
  defaults.
- One parameter key means one physical concept. Remove unused controls and old
  version suffixes; do not retain dead compatibility parameters.
- Use model-level `let*` for shared derived dimensions, part-local `let*` for
  part-only math, and a top-level pure `define` for reusable functions. Never
  repeat fit math across parts.
- For local spacing edits, preserve existing topology and design intent. Move
  named spacing controls; do not fill loops or replace bent round profiles
  with solid teeth as a workaround.

## Components

`define-component` is a closed reusable source declaration. Its signature owns
defaults and labels. Instantiate it with keyword arguments. Model parameters are
not implicit globals: pass them explicitly. A component may contain optional
`verify` clauses before its single geometry body; their tags are namespaced per
instantiating part.

```scheme
(define-component vent
  ((number radius 4mm :label "Vent radius")
   (number depth 3mm :label "Cut depth"))
  (cylinder radius depth))

(model
  (part cutter (vent :radius 5mm :depth 4mm)))
```

Mounted components stay local. Named source/target ports move unchanged geometry.

```scheme
(define-component dryer-latch ((number clearance 0.3))
  (ports (port mount :type "dryer.latch.mount.v1"
    :params ((clearance clearance)) :frame
    (frame :origin '(0 0 0) :x-axis '(1 0 0) :z-axis '(0 0 1))))
  (box 20 4 2))
(model
  (part enclosure
    (ports
      (port front :type "dryer.latch.mount.v1" :frame
        (frame :origin '(0 -25 15) :x-axis '(1 0 0) :z-axis '(0 -1 0)))
      (port side-left :type "dryer.latch.mount.v1" :frame
        (frame :origin '(50 0 15) :x-axis '(0 1 0) :z-axis '(1 0 0)))
      (port side-right :type "dryer.latch.mount.v1" :frame
        (frame :origin '(-50 0 15) :x-axis '(0 -1 0) :z-axis '(-1 0 0))))
    (box 100 50 30))
  (part front-latch (place-component (dryer-latch) :from mount
    :to (port-ref enclosure front) :normal opposed))
  (part side-latch (place-component (dryer-latch) :from mount
    :to (port-ref enclosure side-left) :normal opposed))
  (part mirrored-side-latch (place-component (dryer-latch) :from mount
    :to (port-ref enclosure side-right) :normal opposed :mirror x)))
```

`frame` derives `yAxis = zAxis × xAxis`; axes must be finite and orthogonal.
Normal mode is mandatory. Optional `:roll`, target-local `:offset`, and local
`:mirror x|y|none` compose before placement. Name fit offsets in port `:params`.
Inspect `shapeGraph.instances[].placement` for solved frames and mate inputs;
never infer component orientation from preview triangles.

Use `component_get` output as copied source: paste its complete
`define-component`; no dependency remains. Use
`(import-component "package.id" :version "1.2.0" :component "component-id" :as alias)`
for a live package dependency. Versions must be exact and lock-backed; never use
ranges or `latest`.

## Semantic features, topology tags, and preview views

- `feature` renders like `part` but adds a semantic `:role` and optional primary
  `:params`. Compiler-inferred dependencies remain authoritative.
- Top-level `tag-face`/`tag-edges` declarations name interaction-critical
  topology for later operations and analysis. Prefer semantic selectors, stable
  target ids, or `:created-by` scoping over raw indices.
- `view` changes preview placement only. Each
  `(offset-part part-id dx dy dz)` references a stable part id; export geometry
  remains unchanged.

## Geometry rules

- Round primitives accept dimensions only: `(cylinder radius height)`, `(cone bottom-radius top-radius height)`, `(circle radius)`, and `(ring outer-radius inner-radius)`. For hexagonal or other polygonal geometry use `regular-polygon` plus `extrude`; segment counts are not accepted by round primitives.
- Start with primitives or closed 2D profiles. Use `extrude`, `revolve`, `sweep`, or `loft` to create solids.
- `rounded-rect` accepts per-corner `:radii '(r-bl r-br r-tr r-tl)` and `rounded-polygon` accepts per-vertex `:radii '(r0 r1 ...)` (`0` = sharp corner) instead of unioning multiple profiles.
- Use `(empty)` as the neutral geometry branch in `(if cond feature (empty))` inside `union`, `difference` cutters, `compound`, transforms, and `extrude`.
- Coplanar 2D sketches support `union`, `difference`, `intersection`, and `xor` before extrusion (do not mix `Sketch` and `Solid` in one boolean). 2D sketch primitives (`circle`, `ellipse`, `rectangle`, `rounded-rect`, `rounded-polygon`, `polygon`, `slot-overall`, `slot-arc`, `profile`) and `extrude` accept `:plane xy|yz|xz`; `extrude` automatically extrudes along the plane normal (`+Z` on `xy`, `+X` on `yz`, `-Y` on `xz`).
- `(hole :type solid|sketch|path|shape :goal "...")` is a typed planning
  placeholder. It deliberately fails lowering; never ship it as finished geometry.
- Boolean cutters must cross the target completely. Overshoot instead of leaving coincident faces.
- Author repeated shelves, ribs, holes, doors, or clips with `repeat`, `(for-union (index count) body)` / `(for-compound (index count) body)`, array forms, or component instances. Do not copy shape blocks. (For arbitrary lists, use `(apply union (map (lambda (x) ...) items))`.)
- Name every fit-critical dimension or relation: wall thickness, clearance, bore radius, pitch, seat height, and mating axis. Do not hide physical fit in anonymous offsets.
- Prefer selectors based on physical meaning or stable tags. Boolean operations rebuild topology, so raw face or edge indices are not stable design intent.
- Backend support is authoritative. If a diagnostic rejects an operation on the active backend, change the operation or backend; do not retry unchanged source.
- `clip-box` requires all three bounds (`:x`, `:y`, and `:z`). Missing bounds are malformed input, not proof of an unsupported operation. For `clip-plane`, use `:keep "positive"` or `:keep "negative"` so selector text cannot become an unresolved local.
- Native Bézier lowering uses a fixed 16 samples per cubic. This is an approximation, even when the result exports to STEP.
- `geometryBackend=mesh` is a legacy native-hybrid label, not proof of mesh execution. Inspect artifact truth (`analyticBrep` or faceted mesh) before describing representation.
- STEP-backed live components require locked analytic provenance and native
  Direct OCCT import. Never route them through FreeCAD, STL, `solidify`, hidden
  repair, or implicit fusion.

## Verification

Write top-level `verify` clauses from measurable requirements. Keep them during repair.

```scheme
(model
  (verify
    (tag mesh-clean)
    (metric bad-edges (stl non-manifold-edge-count))
    (expect bad-edges (= 0)))
  (verify
    (tag preview-exists)
    (metric preview (manifest has-model-stl))
    (expect preview (= true)))
  (verify
    (tag body-grounded)
    (intent "Printed body needs broad bed contact")
    (severity warning)
    (when (not assembly-preview))
    (metric contact (stl bed-contact-area-ratio body))
    (expect contact (>= 0.75)))
  (part body (box 30 20 10)))
```

Use `manifest` metrics for artifact and part claims, `stl` metrics for mesh structure, `clearance` for physical gaps, `selector` for measured placement, and `relation` for comparisons between named targets. `error` is default and blocks. `warning` failures remain amber/non-blocking. Both `(when bool-expr)` and `:when bool-expr` are supported (`not`, `and`, `or`, boolean params); false conditions return explicit skipped evidence. Zero non-manifold edges and one connected component establish topology only; they do not prove cross-section, shape intent, or support-free printing. A failing clause means repair geometry or parameters; never weaken the requirement to manufacture green output.

Use `bed-contact-area-ratio`, `bed-contact-x-span-ratio`, and
`bed-contact-y-span-ratio` for print-bed grounding. Optional part id scopes the
metric to one part STL; omit it for the combined model STL.

For a separated print layout, set the model's `assembly-preview` control false.
Disconnected parts are then expected layout evidence. Non-manifold edges, invalid
solids, and authored verification failures remain blocking errors in every mode.

## Engineering analysis

`analysis` stores an authored engineering contract. Supported nested clauses are
`linear-static`, `question`, `acceptance-criterion`, `idealization`, `evidence`,
`input-evidence`, `assumption`, `validation-evidence`, `material`, `volume-mesh`,
`refine`, `passive-solid`, `passive-void`, `fixed`, `prescribed-displacement`,
`surface-force`, `traction`, `pressure`, and `solve`. Loads and constraints should
reference topology tags. Analysis results are evidence, not automatic acceptance
of geometry or printability.

## Mesh and image geometry

- Use `mesh` and `polyhedron` with bounded vertex and triangle lists. Prefer formula-generated lists over copied face blocks.
- `mesh` may be open. `polyhedron` must be one closed, orientable, nonzero-volume component. Check boundary edges, non-manifold edges, connected components, and volume before solid or printability claims.
- Use raster `extrude` for thresholded/traced artwork; use `protrude` for continuous luminance relief. One physical dimension preserves source aspect ratio. Two dimensions contain and center by default; use `:fit stretch` only for intentional non-uniform scaling. Alpha is coverage and transparent pixels remain empty. Add any physical backing as an explicit solid. Missing image selection is pending input, not substitute geometry.
- Front, Top, and Side raster references require physical calibration, contour review, editable sketch primitives, and normal exact-candidate validation. Raster extraction alone is not accepted CAD.
- A single perspective image provides inferred geometry only. Never call it an exact reconstruction, measured model, or accepted CAD without independent dimensions and validation.
- Pure mesh output supports mesh exports such as STL. STEP produced after solidifying a closed mesh is faceted poly-BRep, not analytic source CAD. Read artifact provenance before making export or exactness claims.

## Operating contract

Output source and required response fields only. Preserve authored parameters. Inspect matching version, artifact, and viewport evidence before claiming visual or mechanical intent; unmeasured explanations remain hypotheses. Never replace compiler errors with Python, STL, or hardcoded controls. Do not claim compilation, rendering, verification, STEP availability, or printability before runtime evidence exists. When the compiler returns a diagnostic, fix the named cause and emit a complete corrected program.
<!-- ECKY_AGENT_REFERENCE_END -->
