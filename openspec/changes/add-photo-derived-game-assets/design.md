## Context

Three different operations can start with photos of the same object. Apple Object Capture matches landmarks across overlapping views. Muse Image uses selected views to prepare one image, then Muse AssetGen infers the surface from that image. A parametric CAD author assigns dimensions and relationships to features. A good-looking Muse asset can have an invented back surface or the wrong dimensions. Keep the method and scale visible when reusing a result. [Apple capture guidance](https://developer.apple.com/documentation/realitykit/capturing-photographs-for-realitykit-object-capture/) · [Meta asset generation](https://dev.meta.ai/docs/muse-code/asset-generation)

| Existing path | Reusable contract | Gap |
| --- | --- | --- |
| [Capture server](../../../src-tauri/src/capture_server.rs) and [run record](../../../src-tauri/src/contracts/capture.rs) | Session identity, frame digest, local files and target project | Upload overlap and 20-frame reconstruction gates serve local scanning. The current preview describes an STL in mm. |
| [Puppet command](../../../src-tauri/src/commands/puppet.rs) and [document/exporter](../../../src-tauri/src/puppet.rs) | Original textured Object Capture OBJ, immutable part assets, hierarchy, pivots, animation and portable archive | The STL/OBJ importer and diffuse material representation cannot round-trip arbitrary GLB materials or skinned vertices. |
| [Capture Apply](../../../src-tauri/src/services/capture_preview_apply.rs) and [Guided CAD](../../../src-tauri/src/commands/capture.rs) | Apply wraps the selected STL in a scale parameter. Guided CAD checks the guide revision and target source digest before reconstruction. | Wrapping a mesh exposes scale only. Editable feature dimensions require actual modeled geometry. |
| [Parametric tractor](../../../docs/books/ecky-ir/examples/worm-farm/04-tractor.ecky) | Named parts, shared dimensions and repeated wheels already compile from source | A game export must identify which source revision, parameters and part placement produced it. |

### What the game demonstrates

The four-photo game asset contained one static mesh, 32,031 vertices, 46,290 triangles and two embedded PNGs. Its material used a base-color texture and a normal map. The separately rigged asset retained those geometry counts and added 28 joints and six clips. The game-specific Blender script reused the fitted mesh and weights, adjusted bone directions and scale, and baked riding, mounting and dismounting actions into a new GLB. The game constructed the mount from scaled Bevy primitives at runtime. The reusable patterns are a rig bound to a known mesh and geometry rebuilt from source parameters. Muse supplies neither editable dimensions nor a skeleton.

## Decisions

### 1. Keep remote generation an explicit Capture action

Take selected files directly from disk or select accepted frames from the existing run. For four sparse views, the file picker must work even when the local scanner rejects the overlap between front and back. Guide the photographer to show one object in consistent light, including front, back and both sides. For a character, frame the feet and separate the arms from the torso when possible. Distinct views improve the reference but do not establish occluded shape or scale. Decode HEIC on supported hosts and produce oriented image derivatives suitable for Muse. Preserve originals, omit location metadata from transmitted derivatives and report per-file decode errors.

Rust freezes the selected source and derivative digests, order, target run and requested variant. The UI shows the selected thumbnails, destination and subscription usage before dispatch. Upload only those derivatives. Opening Capture, taking a photo, cancelling the selection or failing local reconstruction must never initiate a provider request.

### 2. Use the supported Muse Code surface

Repo City starts `muse acp` for agent dialogue. The four-photo experiment established a different boundary for assets. All four images conditioned `image_generation`, then `asset_generation` used the original tool-created reference in the **same run**. A local subscription-backed CLI produced a static GLB, companion textures and a thumbnail. Meta documents no public 3D REST endpoint. [Meta CLI contract](https://dev.meta.ai/docs/muse-code/asset-generation)

Start with a Rust adapter around `muse exec --json` with a dedicated workspace and repeated `--image` arguments. Pass argv directly. Limit the workspace to selected derivatives and run outputs, and keep agent shell access disabled. Do not attach Ecky project source, the full capture directory or an MCP server. Use tool results and verified files for completion. Agent prose, a PNG preview or a successful CLI exit cannot establish that a mesh exists. An early integration check must confirm that the installed CLI exposes enough evidence to relate the selected inputs, tool calls and returned files. Repo City's ACP dialogue alone does not establish that contract.

Store attempt ID, source run and selection, CLI/actual variant, reference digest, provider job ID when available, output digest and result status. Bind an output to its original attempt even if the user switches projects. On retry, check or download an accepted job by ID. If submission may have succeeded but the ID was lost, show the uncertain state and require an explicit new generation before consuming more allowance. On cancellation, stop local work and ignore late success for the active selection. Remote cancellation depends on provider support. A new generation after restart prepares a fresh eligible reference in its own run.

### 3. Preserve the textured asset at the boundary

Keep the prepared PNG, original provider package and accepted GLB under separate identities. Show the reference as a 2D image and load the GLB into an orbitable viewer. Check the binary container, mesh buffers, indices, finite transforms and texture references before publication. For the standalone export accept a self-contained GLB and copy the validated bytes. If a package needs sidecars, resolve only files inside that package and embed supported resources or report the unsupported resource. Keep the last good result on failure. The standalone path preserves the original materials and textures. Use the existing millimetre-based puppet transforms only when an asset enters the Puppet document. glTF uses metres and Y-up. A provider's normalized size remains approximate until the user supplies an independent dimension. [glTF 2.0](https://registry.khronos.org/glTF/specs/2.0/glTF-2.0.html)

### 4. Make each kind of edit reproducible

| User wants to change | Editable source | How to build the GLB |
| --- | --- | --- |
| A rigid puppet joint or swing | Existing Puppet document plus immutable per-part assets | Import the generated GLB as one rigid part. Generate or supply separate pieces for independently moving limbs. Preserve supported materials and scene transforms through the assembly exporter. Report unsupported material features before a lossy conversion. |
| A dimension such as wheel radius | A selected or authored `.ecky` template with named parameters, parts and bindings | Use the source editor and normal version/render path. Bind reference photos and user-confirmed dimensions to the draft. Export geometry from the selected successful render in its assembled placement, converting mm/Z-up to m/Y-up once. |
| The pose or motion of one continuous character | The source mesh plus a fitted humanoid skeleton, bind pose, weights and named clips | Offer editable joint placement and a local binding step. A Mesh2Motion-compatible skeleton and a pinned local Blender workflow are the first candidate. Preserve UVs and material assignments, then preview and export the skinned mesh. [Mesh2Motion](https://mesh2motion.org/) |

For the parametric route, start with a known shape, for example a wheel with radius, bore and width. A user selects the matching template, supplies a measured dimension and reviews estimates before editing. A recognition miss leaves the reference available for manual modeling. A generated surface cannot establish STEP accuracy or recover a feature tree. Existing scan-derived scale wrappers should still display only the controls they actually own.

For the humanoid route, retain a reusable local fit bound to topology and rest geometry. Texture-only edits can reuse the fit. Geometry edits require a new fit or weight transfer followed by deformation checks. Show the rest pose and a named motion. Sample poses to catch disconnected feet, pelvis offsets or clothing following the wrong limb. The fitted GLB is sufficient for engines. The authoring data is necessary for later edits. Face animation, arbitrary animal rigs and automatic segmentation of a whole scan are outside these milestones.

## Delivery and verification

1. Deliver sparse-view selection, opt-in Muse generation, static textured GLB, rigid Puppet import and parametric export. Use a public or synthetic multi-view object with distinguishable markings on opposite sides. Use a local recorded/fake provider for ordinary tests. Exercise actual provider eligibility and the target viewer once with an explicitly authorized non-personal fixture.
2. Deliver humanoid fitting separately. First qualify the local toolchain and redistribution terms of the chosen skeleton and clips. Exercise a neutral licensed fixture through fit, bind, save, reopen and export. Re-import into a glTF player, select the embedded clip and inspect rest and walking poses. Use the [Khronos validator](https://github.com/KhronosGroup/glTF-Validator) for container and accessor checks. It cannot judge pose or visual likeness.

Open questions for the implementation spike are how the installed CLI reports conditioning-image membership and an accepted job before download, and which material extensions appear beyond the reference asset's core glTF material. Expose static export independently of rigid material conversion and rigging availability.
