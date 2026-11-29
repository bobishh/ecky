## ADDED Requirements

### Requirement: CoreProgram JSON Lowering Protocol
The system MUST serialize compiled `.ecky` `CoreProgram` IR as versioned JSON (`schemaVersion: 1`) and allow external lowering backends to inspect capabilities, lower source, and render geometry into standard STL/STEP artifacts.

#### Scenario: Exporting canonical CoreProgram JSON
- **WHEN** a caller runs `ecky lower --backend core-ir <input.ecky>` or invokes `export_core_program_json`
- **THEN** the system outputs valid JSON containing `schemaVersion: 1` and the compiled `coreProgram` with all parameters and parts intact.

#### Scenario: Discovering and rendering via an external lowering backend
- **GIVEN** an enabled custom backend configured in `config.edn` or an executable named `ecky-backend-<id>` on `PATH`
- **WHEN** runtime capabilities are probed or a `.ecky` model is rendered with that backend selected
- **THEN** the system probes `--capabilities`, executes `--render <request.json> --out <response.json>`, validates the returned STL/STEP paths, and produces a standard `ArtifactBundle` and `ModelManifest` with part bounds, `assemblyTree`, and `dragHandles`.

### Requirement: Core-First Experimental Module Gating
The system MUST expose compile-time module availability in `RuntimeCapabilities.compiledModules` and keep optional experimental modules (`fem`, `sketch`, `capture`, `freecad`) hidden from the default workbench UI until opted in via `Config.experimentalModules`.

#### Scenario: Default Core CAD workbench startup
- **GIVEN** a fresh `config.edn` where `experimentalModules` fields are all `false`
- **WHEN** the workbench dock and Settings render
- **THEN** core CAD controls (`PROJ`, `PARAMS`, `TALK`, `CODE`, `DOCS`, `LIB`, `DRAW`, `SET`) remain available while `SKETCH`, `EXT`, `FEM`, `COMPUTE`, and FreeCAD import controls are hidden.

#### Scenario: Compile-time stripped build disables experimental modules
- **GIVEN** a build compiled with `--no-default-features`
- **WHEN** runtime capabilities are queried or FreeCAD rendering is attempted
- **THEN** `compiledModules` reports `false` for stripped modules and FreeCAD rendering fails closed with an actionable error.
