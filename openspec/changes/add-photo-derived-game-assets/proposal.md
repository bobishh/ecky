## Why

Someone with four photos of an object should be able to make a textured game prop or an animated puppet from the Capture workspace. Today the local Object Capture workflow needs at least 20 accepted frames, and Puppet reads STL or OBJ. Meta Muse Code can produce a textured GLB from a prepared reference. Its output has approximate proportions and no rig. Ecky needs to carry those distinctions through preview, editing and export.

## What Changes

- Offer **Generate game mesh with Muse** alongside local photogrammetry in External Shapes → Capture. The user selects views, sees what will go to Meta and starts generation explicitly.
- Preview the prepared reference and the actual mesh. Export the validated original GLB or use one generated object per rigid puppet part.
- For editable geometry, use the photos as reference for a supported parametric `.ecky` model. Rebuild the selected source revision and parameter values before exporting its mesh.
- Add a second delivery milestone for a continuous humanoid mesh. Fit an editable skeleton, bind the surface, preview a motion and export a skinned GLB. The static mesh remains usable on its own.

## Capabilities

### New Capabilities

- `photo-game-mesh` covers photo selection, Muse generation, recovery, provenance and textured GLB export.
- `game-asset-authoring` covers rigid puppet assembly, source-based parametric geometry and humanoid skinning.

### Modified Capabilities

None. Local photogrammetry and Guided CAD keep their existing evidence and calibration contracts.

## Impact

Rust Capture owns input selection, run identity, provider execution and validated artifacts. Puppet owns joints, assembly and rig export. The existing model-version and native-render services own parametric source and geometry. Svelte projects these results in External Shapes. Muse Code requires a local signed-in CLI and subscription allowance. Only the humanoid milestone introduces a rigging tool dependency.

See the [integration design](design.md), [photo mesh requirements](specs/photo-game-mesh/spec.md), [authoring requirements](specs/game-asset-authoring/spec.md) and [implementation tasks](tasks.md).
