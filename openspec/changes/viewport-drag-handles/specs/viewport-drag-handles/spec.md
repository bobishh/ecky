## ADDED Requirements

### Requirement: Deterministic handle-to-parameter extraction

Rust SHALL derive `ParameterDragHandle` records on `ModelManifest` from compiled Core IR primitives/transforms and per-part bounds for both display-tier and production-tier native renders. Each handle SHALL bind to exactly one authored numeric parameter with explicit model-space `origin`, unit `axis`, `valuePerMm`, and optional `min`, `max`, and `step` limits. Ambiguous multi-parameter expressions SHALL NOT synthesize guessed drag handles.

#### Scenario: Two-bulb-and-stand model exposes radial handles on bulbs and no handle on fixed stand

- **GIVEN** the two-bulb-and-stand model where `left` and `right` call `(bulb :size radius)` and `stand` is a fixed `(box 2 2 2)`
- **WHEN** the model is rendered on display or production tier
- **THEN** `modelManifest.dragHandles` includes radial handles bound to `radius` on `left` and `right` anchored at each bulb's own surface bounds
- **AND** `stand` emits no drag handle

#### Scenario: Box dimensions map to orthogonal X, Y, Z axes

- **GIVEN** a part defined by `(box width depth height)` where `width`, `depth`, and `height` are authored numeric parameters
- **WHEN** the model manifest is built
- **THEN** `dragHandles` exposes distinct orthogonal handles along `+X`, `+Y`, and `+Z` bound to `width`, `depth`, and `height` respectively

### Requirement: Direct 3D viewport dragging edits the unified parameter draft

When the viewport is in selection mode (`viewerMode === 'select'`), the viewer SHALL render 3D drag handles for the selected part and allow dragging along each handle's axis to update the shared version draft and ghost preview live. Drag handles SHALL be excluded from canonical viewport screenshots.

#### Scenario: Drag a handle with Parameters closed, preview live, then Cancel or Apply

- **GIVEN** a rendered multi-part model in selection mode with the Parameters window closed and a part with a bound drag handle selected
- **WHEN** the user drags the 3D handle along its axis
- **THEN** orbit rotation is locked while dragging and pointer movement projects onto the handle's 3D axis scaled by `valuePerMm`, snapped to `step`, and clamped to `[min, max]`
- **AND** the shared `parameterDraft` updates live and triggers the coarse ghost preview without marking the working copy dirty
- **AND** releasing the pointer leaves the draft active with viewport `APPLY` and `CANCEL` controls
- **AND** pressing Escape mid-drag cancels the active drag and restores the pre-drag value

#### Scenario: Drag handle does not appear in canonical screenshots

- **GIVEN** a selected part with visible 3D drag handles
- **WHEN** a canonical viewport screenshot is captured
- **THEN** the 3D drag handle meshes are hidden during capture and restored afterward
