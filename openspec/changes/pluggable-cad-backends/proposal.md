# Change: Pluggable CoreProgram CAD Backends and Lowering Protocol

## Why

Ecky compiles `.ecky` models into a canonical platform-neutral `CoreProgram` IR. Previously, only built-in Direct OCCT and FreeCAD lowering could render `.ecky` models, forcing any new CAD engine (OpenSCAD, CadQuery, Manifold, Blender, etc.) to be hard-coded inside `src-tauri` and mixing optional FreeCAD glue with the core native CAD runtime.

## What Changes

- Serialize `ecky_render::core_ir::CoreProgram` via Serde so the compiled IR can cross process boundaries losslessly.
- Define a versioned `CoreProgram` lowering backend protocol (`schemaVersion: 1`) over `--capabilities`, `--lower`, and `--render` CLI flags for external executables discovered on `PATH` (`ecky-backend-<id>`) or configured in `config.edn` (`custom-backends`).
- Wrap FreeCAD behind the optional `backend-freecad` compile-time feature and `experimentalModules.freecad` runtime flag, keeping Direct OCCT Native as the default core backend.
- Add `ecky backends`, `ecky lower --backend core-ir`, and external backend dispatch to both the desktop workbench (`services::render`) and CLI (`ecky`).
- Gate non-core workbench modules (`fem`, `sketch`, `capture`, `freecad`) behind explicit compile-time capabilities (`RuntimeCapabilities.compiledModules`) and opt-in `Config.experimentalModules` flags (all `false` by default).

## Impact

- Affected specs: `pluggable-cad-backends`
- Affected code: `src-tauri/crates/ecky-render/src/core_ir/mod.rs`, `src-tauri/src/services/cad_backend.rs`, `src-tauri/src/services/render.rs`, `src-tauri/src/runtime_capabilities.rs`, `src-tauri/src/contracts/{config,config_edn,geometry}.rs`, `src-tauri/src/bin/ecky.rs`, `src/lib/workbench/dock.ts`, `src/lib/workbench/WorkbenchWindows.svelte`, `src/lib/ConfigPanel.svelte`, `src/App.svelte`.
