# Ecky CAD

Ecky is a desktop CAD workspace for editing parametric parts. Describe a part
with an optional AI connection or write its `.ecky` source yourself. Inspect
the model alongside its source, change a dimension, and export STEP for CAD or
STL for slicing.

Ecky includes Core CAD (`.ecky`, Direct OCCT native BRep/STL/STEP/3MF, parametric controls, assembly tree, 3D viewport drag handles, and optional AI/MCP workflows). Experimental modules (FEM, Sketch/Live Paper, External Shapes/Capture, FreeCAD import/backend) are hidden by default and can be toggled on in **Settings → APP → Experimental Modules**. Building with `--no-default-features` disables these capabilities and FreeCAD backend dispatch. The build still compiles their Rust crate dependencies. Additional CAD engines can be plugged in via the [`CoreProgram` lowering backend protocol](docs/backend-protocol.md).

[Download for macOS](https://ecky-cad.com/download/) · [Build the desktop app](#running-from-source) · [Try a small model](#the-model-source) · [See worked examples](https://ecky-cad.com/)

![Ecky workbench showing a filament-dryer model beside its editable source](docs/screenshots/ecky-workbench.png)

## Try a part

After launching the desktop app, create a project and paste the
[sphere example](#the-model-source) into its source. Change **Radius** from
10 mm to 12 mm, wait for the preview, and export the rendered part as STEP
or STL. The [command-line example](#command-line) uses the same source and
parameter.

[Watch the 31-second command-line walkthrough](docs/screenshots/ecky-cli-demo.mp4).

[Illustrated CAD book](docs/books/ecky-ir/chapters/01-first-part.md) · [Language reference](public/docs/ecky-ir.md)

## Working with a model

A project keeps its source, conversation, and model versions together. The usual loop is to edit or describe a part, inspect the result, adjust dimensions, and export the geometry.

- **Edit source or controls.** Write `.ecky` in the workbench or open the project's `model.ecky` in an external editor. Saved file changes are picked up automatically; source parameters become workbench controls.
- **Use Codex from Dialogue.** Select the Codex provider in settings and send prompts from Ecky. Each project keeps its attached Codex conversation and queued requests. Completed replies remain in the local history.
- **Choose another connection.** API adapters support Gemini, OpenAI-compatible endpoints, and Ollama. The local MCP server lets external agents inspect the current project, edit its bound source file, render, and verify results.
- **Keep revisions and evidence.** Changed drafts become versions before validation and rendering. Failed revisions stay in history with their errors; successful previews can carry structural checks and authored `verify` results. There is no separate model commit or promotion step.
- **Organize and inspect.** Browse active, completed, and deleted projects; search conversation history or show only versions. Inspect source and previews, return to another version, or fork a design.
- **Export the current result.** Save STL for slicing and STEP when the current geometry has a STEP artifact. Export availability comes from the rendered model.

**Settings → App → Geometry Cache** limits cached geometry for older
rebuildable revisions. The default is 8 GiB. Setting 0 removes inactive cached
geometry on the next cleanup. Opening an evicted revision rebuilds its geometry
from the saved source and parameters. Project heads, active targets, imports,
and versions that need external inputs stay available outside this budget. Older
history databases reuse freed pages for new writes. A SQLite vacuum is needed
to shrink the file itself.

Source, settings, and history are stored locally. Manual authoring does not require an AI provider. Remote AI connections receive the context needed for the request, which can include source, conversation, attachments, and viewport images.

Blank designs use stable `ecky-design-<id>` source folders, where `<id>` is a
short suffix of the thread UUID. Supplying a title at creation uses that title
(including Cyrillic) as the initial prefix. Later conversation titles do not
move the folder. On startup, Ecky migrates old `untitled-design-<id>` folders to
the neutral prefix before starting agents and file watchers, preserving source,
additional files, history, and provider conversations. Occupied destinations
are left untouched and reported in app logs.

For a concrete example, the repository contains a [closed hex bottle holder](sites/landing/src/models/bicycle-bottle-holder.ecky). Its source names the bottle, the hex web, the ramped dovetail, and the printed thread on the handlebar clamp. These are modeling examples; the file alone does not establish physical fit.

## Export 3MF

Use **Export → 3MF** to export rendered geometry. Ecky automatically includes
a project’s print setup when its source folder contains `print.orca.json`. The
file references a saved Orca project with printer, process, and filament presets
and names the rendered parts to print.

```json
{
  "schemaVersion": 1,
  "profile": "printer-profile.3mf",
  "parts": [{ "partId": "board", "filament": 1 }],
  "layerEvents": [
    { "type": "pause", "beforeLayer": 18 },
    { "type": "filamentChange", "beforeLayer": 28, "filament": 2 }
  ]
}
```

Open the exported project in Orca to adjust settings or slice it. The
exporter uses the profile's rectangular
build plate and layer heights. Layer and filament numbers start at 1.
Each layer event runs before its numbered layer. A filament change applies
to the whole layer on single-nozzle multi-material profiles. Check layer
events in Orca's preview if you change the layer height or reorient parts.

The optional `offset` on each part is an XYZ translation in millimetres.
Add another entry with an offset to place another copy. Use the CAD part's
stable ID, or `model` for a mesh bundle with no named STL parts.

The CLI can package production STL parts with the same setup.

```bash
ecky print-3mf print.orca.json board.3mf board=board.stl
```

## Dictate a prompt offline

In **Settings → App**, select **Local · TinyASR**, choose a speech language
and click **Download pack**. One 35.3 MB download covers English (`en-US`),
Russian (`ru-RU`) and Ukrainian (`uk-UA`). Choose **Save registry** to keep
your preferences. Switching among these languages works offline. Choose
**Remove pack** in the same panel to free the space. If verification fails,
retry the download. You can keep typing while the pack is unavailable.

In an editable Dialogue prompt, hold **Dictate** until the microphone is
ready and speak. Words appear beside your draft as you talk. Underlined
words can change as TinyASR hears more context. You can keep typing.
There is no local time limit. Press Escape to discard the dictation.

Release **Dictate** to finish. Ecky processes the last samples, then appends
the corrected text in one edit. Sending stays disabled until this finishes.
Use Undo to remove the insertion. Check dimensions, units, counts and thread
sizes before sending. Each recording uses one language, so mixed-language
CAD terms can be misheard.

Local dictation is the default. It needs no provider key. Audio stays in
bounded memory buffers. Ecky releases audio on completion, interruption,
error or cancellation. Only the final edit enters ordinary draft storage. Sending
the prompt is a separate action and can share the edited text with your
selected provider. **Voice** starts a separate live conversation and
holds the microphone until the call ends.

You can explicitly select **Remote · NVIDIA Speech** in API mode. It needs
an enabled NVIDIA NIM engine with a key. Releasing the button sends the
recording to NVIDIA. This mode buffers a WAV in memory up to the 64 MiB
transport limit and passes it through a pipe without a temporary file.
A local failure never switches to remote speech.
See the [TinyASR and Silero VAD notices](src-tauri/notices/dictation/NOTICE.txt).

## Talk to Antigravity

Select **Agy (Antigravity)** in Settings and choose **Voice** in Dialogue.
Sign in with Google in `agy` 1.5.0 or later. Ecky waits for the current text
turn, opens the same conversation in its terminal, and starts `/voice live`
when the prompt is ready. Complete any sign-in, workspace trust, or microphone
prompts there. Spoken turns and their transcript stay in the Antigravity
conversation. Antigravity sends microphone audio to Google for its
[built-in voice mode](https://antigravity.google/docs/voice-mode).

**Hang up** ends the call and leaves Antigravity's work running in the terminal.
Exit the CLI to return to Dialogue's text controls and release queued messages
for that project.

## Live paper sketch

In the expanded **SKETCH** workspace, choose **Camera** and assign FRONT, TOP,
or SIDE. Open the camera connection dialog, trust the local camera certificate
on the iPhone, and print that view’s labelled A4 template at actual size.
Check its 50 mm scale segment. Scan the camera QR code in Safari, allow camera
access, and keep all four markers visible. Phone and computer use the same local
network. The desktop capture server supplies HTTPS and WebRTC signaling.

The live camera fills the Sketch pane immediately, before markers are found.
The phone uses a full viewport viewfinder with overlaid controls and shows the
whole camera frame by default. Rotation keeps the browser's camera track intact.
The stream requests detail priority so thin pen strokes remain clear. Rust applies
the frame's negotiated video orientation before preview and recognition. Once its
four markers match the selected view, corrected 160 × 220 mm paper appears beneath the grid.
Switch views while the camera stays connected; each view retains its own draft.
A different view’s sheet stays visible but cannot add geometry to the wrong view.
Stable pen points, lines, circles, and polylines enter after three agreeing observations.
Select geometry to edit coordinates, confirm uncertain junctions or broken strokes,
or remove unwanted observations. Missing markers pause updates; accepted geometry
survives occlusion and reconnects. **Use accepted profile** transfers closed geometry
to the current view's normal editing and Apply flow, preserving analytic circles.
Open strokes stay available for correction in the live capture. Start a new
capture to bind another model. Accepted geometry in the same model survives
reconnection; each view’s draft is saved locally and restored with its IDs after restart.
Video previews remain transient; frames create no model versions.

Video stays local: Rust receives H.264 over WebRTC, decodes with bundled-source
OpenH264, detects ArUco markers with `locus-core`, rectifies and thresholds with
`imageproc`, and uses the MIT Skeleton Tracing implementation with Ecky's existing
primitive fitter. No system OpenCV SDK is required. The prototype's automated
camera fixtures use known synthetic dimensions. Check physical dimensions on the
actual printed sheet; iPhone camera performance, permission, TLS trust, and screen
behavior need device validation.

The [live paper contract](openspec/changes/live-paper-sketch/spec.md) defines the
acceptance criteria. `scripts/generate_live_paper_template.py` regenerates the
bundled PDF and deterministic fixtures; its development dependencies are listed
in that script. Production uses the bundled template.

## Rigid puppets for games

Open the **Puppet** tab in **External Shapes** to assemble separate rigid body parts
inside Ecky. Add STL/OBJ files, the current CAD model, or the current completed
scan. **Add current scan** reads the original Object Capture OBJ with its colour
texture, before the CAD STL conversion; CAD crop edits are not included.
Keep OBJ, MTL and PNG/JPEG images together when importing files. STL has no colour
texture. File imports expose units and up axis; scans use metres/Y-up automatically.

For a rough scan, select its part and adjust **Smoothing limit (mm)** under
**Mesh**. Start at 0.1–0.2 mm and select **Update preview** before exporting.
The limit caps how far the surface can move at the part's current scale.
Open edges stay in place and narrow triangles get a lower limit. The original
scan and its texture remain available. Set the limit to 0 to use the original geometry.

Give each part a parent, place its joint relative to the parent, and set its rest
rotation. **Pick joint on part** chooses a point on the visible surface; numeric
joint coordinates can place the pivot inside the part. Moving the pivot or
changing parents preserves the neutral assembly. Use **Update preview** after
editing. Set a swing axis, angle and phase, then **Play motion**. Opposite phases
(0° and 180°) alternate limbs. **Stop-motion** uses stepped poses at about 12 fps.

**Save puppet** writes a portable `.eckypuppet` archive containing the parts,
colour textures and joint settings; **Open puppet** restores it. The puppet is
separate from the CAD project's `.ecky` version history. The draft stays in the
Puppet tab during this app session; save before restarting Ecky.
**Export GLB** produces a self-contained glTF 2.0 asset in metres/Y-up, with a
`puppet_motion` animation when any swing angle is nonzero. Viewport markers are
not exported. Blender is not required.

This first workflow supports rigid parts and one cyclic motion. It does not
automatically segment a whole scan, deform skin, generate colliders, or simplify
textured meshes. Import separate pieces and check dense scans against the game's
performance budget. OBJ imports retain diffuse colour/texture; advanced material
maps and texture transforms are not reproduced.

## The model source

Save this as `model.ecky`:

```scheme
(model
  (params
    (number radius 10mm :label "Radius" :min 1 :max 40 :step 1))

  (part body
    (sphere radius)))
```

This defines a sphere and exposes its radius as a parameter. More involved models use profiles, extrusions, boolean operations, placements, repeated geometry, and reusable components. Models can also declare `verify` checks for requirements that the application can measure.

The source compiles to an intermediate representation before geometry is built. `.ecky` has a defined modeling vocabulary; it does not expose the entire OCCT API or run arbitrary Python. See the [language reference](public/docs/ecky-ir.md) for supported forms and [Parametric Craft](docs/books/ecky-ir/chapters/01-first-part.md) for eight worked parametric projects.

## Running from source

The desktop application uses Tauri, Rust, Svelte, and Three.js. The runtime preparation and native runner scripts support macOS and Linux, including platform-specific library paths.

You need:

- Node.js/npm, Rust/Cargo, and the platform build dependencies for Tauri 2.
- C and C++ compilers, CMake, and Python 3 with `venv` and `pip`.
- An installed OCCT SDK, including headers and libraries. The preparation script discovers Homebrew's `opencascade`, or accepts `ECKY_OCCT_SOURCE_ROOT` pointing to a directory containing `include/opencascade` and `lib`.
- The shell utilities used by the preparation scripts, including `curl`, `jq`, `rsync`, and `shasum`.

From the repository root:

```bash
npm install
bash scripts/prepare_manifold_runtime.sh
npm run runtimes:prepare
npm run tauri dev
```

Run Manifold preparation first: it downloads and builds the mesh library required by the native runner. `runtimes:prepare` copies the installed OCCT SDK into the local runtime bundle, builds the runner, and prepares the Python speech client. It does not install OCCT itself. See the [OCCT](scripts/prepare_occt_runtime.sh), [Manifold](scripts/prepare_manifold_runtime.sh), and [speech](scripts/prepare_speech_runtime.sh) scripts for paths and overrides.

Open settings to choose an API, MCP, or Codex connection if you want AI assistance. FreeCAD is optional for native `.ecky` modeling, but required for its own backend, FCStd import, and STEP/FCStd imports from the FreeCAD library. Configure its command path in settings or use an installation the app can discover.

`npm run dev` starts the Vite frontend and Node server. Use `npm run tauri dev` for the desktop application.

Settings are stored in the platform app-config directory as `config.edn`. The older `config.json` format is accepted for import only.

### Command line

Cairn adds indexed component/model discovery, exact package installation and a
self-hostable registry at [Ecky Hub](https://hub.ecky-cad.com/). See the
[Cairn guide](docs/cairn.md) for CLI installation, manifests, frozen/offline
locks, MCP retrieval and Docker/Podman deployment.

The repository also includes an `ecky` CLI for checking and rendering source. After preparing the runtimes, build it from the repository root:

```bash
cargo build --manifest-path src-tauri/Cargo.toml --features cli --bin ecky
```

Using `model.ecky` from the example above:

```bash
src-tauri/target/debug/ecky check model.ecky
src-tauri/target/debug/ecky render --backend native model.ecky \
  --param radius=12 --stl model.stl --step model.step --json
```

`check` compiles the source without rendering. `render` builds the requested artifact. The CLI also supports lowering to FreeCAD source and rendering through FreeCAD; its [entry point](src-tauri/src/bin/ecky.rs) contains the command syntax.

## Limitations

Generated source can be wrong, supported operations can fail on particular geometry, and changing a dimension can break a model. A successful render means the backend produced an artifact. A passing `verify` result covers the checks that were declared, not every property of the design.

STEP availability depends on the geometry path; mesh-based results do not necessarily have a STEP export. Examples and previews do not prove that a part fits, carries a load, or prints successfully. Those still need measurements and physical testing.

## Documentation and development

The illustrated **Parametric Craft** book teaches Ecky CAD through eight progressive physical projects: desk cable comb, lipped valet tray, fluted pour-over dripper, port-mated modular caddy, knurled threaded filter case, print-in-place articulated cable chain, Voronoi lantern, and FEM-annotated cantilever shelf bracket. Start with [Chapter 1](docs/books/ecky-ir/chapters/01-first-part.md).

The shared introduction is `docs/books/ecky-ir/introduction.md`; chapter sources live in `docs/books/ecky-ir/chapters/01-first-part.md` through `08-verification-and-production.md`. Website (`/docs/chapters/`), in-app **Docs → Chapters**, and the multi-file EPUB 3 all build from these Markdown files. Complete worked code is inserted from the linked canonical `.ecky` files under `docs/books/ecky-ir/examples/craft/`; source-bound native studio renders live under `docs/books/ecky-ir/assets/craft/` alongside vector diagrams in `docs/books/ecky-ir/assets/diagrams/`.

- [Sources, build graph, and publishing](docs/books/ecky-ir/PUBLISHING.md).
- [Language reference source](docs/books/ecky-ir/ecky-ir-corpus.md) — organized signatures, selectors, components, and verification grammar.
- [MCP tool reference](skills/ecky-mcp/reference/tools.md) — external-agent integration.
- [VS Code extension](editors/vscode/README.md) and [Emacs mode](editors/emacs/README.md).
- [Contributor protocol](AGENTS.md).

`npm run build:book-assets` refreshes the studio CAD illustrations using a current CLI and native OCCT runtime. `npm run build:book` synchronizes sources and packages the app's book, content-hashed assets, downloads, and multi-file EPUB 3. `npm run build:docs-site` builds the website with unified navigation and client-side search. `npm run build` refreshes the book before bundling the app. `npm run generate:docs` also rebuilds Rust-generated agent prompts, the operation index, and MCP docs.

The older `missions/level-*.md` files and `missions/manifest.edn` retain the in-app interactive challenge workshop; they are separate from the book chapters.

Ecky's website remains an nginx/Kamal deployment in the sibling infrastructure repository. Pushing this repository runs CI; it does not publish the website.

Common checks:

```bash
npm run test:unit
npm run test:component
npm run test:e2e
npm run typecheck
cargo test --manifest-path src-tauri/Cargo.toml
```

Geometry tests need their corresponding native runtimes or FreeCAD installation. `npm run test:rust:clean` runs `cargo check` and Rust tests in a temporary Cargo target, then cleans that target on exit.
