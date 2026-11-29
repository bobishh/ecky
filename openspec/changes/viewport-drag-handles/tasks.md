## 1. Contract & Rust Handle Extraction

- [ ] 1.1 Add `ParameterDragHandle` and optional `drag_handles` field to `ModelManifest` and regenerate TypeScript contracts.
- [ ] 1.2 Extract deterministic drag handles from `CoreProgram` + `part_bounds` in `direct_occt_runtime.rs` (covering `box`, `sphere`, `cylinder`, `cone`, `extrude`, `translate` and linear parameter expressions) on both Display and Production tiers.
- [ ] 1.3 Add Rust unit and integration tests on the two-bulb-and-stand and box fixtures proving exact `parameterKey`, `axis`, `origin`, and `valuePerMm`.

## 2. Viewport 3D Drag Handles & Unified Draft

- [ ] 2.1 Add pure ray-to-axis drag math + snapping/clamping helper (`src/lib/viewerDragHandles.ts`) with unit tests.
- [ ] 2.2 Render interactive 3D drag handles in `Viewer.svelte` (`viewerMode === 'select'`), lock orbit during drag, display live readout badge, support Escape cancel, and exclude handles from canonical screenshots.
- [ ] 2.3 Wire handle drags in `App.svelte` directly to `parameterDraft.patchDraft(...)` so drags trigger live ghost preview and stay synced with Parameters panel and viewport Apply/Cancel.

## 3. Verification

- [ ] 3.1 Verify OpenSpec strict validation, Rust tests, frontend unit/component tests, and E2E regression fix.
- [ ] 3.2 Build local desktop release (`rust-release`) for interactive verification.
