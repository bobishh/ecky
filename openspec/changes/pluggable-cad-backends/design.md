# Design: Pluggable CoreProgram CAD Backends

## Context

Ecky's workbench already treats `ArtifactBundle` + `ModelManifest` (STL, per-part STLs, optional STEP, assembly tree, drag handles) as the single convergence boundary for history, parameters, viewport interaction, exports, and MCP verification. Making external lowering backends emit that exact artifact boundary keeps cognitive load bounded: one IR (`CoreProgram`), one protocol (`schemaVersion: 1`), and one manifest/artifact projection.

## Decisions

1. **Canonical IR transport**: Add `Serialize`/`Deserialize` directly to `ecky_render::core_ir::CoreProgram` rather than inventing a parallel DTO tree.
2. **Process-level plugin boundary**: External backends are standalone executables discovered via `PATH` (`ecky-backend-<id>`) or configured in `config.edn` (`custom-backends`). This avoids FFI ABI fragility and lets authors write lowering adapters in Python, Rust, TypeScript, or C++.
3. **Protocol (`schemaVersion: 1`)**:
   - `--capabilities` -> JSON metadata (`id`, `name`, `version`, `supportsDisplayTier`, `supportsStep`, `detail`).
   - `--lower <request.json> --out <output>` -> lowers `CoreProgram` to target source text.
   - `--render <request.json> --out <response.json>` -> writes `model.stl`, optional `parts/*.stl`, optional `model.step`, and returns `CadBackendRenderResponse`.
4. **Shared workbench enrichment**: Rust computes per-part STL bounds, `assemblyTree`, and `dragHandles` directly from `CoreProgram` + returned STLs so external backends automatically gain assembly isolation and 3D viewport drag handles.
5. **Core-first module gating**: Experimental/heavy modules (`fem`, `sketch`, `capture`, `freecad`) expose compile-time availability via `RuntimeCapabilities.compiledModules` and default to hidden (`Config.experimentalModules.* = false`) until opted in via Settings.
