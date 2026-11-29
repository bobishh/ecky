## Why

Editing dimensions in the workbench currently requires either opening the Parameters panel or typing into numeric overlay inputs. Direct 3D viewport drag handles let users grab a geometric dimension on a selected part, drag it along its real CAD axis, watch the coarse ghost preview update live, and commit or cancel through the same unified version draft.

## What Changes

- Define an explicit Rust-extracted `ParameterDragHandle` contract on `ModelManifest` mapping each 3D viewport handle to one authored numeric parameter (`parameterKey`), model-space `origin`, unit drag `axis`, `valuePerMm` sensitivity, and `min`/`max`/`step` bounds.
- Extract unambiguous drag handles from Core IR primitives and transforms (`box`, `sphere`, `cylinder`, `cone`, `extrude`, `translate`) combined with per-part display/production bounds.
- Render interactive 3D drag handles in `Viewer.svelte` when `viewerMode === 'select'`, locking orbit while dragging, projecting pointer rays onto the handle's 3D axis, updating the shared `parameterDraft` store + ghost preview live, and supporting Escape cancel and Apply/Cancel commit.
- Exclude 3D drag handles from canonical viewport screenshots.

## Capabilities

- `viewport-drag-handles` defines deterministic handle-to-parameter extraction and interactive 3D viewport dragging tied to the unified parameter draft and ghost preview.

## Impact

- `src-tauri/src/contracts/manifest.rs` and `src-tauri/src/ecky_cad_host/direct_occt_runtime.rs`: expose `drag_handles` on `ModelManifest` for both Display and Production renders.
- `src/lib/viewerDragHandles.ts` and `src/lib/Viewer.svelte`: pure ray-to-axis drag math plus Three.js handle rendering, pointer capture, and live numeric readout.
- `src/App.svelte`: route drag handle updates into `parameterDraft.patchDraft(...)` so viewport drag, overlay inputs, and Parameters panel share one draft.
