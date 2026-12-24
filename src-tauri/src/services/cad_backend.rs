//! Pluggable `CoreProgram` CAD backend & lowering protocol (schemaVersion 1).
//!
//! External lowering backends consume a compiled `CoreProgram` JSON document plus
//! resolved `DesignParams` and emit standard STL/STEP artifacts. Because every
//! backend converges on `ArtifactBundle` + `ModelManifest`, workbench history,
//! parameters, assembly isolation, 3D drag handles, and exports stay identical
//! across built-in and external backends.

use crate::contracts::{
    AppError, AppResult, ArtifactBundle, CustomCadBackend, DesignParams, EngineKind,
    ExportArtifact, ExternalBackendCapability, GeometryBackend, GeometryProvenance,
    GeometryRepresentation, ManifestBounds, ModelManifest, ModelSourceKind, PartBinding,
    SourceLanguage, ViewerAsset, ViewerAssetFormat,
};
use crate::ecky_cad_host::direct_occt_runtime::{
    build_parameter_drag_handles, DirectOcctRenderTier,
};
use crate::models::PathResolver;
use ecky_render::core_ir::CoreProgram;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, HashMap, HashSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

pub const CAD_BACKEND_PROTOCOL_VERSION: u32 = 1;
pub const EXTERNAL_BACKEND_PREFIX: &str = "ecky-backend-";

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CadBackendCapabilitiesResponse {
    #[serde(default = "default_protocol_version")]
    pub schema_version: u32,
    #[serde(default)]
    pub id: String,
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub version: String,
    #[serde(default)]
    pub supports_display_tier: bool,
    #[serde(default)]
    pub supports_step: bool,
    #[serde(default)]
    pub detail: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CadBackendRenderRequest {
    pub schema_version: u32,
    pub request_id: String,
    pub tier: String,
    pub output_dir: String,
    pub source: String,
    pub core_program: CoreProgram,
    pub parameters: DesignParams,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CadBackendPartOutput {
    pub part_id: String,
    #[serde(default)]
    pub label: String,
    pub stl_path: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CadBackendRenderResponse {
    #[serde(default = "default_protocol_version")]
    pub schema_version: u32,
    pub model_stl_path: String,
    #[serde(default)]
    pub model_step_path: Option<String>,
    #[serde(default)]
    pub parts: Vec<CadBackendPartOutput>,
    #[serde(default)]
    pub representation: Option<String>,
    #[serde(default)]
    pub warnings: Vec<String>,
}

fn default_protocol_version() -> u32 {
    CAD_BACKEND_PROTOCOL_VERSION
}

#[derive(Debug, Clone)]
pub struct ResolvedExternalBackend {
    pub id: String,
    pub label: String,
    pub command: String,
    pub args: Vec<String>,
    pub source: String,
}

/// Compile `.ecky` source to a canonical `CoreProgram` JSON document (schemaVersion 1).
pub fn export_core_program_json(source: &str) -> AppResult<String> {
    let program = crate::ecky_scheme::compile_to_core_program(source)
        .map_err(|err| AppError::validation(err.to_string()))?;
    serde_json::to_string_pretty(&serde_json::json!({
        "schemaVersion": CAD_BACKEND_PROTOCOL_VERSION,
        "coreProgram": program,
    }))
    .map_err(|err| AppError::render(format!("Failed to serialize CoreProgram JSON: {err}")))
}

/// Discover both configured custom backends and `ecky-backend-<id>` executables on `PATH`.
pub fn discover_external_backends(
    configured: &[CustomCadBackend],
) -> Vec<ExternalBackendCapability> {
    let mut capabilities = Vec::new();
    let mut seen_ids = HashSet::new();

    for entry in configured {
        let id = entry.id.trim().to_string();
        if id.is_empty() || !seen_ids.insert(id.clone()) {
            continue;
        }
        let label = if entry.label.trim().is_empty() {
            id.clone()
        } else {
            entry.label.trim().to_string()
        };
        if !entry.enabled {
            capabilities.push(ExternalBackendCapability {
                id,
                label,
                command: entry.command.clone(),
                available: false,
                detail: "Disabled in Settings.".to_string(),
                supports_display_tier: false,
                supports_step: false,
                source: "configured".to_string(),
            });
            continue;
        }
        capabilities.push(probe_external_backend(
            &id,
            &label,
            &entry.command,
            &entry.args,
            "configured",
        ));
    }

    for discovered in discover_path_backends() {
        if !seen_ids.insert(discovered.id.clone()) {
            continue;
        }
        capabilities.push(probe_external_backend(
            &discovered.id,
            &discovered.label,
            &discovered.command,
            &discovered.args,
            "path",
        ));
    }

    capabilities
}

pub fn resolve_external_backend(
    backend_id: &str,
    configured: &[CustomCadBackend],
) -> Option<ResolvedExternalBackend> {
    let needle = backend_id.trim();
    if needle.is_empty() {
        return None;
    }
    if let Some(entry) = configured
        .iter()
        .find(|item| item.enabled && item.id.trim() == needle)
    {
        return Some(ResolvedExternalBackend {
            id: entry.id.trim().to_string(),
            label: if entry.label.trim().is_empty() {
                entry.id.trim().to_string()
            } else {
                entry.label.trim().to_string()
            },
            command: entry.command.trim().to_string(),
            args: entry.args.clone(),
            source: "configured".to_string(),
        });
    }
    discover_path_backends()
        .into_iter()
        .find(|item| item.id == needle)
}

fn discover_path_backends() -> Vec<ResolvedExternalBackend> {
    let Some(path_env) = std::env::var_os("PATH") else {
        return Vec::new();
    };
    let mut found = BTreeMap::new();
    for dir in std::env::split_paths(&path_env) {
        let Ok(entries) = fs::read_dir(&dir) else {
            continue;
        };
        for entry in entries.flatten() {
            let file_name = entry.file_name();
            let Some(name) = file_name.to_str() else {
                continue;
            };
            let Some(raw_id) = name.strip_prefix(EXTERNAL_BACKEND_PREFIX) else {
                continue;
            };
            let id = raw_id
                .strip_suffix(".exe")
                .or_else(|| raw_id.strip_suffix(".cmd"))
                .unwrap_or(raw_id)
                .trim();
            if id.is_empty() || found.contains_key(id) {
                continue;
            }
            let path = entry.path();
            if !is_executable_file(&path) {
                continue;
            }
            found.insert(
                id.to_string(),
                ResolvedExternalBackend {
                    id: id.to_string(),
                    label: id.to_string(),
                    command: path.display().to_string(),
                    args: Vec::new(),
                    source: "path".to_string(),
                },
            );
        }
    }
    found.into_values().collect()
}

fn is_executable_file(path: &Path) -> bool {
    let Ok(meta) = fs::metadata(path) else {
        return false;
    };
    if !meta.is_file() {
        return false;
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        meta.permissions().mode() & 0o111 != 0
    }
    #[cfg(not(unix))]
    {
        true
    }
}

fn probe_external_backend(
    id: &str,
    label: &str,
    command: &str,
    args: &[String],
    source: &str,
) -> ExternalBackendCapability {
    let trimmed_cmd = command.trim();
    if trimmed_cmd.is_empty() {
        return ExternalBackendCapability {
            id: id.to_string(),
            label: label.to_string(),
            command: command.to_string(),
            available: false,
            detail: "Backend command path is empty.".to_string(),
            supports_display_tier: false,
            supports_step: false,
            source: source.to_string(),
        };
    }

    let mut command = Command::new(trimmed_cmd);
    command.args(args).arg("--capabilities");
    // Capability discovery also has synchronous callers. Give the child its own
    // runtime so the deadline works even when discovery runs inside Tokio.
    let output = std::thread::spawn(move || {
        tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()?
            .block_on(super::subprocess::output_with_timeout(
                command,
                std::time::Duration::from_secs(5),
            ))
    })
    .join()
    .unwrap_or_else(|_| Err(std::io::Error::other("Capability probe worker panicked")));

    match output {
        Ok(out) if out.status.success() => {
            let stdout = String::from_utf8_lossy(&out.stdout);
            match serde_json::from_str::<CadBackendCapabilitiesResponse>(stdout.trim()) {
                Ok(cap) => {
                    let resolved_label = if cap.name.trim().is_empty() {
                        label.to_string()
                    } else {
                        cap.name.trim().to_string()
                    };
                    let detail = if !cap.detail.trim().is_empty() {
                        cap.detail.trim().to_string()
                    } else if !cap.version.trim().is_empty() {
                        format!("Ready ({})", cap.version.trim())
                    } else {
                        format!("Ready at {}", trimmed_cmd)
                    };
                    ExternalBackendCapability {
                        id: id.to_string(),
                        label: resolved_label,
                        command: trimmed_cmd.to_string(),
                        available: true,
                        detail,
                        supports_display_tier: cap.supports_display_tier,
                        supports_step: cap.supports_step,
                        source: source.to_string(),
                    }
                }
                Err(_) => ExternalBackendCapability {
                    id: id.to_string(),
                    label: label.to_string(),
                    command: trimmed_cmd.to_string(),
                    available: true,
                    detail: format!("Ready at {}", trimmed_cmd),
                    supports_display_tier: false,
                    supports_step: false,
                    source: source.to_string(),
                },
            }
        }
        Ok(out) => {
            let stderr = String::from_utf8_lossy(&out.stderr).trim().to_string();
            ExternalBackendCapability {
                id: id.to_string(),
                label: label.to_string(),
                command: trimmed_cmd.to_string(),
                available: false,
                detail: if stderr.is_empty() {
                    format!("Backend `--capabilities` exited with {}", out.status)
                } else {
                    format!("Backend `--capabilities` failed: {}", stderr)
                },
                supports_display_tier: false,
                supports_step: false,
                source: source.to_string(),
            }
        }
        Err(err) => ExternalBackendCapability {
            id: id.to_string(),
            label: label.to_string(),
            command: trimmed_cmd.to_string(),
            available: false,
            detail: format!("Could not execute '{}': {}", trimmed_cmd, err),
            supports_display_tier: false,
            supports_step: false,
            source: source.to_string(),
        },
    }
}

/// Lower `.ecky` source through an external backend's `--lower` entrypoint.
pub fn lower_via_external_backend(
    backend: &ResolvedExternalBackend,
    source: &str,
    parameters: &DesignParams,
) -> AppResult<String> {
    let program = crate::ecky_scheme::compile_to_core_program(source)
        .map_err(|err| AppError::validation(err.to_string()))?;
    let work_dir = std::env::temp_dir().join(format!(
        "ecky-backend-lower-{}-{}",
        sanitize_id(&backend.id),
        uuid::Uuid::new_v4()
    ));
    fs::create_dir_all(&work_dir).map_err(|err| AppError::persistence(err.to_string()))?;

    let request_path = work_dir.join("request.json");
    let output_path = work_dir.join("lowered.txt");
    let request = CadBackendRenderRequest {
        schema_version: CAD_BACKEND_PROTOCOL_VERSION,
        request_id: uuid::Uuid::new_v4().to_string(),
        tier: "production".to_string(),
        output_dir: work_dir.display().to_string(),
        source: source.to_string(),
        core_program: program,
        parameters: parameters.clone(),
    };
    let request_json = serde_json::to_string_pretty(&request)
        .map_err(|err| AppError::render(format!("Failed to serialize lower request: {err}")))?;
    fs::write(&request_path, request_json).map_err(|err| AppError::persistence(err.to_string()))?;

    let output = Command::new(&backend.command)
        .args(&backend.args)
        .arg("--lower")
        .arg(&request_path)
        .arg("--out")
        .arg(&output_path)
        .output()
        .map_err(|err| {
            AppError::render(format!(
                "Failed to launch external backend '{}' ({}): {}",
                backend.id, backend.command, err
            ))
        })?;

    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr).trim().to_string();
        let _ = fs::remove_dir_all(&work_dir);
        return Err(AppError::render(format!(
            "External backend '{}' lower failed ({}): {}",
            backend.id,
            output.status,
            if stderr.is_empty() {
                String::from_utf8_lossy(&output.stdout).trim().to_string()
            } else {
                stderr
            }
        )));
    }

    let lowered = if output_path.is_file() {
        fs::read_to_string(&output_path).map_err(|err| AppError::persistence(err.to_string()))?
    } else {
        String::from_utf8_lossy(&output.stdout).into_owned()
    };
    let _ = fs::remove_dir_all(&work_dir);
    Ok(lowered)
}

/// Render `.ecky` source via an external `CoreProgram` lowering backend and return
/// a standard `ArtifactBundle` + persisted `manifest.json`.
pub fn render_via_external_backend(
    backend: &ResolvedExternalBackend,
    source: &str,
    parameters: &DesignParams,
    tier: DirectOcctRenderTier,
    app: &dyn PathResolver,
) -> AppResult<ArtifactBundle> {
    let program = crate::ecky_scheme::compile_to_core_program(source)
        .map_err(|err| AppError::validation(err.to_string()))?;
    let tier_str = match tier {
        DirectOcctRenderTier::Display => "display",
        DirectOcctRenderTier::Production => "production",
    };

    let content_hash = compute_request_hash(&backend.id, source, parameters, tier_str);
    let work_dir = app
        .app_data_dir()
        .join("cache")
        .join("external-backends")
        .join(sanitize_id(&backend.id))
        .join(&content_hash);
    fs::create_dir_all(&work_dir).map_err(|err| AppError::persistence(err.to_string()))?;

    let request_path = work_dir.join("request.json");
    let response_path = work_dir.join("response.json");
    let request = CadBackendRenderRequest {
        schema_version: CAD_BACKEND_PROTOCOL_VERSION,
        request_id: content_hash.clone(),
        tier: tier_str.to_string(),
        output_dir: work_dir.display().to_string(),
        source: source.to_string(),
        core_program: program.clone(),
        parameters: parameters.clone(),
    };
    let request_json = serde_json::to_string_pretty(&request)
        .map_err(|err| AppError::render(format!("Failed to serialize backend request: {err}")))?;
    fs::write(&request_path, request_json).map_err(|err| AppError::persistence(err.to_string()))?;

    let output = Command::new(&backend.command)
        .args(&backend.args)
        .arg("--render")
        .arg(&request_path)
        .arg("--out")
        .arg(&response_path)
        .output()
        .map_err(|err| {
            AppError::render(format!(
                "Failed to start external backend '{}' ({}): {}",
                backend.id, backend.command, err
            ))
        })?;

    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr).trim().to_string();
        let stdout = String::from_utf8_lossy(&output.stdout).trim().to_string();
        let detail = if !stderr.is_empty() { stderr } else { stdout };
        return Err(AppError::render(format!(
            "External backend '{}' exited with {}: {}",
            backend.id, output.status, detail
        )));
    }

    let raw_response = if let Some(path) = resolve_output_path(&work_dir, "response.json")? {
        fs::read_to_string(path).map_err(|err| AppError::persistence(err.to_string()))?
    } else {
        String::from_utf8_lossy(&output.stdout).trim().to_string()
    };
    let response: CadBackendRenderResponse =
        serde_json::from_str(&raw_response).map_err(|err| {
            AppError::render(format!(
                "External backend '{}' returned invalid protocol JSON: {}",
                backend.id, err
            ))
        })?;

    let model_stl = resolve_output_path(&work_dir, &response.model_stl_path)?.ok_or_else(|| {
        AppError::render(format!(
            "External backend '{}' did not write model STL at '{}'.",
            backend.id, response.model_stl_path
        ))
    })?;
    let model_stl_str = model_stl.display().to_string();

    let model_step = response
        .model_step_path
        .as_deref()
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .map(|value| resolve_output_path(&work_dir, value))
        .transpose()?
        .flatten();

    let mut viewer_assets = Vec::new();
    let mut parts = Vec::new();
    let mut part_bounds_map: HashMap<String, ManifestBounds> = HashMap::new();

    if response.parts.is_empty() {
        let fallback_id = program
            .parts
            .first()
            .map(|part| part.key.clone())
            .filter(|key| !key.trim().is_empty())
            .unwrap_or_else(|| "body".to_string());
        let bounds = read_stl_bounds(&model_stl);
        if let Some(bounds) = bounds.clone() {
            part_bounds_map.insert(fallback_id.clone(), bounds);
        }
        viewer_assets.push(ViewerAsset {
            part_id: fallback_id.clone(),
            node_id: fallback_id.clone(),
            object_name: fallback_id.clone(),
            label: fallback_id.clone(),
            path: model_stl_str.clone(),
            format: ViewerAssetFormat::Stl,
        });
        parts.push(PartBinding {
            part_id: fallback_id.clone(),
            freecad_object_name: fallback_id.clone(),
            label: fallback_id,
            kind: "solid".to_string(),
            semantic_role: None,
            viewer_asset_path: Some(model_stl_str.clone()),
            viewer_node_ids: Vec::new(),
            parameter_keys: program.parameters.iter().map(|p| p.key.clone()).collect(),
            editable: true,
            bounds,
            volume: None,
            area: None,
        });
    } else {
        for part in &response.parts {
            let stl_path_str =
                if let Some(part_stl) = resolve_output_path(&work_dir, &part.stl_path)? {
                    part_stl.display().to_string()
                } else {
                    model_stl_str.clone()
                };
            let bounds = read_stl_bounds(Path::new(&stl_path_str));
            if let Some(bounds) = bounds.clone() {
                part_bounds_map.insert(part.part_id.clone(), bounds);
            }
            let label = if part.label.trim().is_empty() {
                part.part_id.clone()
            } else {
                part.label.trim().to_string()
            };
            viewer_assets.push(ViewerAsset {
                part_id: part.part_id.clone(),
                node_id: part.part_id.clone(),
                object_name: part.part_id.clone(),
                label: label.clone(),
                path: stl_path_str.clone(),
                format: ViewerAssetFormat::Stl,
            });
            parts.push(PartBinding {
                part_id: part.part_id.clone(),
                freecad_object_name: part.part_id.clone(),
                label,
                kind: "solid".to_string(),
                semantic_role: None,
                viewer_asset_path: Some(stl_path_str),
                viewer_node_ids: Vec::new(),
                parameter_keys: program.parameters.iter().map(|p| p.key.clone()).collect(),
                editable: true,
                bounds,
                volume: None,
                area: None,
            });
        }
    }

    let representation = match response
        .representation
        .as_deref()
        .map(str::trim)
        .map(str::to_ascii_lowercase)
        .as_deref()
    {
        Some("brep") | Some("analyticbrep") | Some("analytic_brep") => {
            GeometryRepresentation::AnalyticBrep
        }
        Some("hybrid") => GeometryRepresentation::Hybrid,
        Some("polybrep") | Some("facetedpolybrep") => GeometryRepresentation::FacetedPolyBrep,
        Some("mesh") | Some("meshnative") | Some("mesh_native") => {
            GeometryRepresentation::MeshNative
        }
        _ if model_step.is_some() => GeometryRepresentation::AnalyticBrep,
        _ => GeometryRepresentation::MeshNative,
    };

    let provenance = GeometryProvenance {
        representation,
        source_mesh_digests: Vec::new(),
        closed: None,
        boundary_or_non_manifold_edge_count: None,
    };

    let mut export_artifacts = vec![ExportArtifact {
        label: "STL".to_string(),
        format: "stl".to_string(),
        path: model_stl_str.clone(),
        role: "model".to_string(),
        geometry_provenance: Some(provenance.clone()),
    }];
    if let Some(step_path) = &model_step {
        export_artifacts.push(ExportArtifact {
            label: "STEP".to_string(),
            format: "step".to_string(),
            path: step_path.display().to_string(),
            role: "model".to_string(),
            geometry_provenance: Some(provenance.clone()),
        });
    }

    let assembly_tree = crate::contracts::build_assembly_tree(&parts, &[]);
    let drag_handles = build_parameter_drag_handles(&program, &part_bounds_map);

    let model_id = format!(
        "ext-{}-{}",
        sanitize_id(&backend.id),
        &content_hash[..12.min(content_hash.len())]
    );
    let manifest_path = work_dir.join("manifest.json");
    let manifest = ModelManifest {
        schema_version: crate::contracts::MODEL_RUNTIME_SCHEMA_VERSION,
        model_id: model_id.clone(),
        source_kind: ModelSourceKind::Generated,
        source_digest: Some(crate::project_mirror::source_digest(source)),
        core_digest: None,
        ast_schema_version: None,
        engine_kind: EngineKind::EckyIrV0,
        source_language: SourceLanguage::EckyIrV0,
        geometry_backend: GeometryBackend::EckyRust,
        document: crate::contracts::DocumentMetadata {
            document_name: format!("{} ({})", backend.label, model_id),
            document_label: backend.label.clone(),
            source_path: None,
            object_count: parts.len(),
            warnings: response.warnings,
        },
        parts,
        parameter_groups: Vec::new(),
        control_primitives: Vec::new(),
        control_relations: Vec::new(),
        control_views: Vec::new(),
        preview_views: Vec::new(),
        advisories: Vec::new(),
        selection_targets: Vec::new(),
        measurement_annotations: Vec::new(),
        tagged_anchors: BTreeMap::new(),
        feature_graph: None,
        correspondence_graph: None,
        analysis_declarations: Vec::new(),
        warnings: Vec::new(),
        enrichment_state: crate::contracts::ManifestEnrichmentState {
            status: crate::contracts::EnrichmentStatus::None,
            proposals: Vec::new(),
        },
        geometry_provenance: Some(provenance.clone()),
        component_import_origins: Vec::new(),
        component_placement_evidence: Vec::new(),
        assembly_tree,
        drag_handles,
    };
    let manifest_json = serde_json::to_string_pretty(&manifest)
        .map_err(|err| AppError::persistence(format!("Failed to serialize manifest: {err}")))?;
    fs::write(&manifest_path, manifest_json)
        .map_err(|err| AppError::persistence(err.to_string()))?;

    Ok(ArtifactBundle {
        schema_version: crate::contracts::MODEL_RUNTIME_SCHEMA_VERSION,
        model_id,
        source_kind: ModelSourceKind::Generated,
        engine_kind: EngineKind::EckyIrV0,
        source_language: SourceLanguage::EckyIrV0,
        geometry_backend: GeometryBackend::EckyRust,
        content_hash,
        artifact_version: 1,
        fcstd_path: String::new(),
        manifest_path: manifest_path.display().to_string(),
        macro_path: None,
        model_stl_path: model_stl_str,
        viewer_assets,
        edge_targets: Vec::new(),
        face_targets: Vec::new(),
        callout_anchors: Vec::new(),
        measurement_guides: Vec::new(),
        export_artifacts,
        geometry_provenance: Some(provenance),
        component_dependency_lock: None,
        component_dependency_lock_digest: None,
        component_import_origins: Vec::new(),
        component_placement_evidence: Vec::new(),
        production_pending: false,
    })
}

