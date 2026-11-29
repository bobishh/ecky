# Pluggable CAD Backend & Lowering Protocol (v1)

Ecky compiles `.ecky` source into a canonical, platform-neutral `CoreProgram` IR before geometry generation. Built-in Direct OCCT renders `CoreProgram` by default; FreeCAD is an optional backend; and any new CAD kernel (OpenSCAD, CadQuery, Manifold, Blender, etc.) can be added by writing a standalone lowering executable without modifying Ecky's Rust core or UI.

## Inspecting `CoreProgram` JSON

Use the CLI to dump the canonical IR for any `.ecky` model:

```bash
ecky lower --backend core-ir model.ecky --out model.core.json
```

List built-in and discovered external backends:

```bash
ecky backends
```

## Discovery

Ecky discovers external backends in two ways:

1. **On `PATH`**: any executable named `ecky-backend-<id>` (e.g. `ecky-backend-openscad`).
2. **In Settings (`config.edn`)**: explicit entries under `:custom-backends` (`Settings → APP → External Lowering Backends`). Configured entries take precedence over `PATH` entries with the same `id`.

## Executable Contract (`schemaVersion: 1`)

### 1. Capability probe (`--capabilities`)

Ecky runs `<command> [args...] --capabilities` and parses JSON from stdout:

```json
{
  "schemaVersion": 1,
  "id": "openscad",
  "name": "OpenSCAD Lowering",
  "version": "0.1.0",
  "supportsDisplayTier": true,
  "supportsStep": false,
  "detail": "OpenSCAD 2024.x"
}
```

### 2. Render (`--render <request.json> --out <response.json>`)

Ecky writes `request.json` into a per-render working directory:

```json
{
  "schemaVersion": 1,
  "requestId": "sha256-digest",
  "tier": "display",
  "outputDir": "/abs/path/to/work",
  "source": "(model (param width 20) (part body (box width 10 8)))",
  "coreProgram": { "...": "canonical CoreProgram IR" },
  "parameters": { "width": 20.0 }
}
```

Your backend lowers `coreProgram` using `parameters`, writes STL (and optional STEP) files inside `outputDir`, and writes `response.json` (or prints the JSON to stdout):

```json
{
  "schemaVersion": 1,
  "modelStlPath": "model.stl",
  "modelStepPath": null,
  "parts": [
    { "partId": "body", "label": "Body", "stlPath": "parts/body.stl" }
  ],
  "representation": "mesh",
  "warnings": []
}
```

Relative paths are resolved against `outputDir`. Ecky computes per-part STL bounds, assembly hierarchy, and 3D viewport drag handles directly from `CoreProgram` + returned STLs, so history, parameters, assembly isolation, drag handles, and exports work automatically.

### 3. Lower-only (`--lower <request.json> --out <output>`)

Used by `ecky lower --backend <id> <input.ecky>`. Receives the same `request.json` and writes target source text (e.g. `.scad`, `.py`) to `<output>` or stdout.
