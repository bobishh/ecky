## Decisions

### 1. Explicit handle-to-parameter contract owned by Rust

Rust compiles `.ecky` to `CoreProgram` and knows both exact AST argument positions and per-part bounding boxes (`part_bounds`). Each emitted `ParameterDragHandle` carries:
- `handleId`, `partId`, `parameterKey`, `label`
- `origin: [f64; 3]` (model-space mm anchor on the part's surface along the dimension axis)
- `axis: [f64; 3]` (unit vector in model coordinates)
- `valuePerMm: f64` (converts mm dragged along `axis` into parameter delta, accounting for centered vs corner-anchored geometry and simple linear multipliers `k * param`)
- `min`, `max`, `step` from the authored `(params ...)` declaration

Handles are emitted ONLY when an argument resolves cleanly to a single authored numeric parameter (direct reference or linear expression `a * param + b`). Ambiguous multi-parameter expressions emit no handle rather than guessing.

### 2. Core IR extraction rules

- `box(w, d, h)`: X (`w`), Y (`d`), Z (`h`) axes anchored at `+X`, `+Y`, `+Z` faces of the part bounds. Centered axes use `valuePerMm = 2.0`; single-sided axes use `1.0`.
- `sphere(r)`: radial `+X` axis anchored at `+X` surface, `valuePerMm = 1.0`.
- `cylinder(r, h)`: radial `+X` (`r`, `valuePerMm = 1.0`) and `+Z` (`h`, `valuePerMm = 1.0`).
- `cone(r1, r2, h)`: radial `+X` at bottom (`r1`) and top (`r2`), `+Z` (`h`).
- `extrude(..., h)`: `+Z` axis (`valuePerMm = 2.0` if `:symmetric`, else `1.0`).
- `translate(dx, dy, dz, ...)`: X/Y/Z axes at part faces (`valuePerMm = 1.0`).

At most one handle is emitted per `(partId, parameterKey)` to prevent stacked duplicate knobs.

### 3. Viewer interaction & unified draft

- Handles render in Three.js (`Viewer.svelte`) when `viewerMode === 'select'` for the active `selectedPartId` (or the only part in single-part models).
- Pointer down on a handle locks `OrbitControls`, records `startValue` and initial ray-to-axis parameter `startT`, and updates the shared `parameterDraft` on pointer move using closest-point ray-to-line projection, `valuePerMm`, `step` snapping, and `[min, max]` clamping.
- The knob translates visually with the live delta and displays a crisp readout badge (`label: value mm`).
- Ghost preview updates mid-drag via the leading-window latest-wins scheduler.
- Releasing the pointer keeps the edit in the unified draft (user can drag another handle, Cancel, or Apply). Pressing Escape during drag aborts the drag and restores `startValue`.
- `renderModelForCapture` hides drag handles so canonical screenshots stay clean.