fn resolve_output_path(work_dir: &Path, raw: &str) -> AppResult<Option<PathBuf>> {
    use std::path::Component;
    let outside = || AppError::render("External backend output must be inside its work directory.");
    let root = work_dir
        .canonicalize()
        .map_err(|error| AppError::persistence(error.to_string()))?;
    let path = Path::new(raw.trim());
    if path
        .components()
        .any(|component| component == Component::ParentDir)
    {
        return Err(outside());
    }
    let candidate = if path.is_absolute() {
        if !path.starts_with(work_dir) && !path.starts_with(&root) {
            return Err(outside());
        }
        path.to_path_buf()
    } else {
        if path
            .components()
            .any(|component| matches!(component, Component::Prefix(_) | Component::RootDir))
        {
            return Err(outside());
        }
        root.join(path)
    };
    let resolved = match candidate.canonicalize() {
        Ok(path) => path,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(error) => return Err(AppError::persistence(error.to_string())),
    };
    if resolved == root || !resolved.starts_with(&root) {
        return Err(outside());
    }
    Ok(resolved.is_file().then_some(resolved))
}

fn sanitize_id(raw: &str) -> String {
    let cleaned: String = raw
        .chars()
        .map(|ch| {
            if ch.is_ascii_alphanumeric() || ch == '-' || ch == '_' {
                ch
            } else {
                '_'
            }
        })
        .collect();
    if cleaned.is_empty() {
        "backend".to_string()
    } else {
        cleaned
    }
}

