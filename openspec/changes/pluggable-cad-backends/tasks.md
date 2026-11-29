## Tasks

- [x] Add `Serialize`/`Deserialize` derives to `ecky_render::core_ir::CoreProgram`
- [x] Implement `services::cad_backend` protocol discovery, probing, lowering, and rendering with unit tests
- [x] Add `ExperimentalModulesConfig`, `CustomCadBackend`, `CompiledModuleCapabilities`, and `ExternalBackendCapability` contracts + EDN persistence
- [x] Wire external backend dispatch in `services::render` and `ecky` CLI (`backends`, `lower --backend core-ir`, `render --backend <id>`)
- [x] Gate experimental UI controls (`sketch`, `capture`, `analysis`/FEM, FreeCAD) in dock, ProjectSwitcher, LibraryPanel, and ConfigPanel
- [x] Document the external backend lowering protocol in `docs/backend-protocol.md`