fn compute_request_hash(
    backend_id: &str,
    source: &str,
    parameters: &DesignParams,
    tier: &str,
) -> String {
    let mut hasher = Sha256::new();
    hasher.update(b"ecky-external-backend-v1:");
    hasher.update(backend_id.as_bytes());
    hasher.update(b":");
    hasher.update(tier.as_bytes());
    hasher.update(b":");
    hasher.update(source.as_bytes());
    hasher.update(b":");
    if let Ok(params_json) = serde_json::to_vec(parameters) {
        hasher.update(params_json);
    }
    format!("{:x}", hasher.finalize())
}

/// Lightweight binary/ASCII STL bounds parser for external backend outputs.
fn read_stl_bounds(path: &Path) -> Option<ManifestBounds> {
    let bytes = fs::read(path).ok()?;
    if bytes.len() >= 84 {
        let tri_count = u32::from_le_bytes([bytes[80], bytes[81], bytes[82], bytes[83]]) as usize;
        let expected_len = 84usize.checked_add(tri_count.checked_mul(50)?)?;
        if expected_len == bytes.len() && tri_count > 0 {
            let mut min = [f64::INFINITY; 3];
            let mut max = [f64::NEG_INFINITY; 3];
            for i in 0..tri_count {
                let base = 84 + i * 50 + 12;
                for v in 0..3 {
                    let off = base + v * 12;
                    for axis in 0..3 {
                        let a = off + axis * 4;
                        let val = f32::from_le_bytes([
                            bytes[a],
                            bytes[a + 1],
                            bytes[a + 2],
                            bytes[a + 3],
                        ]) as f64;
                        if val.is_finite() {
                            min[axis] = min[axis].min(val);
                            max[axis] = max[axis].max(val);
                        }
                    }
                }
            }
            if min[0].is_finite() && max[0].is_finite() {
                return Some(ManifestBounds {
                    x_min: min[0],
                    y_min: min[1],
                    z_min: min[2],
                    x_max: max[0],
                    y_max: max[1],
                    z_max: max[2],
                });
            }
        }
    }

    // Fallback: ASCII STL
    let text = std::str::from_utf8(&bytes).ok()?;
    let mut min = [f64::INFINITY; 3];
    let mut max = [f64::NEG_INFINITY; 3];
    let mut any = false;
    for line in text.lines() {
        let trimmed = line.trim();
        if let Some(rest) = trimmed.strip_prefix("vertex ") {
            let coords: Vec<f64> = rest
                .split_whitespace()
                .filter_map(|tok| tok.parse::<f64>().ok())
                .collect();
            if coords.len() == 3 && coords.iter().all(|v| v.is_finite()) {
                for axis in 0..3 {
                    min[axis] = min[axis].min(coords[axis]);
                    max[axis] = max[axis].max(coords[axis]);
                }
                any = true;
            }
        }
    }
    any.then_some(ManifestBounds {
        x_min: min[0],
        y_min: min[1],
        z_min: min[2],
        x_max: max[0],
        y_max: max[1],
        z_max: max[2],
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::contracts::ParamValue;

    struct TestResolver {
        root: PathBuf,
    }

    impl PathResolver for TestResolver {
        fn app_config_dir(&self) -> PathBuf {
            self.root.join("config")
        }

        fn app_data_dir(&self) -> PathBuf {
            self.root.join("data")
        }

        fn resource_path(&self, _path: &str) -> Option<PathBuf> {
            None
        }
    }

    #[test]
    fn backend_output_path_stays_inside_canonical_work_dir() {
        let temp = std::env::temp_dir().join(format!("ecky-backend-path-{}", uuid::Uuid::new_v4()));
        let work = temp.join("work");
        fs::create_dir_all(&work).unwrap();
        fs::write(work.join("output.stl"), b"mesh").unwrap();
        let outside = temp.join("outside.stl");
        fs::write(&outside, b"mesh").unwrap();
        let inside = work.join("output.stl").canonicalize().unwrap();
        assert_eq!(
            resolve_output_path(&work, "output.stl").unwrap(),
            Some(inside.clone())
        );
        assert_eq!(
            resolve_output_path(&work, inside.to_str().unwrap()).unwrap(),
            Some(inside)
        );
        assert!(resolve_output_path(&work, "missing.stl").unwrap().is_none());
        assert!(resolve_output_path(&work, "../outside.stl").is_err());
        assert!(resolve_output_path(&work, outside.to_str().unwrap()).is_err());
        #[cfg(unix)]
        {
            std::os::unix::fs::symlink(outside, work.join("link.stl")).unwrap();
            assert!(resolve_output_path(&work, "link.stl").is_err());
        }
        fs::remove_dir_all(temp).unwrap();
    }

    #[test]
    fn core_program_json_contains_parameters_and_parts() {
        let source = r#"
(model
  (params (number width 20 :min 10 :max 60))
  (part body (box width 10 8)))
"#;
        let json = export_core_program_json(source).expect("export CoreProgram JSON");
        let parsed: serde_json::Value = serde_json::from_str(&json).expect("valid JSON");
        assert_eq!(parsed["schemaVersion"], CAD_BACKEND_PROTOCOL_VERSION);
        assert_eq!(parsed["coreProgram"]["parameters"][0]["key"], "width");
        assert_eq!(parsed["coreProgram"]["parts"][0]["key"], "body");
    }

    #[test]
    fn external_backend_renders_ascii_stl_and_builds_manifest_with_drag_handles() {
        let root =
            std::env::temp_dir().join(format!("ecky-ext-backend-test-{}", uuid::Uuid::new_v4()));
        fs::create_dir_all(&root).unwrap();
        let script_path = root.join("mock_backend.py");
        fs::write(
            &script_path,
            r#"import json, os, sys
args = sys.argv[1:]
if "--capabilities" in args:
    print(json.dumps({
        "schemaVersion": 1,
        "id": "mock",
        "name": "Mock Lowering",
        "version": "1.0.0",
        "supportsDisplayTier": True,
        "supportsStep": False,
        "detail": "mock test backend"
    }))
    sys.exit(0)
req_path = args[args.index("--render") + 1]
out_path = args[args.index("--out") + 1]
req = json.load(open(req_path))
w = float(req["parameters"].get("width", 20.0))
stl_path = os.path.join(req["outputDir"], "model.stl")
with open(stl_path, "w") as f:
    f.write(f"""solid body
facet normal 0 0 1
  outer loop
    vertex 0 0 0
    vertex {w} 0 0
    vertex {w} 10 8
  endloop
endfacet
endsolid body
""")
json.dump({
    "schemaVersion": 1,
    "modelStlPath": stl_path,
    "parts": [{"partId": "body", "label": "Body", "stlPath": stl_path}],
    "representation": "mesh",
    "warnings": []
}, open(out_path, "w"))
"#,
        )
        .unwrap();

        let configured = vec![CustomCadBackend {
            id: "mock".to_string(),
            label: "Mock".to_string(),
            command: "python3".to_string(),
            args: vec![script_path.display().to_string()],
            enabled: true,
        }];
        let caps = discover_external_backends(&configured);
        let mock_cap = caps.iter().find(|c| c.id == "mock").expect("mock cap");
        assert!(mock_cap.available, "{mock_cap:?}");
        assert_eq!(mock_cap.label, "Mock Lowering");
        assert!(mock_cap.supports_display_tier);

        let backend = resolve_external_backend("mock", &configured).expect("resolved");
        let source =
            "(model (params (number width 20 :min 10 :max 60)) (part body (box width 10 8)))";
        let mut params = DesignParams::new();
        params.insert("width".to_string(), ParamValue::Number(32.0));
        let resolver = TestResolver { root: root.clone() };
        let bundle = render_via_external_backend(
            &backend,
            source,
            &params,
            DirectOcctRenderTier::Production,
            &resolver,
        )
        .expect("render via mock backend");

        assert!(Path::new(&bundle.model_stl_path).is_file());
        let manifest: ModelManifest =
            serde_json::from_str(&fs::read_to_string(&bundle.manifest_path).unwrap()).unwrap();
        assert_eq!(manifest.parts.len(), 1);
        assert_eq!(manifest.parts[0].bounds.as_ref().unwrap().x_max, 32.0);
        assert!(
            manifest
                .drag_handles
                .iter()
                .any(|handle| handle.parameter_key == "width"),
            "expected drag handle for width in {:?}",
            manifest.drag_handles
        );

        let _ = fs::remove_dir_all(&root);
    }
}
