use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};

use sha2::{Digest, Sha256};

use crate::contracts::{
    AppError, AppResult, ArtifactBundle, DocumentMetadata, EngineKind, EnrichmentStatus,
    ExportArtifact, FreecadLibraryImportRequest, FreecadLibraryItem, FreecadLibrarySearchRequest,
    GeometryBackend, GeometryProvenance, GeometryRepresentation, ManifestEnrichmentState,
    ModelManifest, ModelSourceKind, PartBinding, SourceLanguage, ViewerAsset, ViewerAssetFormat,
    MODEL_RUNTIME_SCHEMA_VERSION,
};
use crate::ecky_ir::mesh_asset::{IndexedMeshAsset, MeshAssetSource};
use crate::models::PathResolver;

const SUPPORTED_EXTENSIONS: &[&str] = &["fcstd", "step", "stp", "stl", "obj", "3mf", "brep", "brp"];
const CAD_IMPORTABLE_EXTENSIONS: &[&str] = &["step", "stp", "fcstd"];
const MESH_IMPORTABLE_EXTENSIONS: &[&str] = &["stl", "obj", "3mf"];
const MODEL_RUNTIME_ROOT: &str = "model-runtime";
const IMPORTED_MESH_ARTIFACT_DIR: &str = "imported-mesh";
const GENERATED_CAPTURE_ARTIFACT_DIR: &str = "generated-capture";
const BUNDLE_FILE_NAME: &str = "bundle.json";
const MANIFEST_FILE_NAME: &str = "manifest.json";

#[derive(Debug, Default)]
struct ItemGroup {
    paths_by_format: BTreeMap<String, PathBuf>,
}

pub fn search_freecad_library(
    request: &FreecadLibrarySearchRequest,
    configured_roots: &[String],
) -> AppResult<Vec<FreecadLibraryItem>> {
    let roots = resolve_roots(&request.roots, configured_roots)?;
    let query_tokens = tokenize(&request.query);
    let limit = request.limit.unwrap_or(80).clamp(1, 500) as usize;
    let offset = request.offset as usize;
    let mut items = Vec::new();

    for root in roots {
        let groups = scan_groups(&root)?;
        for (group_key, group) in groups {
            if !request.include_architecture && is_architecture_path(&group_key) {
                continue;
            }
            let Some(item) = build_item(&root, &group_key, group)? else {
                continue;
            };
            if matches_query(&item, &query_tokens) {
                items.push(item);
            }
        }
    }

    items.sort_by(|a, b| {
        score_item(b, &query_tokens)
            .cmp(&score_item(a, &query_tokens))
            .then_with(|| a.category_path.cmp(&b.category_path))
            .then_with(|| a.name.cmp(&b.name))
    });
    Ok(items.into_iter().skip(offset).take(limit).collect())
}

pub fn import_path_from_request(
    request: &FreecadLibraryImportRequest,
    configured_roots: &[String],
) -> AppResult<PathBuf> {
    let requested_path = Path::new(&request.item.import_path);
    if requested_path
        .components()
        .any(|component| component == std::path::Component::ParentDir)
    {
        return Err(AppError::validation(
            "FreeCAD library import path contains traversal.",
        ));
    }
    let path = requested_path
        .canonicalize()
        .ok()
        .filter(|path| path.is_file())
        .ok_or_else(|| {
            AppError::not_found(format!(
                "FreeCAD library part '{}' was not found.",
                request.item.name
            ))
        })?;
    if !configured_roots.is_empty() && !path_is_in_configured_roots(&path, configured_roots) {
        return Err(AppError::validation(
            "FreeCAD library import is outside the configured library folders.",
        ));
    }
    let ext = extension_key(&path).ok_or_else(|| {
        AppError::validation(format!(
            "FreeCAD library part '{}' has no importable extension.",
            path.display()
        ))
    })?;
    if !CAD_IMPORTABLE_EXTENSIONS.contains(&ext.as_str())
        && !MESH_IMPORTABLE_EXTENSIONS.contains(&ext.as_str())
    {
        return Err(AppError::validation(format!(
            "FreeCAD library part '{}' uses '{}', but only FCStd, STEP, STL, OBJ, and 3MF imports are supported.",
            request.item.name, ext
        )));
    }
    Ok(path)
}

pub(crate) fn import_library_mesh(
    source_path: &Path,
    name: &str,
    app: &dyn PathResolver,
) -> AppResult<ArtifactBundle> {
    let ext = extension_key(source_path).ok_or_else(|| {
        AppError::validation(format!(
            "FreeCAD library mesh '{}' has no importable extension.",
            source_path.display()
        ))
    })?;
    if !MESH_IMPORTABLE_EXTENSIONS.contains(&ext.as_str()) {
        return Err(AppError::validation(format!(
            "FreeCAD library part '{}' is a CAD import, not a mesh import.",
            source_path.display()
        )));
    }

    let source_bytes =
        fs::read(source_path).map_err(|err| AppError::persistence(err.to_string()))?;
    let content_hash = digest_segments([source_bytes.as_slice()]);
    let label = if name.trim().is_empty() {
        source_path
            .file_stem()
            .and_then(|stem| stem.to_str())
            .map(humanize_name)
            .unwrap_or_else(|| "Imported Mesh".to_string())
    } else {
        name.to_string()
    };
    let warning = "Imported mesh models are reference-only; CAD booleans and topology selectors are unavailable.".to_string();
    let (bundle, _) = persist_mesh_runtime(
        source_path,
        &ext,
        &content_hash,
        format!("imported-mesh-{}", short_digest(&content_hash)),
        IMPORTED_MESH_ARTIFACT_DIR,
        ModelSourceKind::ImportedMesh,
        label,
        warning,
        None,
        None,
        app,
    )?;
    Ok(bundle)
}

#[allow(clippy::too_many_arguments)]
fn persist_mesh_runtime(
    source_path: &Path,
    ext: &str,
    content_hash: &str,
    model_id: String,
    artifact_dir: &str,
    source_kind: ModelSourceKind,
    label: String,
    warning: String,
    source_digest: Option<String>,
    provenance: Option<GeometryProvenance>,
    app: &dyn PathResolver,
) -> AppResult<(ArtifactBundle, ModelManifest)> {
    let bundle_dir = app
        .app_data_dir()
        .join(MODEL_RUNTIME_ROOT)
        .join(artifact_dir)
        .join(&model_id);
    fs::create_dir_all(&bundle_dir).map_err(|err| AppError::persistence(err.to_string()))?;

    let mesh_file_name = format!("source.{}", ext);
    let mesh_path = bundle_dir.join(mesh_file_name);
    if !mesh_path.exists() {
        fs::copy(source_path, &mesh_path).map_err(|err| {
            AppError::persistence(format!(
                "Failed to persist imported mesh '{}': {}",
                source_path.display(),
                err
            ))
        })?;
    }

    let manifest_path = bundle_dir.join(MANIFEST_FILE_NAME);
    let bundle_path = bundle_dir.join(BUNDLE_FILE_NAME);
    let mesh_path_string = path_to_string(&mesh_path)?;
    let part_id = "mesh-body".to_string();
    let manifest = ModelManifest {
        geometry_provenance: provenance.clone(),
        component_import_origins: Vec::new(),
        component_placement_evidence: Vec::new(),
        schema_version: MODEL_RUNTIME_SCHEMA_VERSION,
        model_id: model_id.clone(),
        source_kind: source_kind.clone(),
        source_digest,
        core_digest: None,
        ast_schema_version: None,
        engine_kind: EngineKind::EckyIrV0,
        source_language: SourceLanguage::EckyIrV0,
        geometry_backend: GeometryBackend::EckyRust,
        document: DocumentMetadata {
            document_name: label.clone(),
            document_label: label.clone(),
            source_path: Some(path_to_string(source_path)?),
            object_count: 1,
            warnings: vec![warning.clone()],
        },
        parts: vec![PartBinding {
            part_id: part_id.clone(),
            freecad_object_name: label.clone(),
            label: label.clone(),
            kind: "mesh".to_string(),
            semantic_role: Some("mesh-reference".to_string()),
            viewer_asset_path: Some(mesh_path_string.clone()),
            viewer_node_ids: vec![part_id.clone()],
            parameter_keys: Vec::new(),
            editable: false,
            bounds: None,
            volume: None,
            area: None,
        }],
        parameter_groups: Vec::new(),
        control_primitives: Vec::new(),
        control_relations: Vec::new(),
        control_views: Vec::new(),
        preview_views: Vec::new(),
        advisories: Vec::new(),
        selection_targets: Vec::new(),
        measurement_annotations: Vec::new(),
        tagged_anchors: std::collections::BTreeMap::new(),
        feature_graph: None,
        correspondence_graph: None,
        analysis_declarations: Vec::new(),
        warnings: vec![warning],
        enrichment_state: ManifestEnrichmentState {
            status: EnrichmentStatus::None,
            proposals: Vec::new(),
        },

        assembly_tree: Vec::new(),
        drag_handles: Vec::new(),
    };
    let viewer_asset = ViewerAsset {
        part_id: part_id.clone(),
        node_id: part_id,
        object_name: label.clone(),
        label,
        path: mesh_path_string.clone(),
        format: viewer_asset_format(&ext)?,
    };
    let bundle = ArtifactBundle {
        geometry_provenance: provenance.clone(),
        component_dependency_lock: None,
        component_dependency_lock_digest: None,
        component_import_origins: Vec::new(),
        component_placement_evidence: Vec::new(),
        schema_version: MODEL_RUNTIME_SCHEMA_VERSION,
        model_id,
        source_kind,
        engine_kind: EngineKind::EckyIrV0,
        source_language: SourceLanguage::EckyIrV0,
        geometry_backend: GeometryBackend::EckyRust,
        content_hash: content_hash.to_string(),
        artifact_version: 1,
        fcstd_path: String::new(),
        manifest_path: path_to_string(&manifest_path)?,
        macro_path: None,
        model_stl_path: if ext == "stl" {
            mesh_path_string.clone()
        } else {
            String::new()
        },
        viewer_assets: vec![viewer_asset],
        edge_targets: Vec::new(),
        face_targets: Vec::new(),
        callout_anchors: Vec::new(),
        measurement_guides: Vec::new(),
        export_artifacts: vec![ExportArtifact {
            geometry_provenance: provenance.clone(),
            label: "Source mesh".to_string(),
            format: ext.to_string(),
            path: mesh_path_string,
            role: "source".to_string(),
        }],

        production_pending: false,
    };
    crate::contracts::validate_model_runtime_bundle(&manifest, &bundle)?;
    write_json(&manifest_path, &manifest)?;
    write_json(&bundle_path, &bundle)?;
    Ok((bundle, manifest))
}

pub fn import_generated_capture_mesh(
    source_path: &Path,
    label: &str,
    session_id: &str,
    app: &dyn PathResolver,
) -> AppResult<crate::contracts::CapturePreparedPreview> {
    let source_bytes =
        fs::read(source_path).map_err(|error| AppError::persistence(error.to_string()))?;
    let content_hash = digest_segments([source_bytes.as_slice()]);
    let indexed = IndexedMeshAsset::from_stl(
        MeshAssetSource::Generated {
            provider: "apple-object-capture".into(),
            model: Some(session_id.into()),
        },
        source_path,
    )?;
    let topology = indexed.topology();
    let provenance = GeometryProvenance {
        representation: GeometryRepresentation::MeshNative,
        source_mesh_digests: vec![indexed.content_digest().to_string()],
        closed: Some(topology.closed),
        boundary_or_non_manifold_edge_count: Some(
            (topology.boundary_edge_count + topology.non_manifold_edge_count) as u64,
        ),
    };
    let identity = digest_segments([content_hash.as_bytes(), session_id.as_bytes()]);
    let warning =
        "Photogrammetry mesh dimensions are approximate; verify critical sizes with calipers."
            .to_string();
    let (bundle, manifest) = persist_mesh_runtime(
        source_path,
        "stl",
        &content_hash,
        format!("generated-capture-{}", short_digest(&identity)),
        GENERATED_CAPTURE_ARTIFACT_DIR,
        ModelSourceKind::Generated,
        label.to_string(),
        warning,
        Some(indexed.content_digest().to_string()),
        Some(provenance),
        app,
    )?;
    Ok(crate::contracts::CapturePreparedPreview {
        artifact_bundle: bundle,
        model_manifest: manifest,
    })
}

fn path_is_in_configured_roots(path: &Path, configured_roots: &[String]) -> bool {
    configured_roots
        .iter()
        .filter(|root| !root.trim().is_empty())
        .filter_map(|root| Path::new(root.trim()).canonicalize().ok())
        .any(|root| root.is_dir() && path.starts_with(root))
}

fn resolve_roots(request_roots: &[String], configured_roots: &[String]) -> AppResult<Vec<PathBuf>> {
    if configured_roots.is_empty() {
        return Err(AppError::validation(
            "No FreeCAD library folder configured. Pick a local FreeCAD-library folder first.",
        ));
    }
    let roots = if request_roots.is_empty() {
        configured_roots
    } else {
        request_roots
    };
    roots
        .iter()
        .map(|root| {
            let path = Path::new(root.trim())
                .canonicalize()
                .ok()
                .filter(|path| path.is_dir())
                .ok_or_else(|| {
                    AppError::validation(format!(
                        "FreeCAD library root '{root}' is not an existing directory."
                    ))
                })?;
            if !request_roots.is_empty() && !path_is_in_configured_roots(&path, configured_roots) {
                return Err(AppError::validation(
                    "FreeCAD library search root is outside the configured library folders.",
                ));
            }
            Ok(path)
        })
        .collect()
}

fn scan_groups(root: &Path) -> AppResult<BTreeMap<String, ItemGroup>> {
    let mut groups = BTreeMap::<String, ItemGroup>::new();
    scan_dir(root, root, &mut groups)?;
    Ok(groups)
}

fn scan_dir(root: &Path, dir: &Path, groups: &mut BTreeMap<String, ItemGroup>) -> AppResult<()> {
    let entries = fs::read_dir(dir).map_err(|err| {
        AppError::persistence(format!(
            "Failed to read FreeCAD library folder '{}': {}",
            dir.display(),
            err
        ))
    })?;
    for entry in entries {
        let entry = entry.map_err(|err| AppError::persistence(err.to_string()))?;
        let path = entry.path();
        let file_name = entry.file_name();
        let file_name = file_name.to_string_lossy();
        if file_name.starts_with('.') || file_name == "thumbnails" {
            continue;
        }
        let file_type = entry
            .file_type()
            .map_err(|error| AppError::persistence(error.to_string()))?;
        if file_type.is_dir() {
            scan_dir(root, &path, groups)?;
            continue;
        }
        if !file_type.is_file() {
            continue;
        }
        let Some(ext) = extension_key(&path) else {
            continue;
        };
        if !SUPPORTED_EXTENSIONS.contains(&ext.as_str()) {
            continue;
        }
        let Some(stem) = path.file_stem().and_then(|stem| stem.to_str()) else {
            continue;
        };
        let Some(parent) = path.parent() else {
            continue;
        };
        let relative_parent = parent.strip_prefix(root).unwrap_or(parent);
        let key_path = relative_parent.join(stem);
        let key = normalize_relative_path(&key_path);
        groups
            .entry(key)
            .or_default()
            .paths_by_format
            .insert(ext, path);
    }
    Ok(())
}

fn build_item(root: &Path, key: &str, group: ItemGroup) -> AppResult<Option<FreecadLibraryItem>> {
    let preferred_format = preferred_format(&group.paths_by_format);
    if preferred_format.is_empty() {
        return Ok(None);
    }
    let import_path = group
        .paths_by_format
        .get(&preferred_format)
        .ok_or_else(|| {
            AppError::internal("Preferred FreeCAD library format missing from scanned group.")
        })?;
    let relative_import_path = import_path.strip_prefix(root).unwrap_or(import_path);
    let key_path = Path::new(key);
    let name = key_path
        .file_name()
        .and_then(|name| name.to_str())
        .map(humanize_name)
        .unwrap_or_else(|| key.to_string());
    let category_path = key_path
        .parent()
        .map(category_label)
        .filter(|value| !value.is_empty())
        .unwrap_or_else(|| "Uncategorized".to_string());
    let formats = group.paths_by_format.keys().cloned().collect::<Vec<_>>();
    let preview_path = thumbnail_path(root, &group.paths_by_format);
    let tags = tags_for_item(key, &formats);

    Ok(Some(FreecadLibraryItem {
        id: key.to_string(),
        name,
        category_path,
        root_path: path_to_string(root)?,
        relative_path: normalize_relative_path(relative_import_path),
        formats,
        preferred_format,
        import_path: path_to_string(import_path)?,
        preview_path,
        tags,
    }))
}

fn preferred_format(paths_by_format: &BTreeMap<String, PathBuf>) -> String {
    for ext in CAD_IMPORTABLE_EXTENSIONS {
        if paths_by_format.contains_key(*ext) {
            return (*ext).to_string();
        }
    }
    for ext in MESH_IMPORTABLE_EXTENSIONS {
        if paths_by_format.contains_key(*ext) {
            return (*ext).to_string();
        }
    }
    paths_by_format.keys().next().cloned().unwrap_or_default()
}

fn thumbnail_path(root: &Path, paths_by_format: &BTreeMap<String, PathBuf>) -> Option<String> {
    let fcstd_path = paths_by_format.get("fcstd")?;
    let stem = fcstd_path.file_stem()?.to_str()?;
    let parent_preview = fcstd_path.with_file_name(format!("{stem}.png"));
    let library_preview = root.join("thumbnails").join(format!("{stem}.png"));
    [parent_preview, library_preview]
        .into_iter()
        .filter_map(|path| path.canonicalize().ok())
        .find(|path| path.starts_with(root) && path.is_file())
        .map(|path| path.to_string_lossy().into_owned())
}

fn tags_for_item(key: &str, formats: &[String]) -> Vec<String> {
    let lower = key.to_ascii_lowercase();
    let mut tags = BTreeSet::new();
    if lower.contains("architectural") || lower.contains("doors") || lower.contains("windows") {
        tags.insert("architecture".to_string());
    }
    if lower.contains("electronic") || lower.contains("electrical") {
        tags.insert("electronics".to_string());
    }
    if lower.contains("mechanical") {
        tags.insert("mechanical".to_string());
    }
    if lower.contains("bearing")
        || lower.contains("fastener")
        || lower.contains("screw")
        || lower.contains("bolt")
        || lower.contains("nut")
    {
        tags.insert("hardware".to_string());
        tags.insert("reference".to_string());
    }
    if formats
        .iter()
        .all(|format| MESH_IMPORTABLE_EXTENSIONS.contains(&format.as_str()))
    {
        tags.insert("meshOnly".to_string());
    }
    if formats.iter().any(|format| {
        format == "stl" || format == "obj" || format == "3mf" || format == "step" || format == "stp"
    }) {
        tags.insert("printableCandidate".to_string());
    }
    tags.into_iter().collect()
}

fn matches_query(item: &FreecadLibraryItem, query_tokens: &[String]) -> bool {
    if query_tokens.is_empty() {
        return true;
    }
    let haystack = format!(
        "{} {} {} {} {}",
        item.name,
        item.category_path,
        item.relative_path,
        item.formats.join(" "),
        item.tags.join(" ")
    )
    .to_ascii_lowercase();
    query_tokens.iter().all(|token| haystack.contains(token))
}

fn score_item(item: &FreecadLibraryItem, query_tokens: &[String]) -> i32 {
    let name = item.name.to_ascii_lowercase();
    let path = item.relative_path.to_ascii_lowercase();
    let mut score = 0;
    for token in query_tokens {
        if name == *token {
            score += 50;
        } else if name.contains(token) {
            score += 20;
        } else if path.contains(token) {
            score += 5;
        }
    }
    if item
        .formats
        .iter()
        .any(|format| format == "step" || format == "stp")
    {
        score += 4;
    }
    if item.formats.iter().any(|format| format == "fcstd") {
        score += 2;
    }
    score
}

fn tokenize(query: &str) -> Vec<String> {
    query
        .split(|ch: char| !ch.is_alphanumeric())
        .map(str::trim)
        .filter(|token| !token.is_empty())
        .map(|token| token.to_ascii_lowercase())
        .collect()
}

fn is_architecture_path(path: &str) -> bool {
    let lower = path.to_ascii_lowercase();
    lower.contains("architectural parts") || lower.contains("doors_windows")
}

fn extension_key(path: &Path) -> Option<String> {
    path.extension()
        .and_then(|ext| ext.to_str())
        .map(|ext| ext.to_ascii_lowercase())
        .map(|ext| {
            if ext == "fcstd" {
                "fcstd".to_string()
            } else {
                ext
            }
        })
}

fn humanize_name(name: &str) -> String {
    name.replace(['_', '-'], " ")
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}

fn category_label(path: &Path) -> String {
    path.components()
        .filter_map(|component| component.as_os_str().to_str())
        .filter(|component| !component.is_empty())
        .collect::<Vec<_>>()
        .join(" / ")
}

fn normalize_relative_path(path: impl AsRef<Path>) -> String {
    path.as_ref().to_string_lossy().replace('\\', "/")
}

fn path_to_string(path: &Path) -> AppResult<String> {
    path.to_str()
        .map(|value| value.to_string())
        .ok_or_else(|| AppError::internal(format!("Invalid UTF-8 path '{}'.", path.display())))
}

fn viewer_asset_format(ext: &str) -> AppResult<ViewerAssetFormat> {
    match ext {
        "stl" => Ok(ViewerAssetFormat::Stl),
        "obj" => Ok(ViewerAssetFormat::Obj),
        "3mf" => Ok(ViewerAssetFormat::ThreeMf),
        other => Err(AppError::validation(format!(
            "Unsupported mesh viewer format '{}'.",
            other
        ))),
    }
}

fn digest_segments<const N: usize>(segments: [&[u8]; N]) -> String {
    let mut hasher = Sha256::new();
    for segment in segments {
        hasher.update(segment);
    }
    format!("{:x}", hasher.finalize())
}

fn short_digest(digest: &str) -> &str {
    &digest[..12]
}

fn write_json<T: serde::Serialize>(path: &Path, value: &T) -> AppResult<()> {
    let data = serde_json::to_string_pretty(value)
        .map_err(|err| AppError::persistence(err.to_string()))?;
    fs::write(path, data).map_err(|err| {
        AppError::persistence(format!("Failed to write '{}': {}", path.display(), err))
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{SystemTime, UNIX_EPOCH};

    struct TestResolver {
        root: PathBuf,
    }

    impl PathResolver for TestResolver {
        fn app_config_dir(&self) -> PathBuf {
            self.root.clone()
        }

        fn app_data_dir(&self) -> PathBuf {
            self.root.clone()
        }

        fn resource_path(&self, _path: &str) -> Option<PathBuf> {
            None
        }
    }

    fn temp_root(name: &str) -> PathBuf {
        let nonce = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        std::env::temp_dir().join(format!("ecky-freecad-library-{name}-{nonce}"))
    }

    #[test]
    fn freecad_library_rejects_unauthorized_search_and_import_paths() {
        let root = temp_root("root-policy");
        let library = root.join("library");
        let outside = root.join("library-other");
        fs::create_dir_all(&library).unwrap();
        fs::create_dir_all(&outside).unwrap();
        fs::write(library.join("part.step"), b"step").unwrap();
        let outside_part = outside.join("private.step");
        fs::write(&outside_part, b"step").unwrap();
        let configured = vec![library.display().to_string()];
        let mut search = FreecadLibrarySearchRequest {
            query: String::new(),
            roots: configured.clone(),
            limit: None,
            offset: 0,
            include_architecture: true,
        };
        let item = search_freecad_library(&search, &configured)
            .unwrap()
            .remove(0);
        assert!(search_freecad_library(&search, &[]).is_err());
        let mut import = FreecadLibraryImportRequest {
            item,
            thread_id: None,
            title: None,
        };
        assert!(import_path_from_request(&import, &configured).is_ok());
        search.roots = vec![outside.display().to_string()];
        assert!(search_freecad_library(&search, &configured).is_err());
        import.item.import_path = outside_part.display().to_string();
        assert!(import_path_from_request(&import, &configured).is_err());
        #[cfg(unix)]
        {
            let link = library.join("link");
            std::os::unix::fs::symlink(&outside, &link).unwrap();
            search.roots = vec![link.display().to_string()];
            assert!(search_freecad_library(&search, &configured).is_err());
            search.roots.clear();
            assert_eq!(
                search_freecad_library(&search, &configured).unwrap().len(),
                1
            );
            import.item.import_path = link.join("private.step").display().to_string();
            assert!(import_path_from_request(&import, &configured).is_err());
        }
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn search_groups_formats_and_prefers_step_import() {
        let root = temp_root("formats");
        let dir = root.join("Mechanical Parts").join("Bearings");
        fs::create_dir_all(&dir).unwrap();
        fs::write(dir.join("608.FCStd"), b"fcstd").unwrap();
        fs::write(dir.join("608.step"), b"step").unwrap();
        fs::write(dir.join("608.stl"), b"stl").unwrap();

        let request = FreecadLibrarySearchRequest {
            query: "608 bearing".to_string(),
            roots: vec![root.to_string_lossy().to_string()],
            limit: Some(10),
            offset: 0,
            include_architecture: false,
        };
        let items = search_freecad_library(&request, &request.roots).unwrap();
        assert_eq!(items.len(), 1);
        assert_eq!(items[0].preferred_format, "step");
        assert!(items[0].formats.contains(&"fcstd".to_string()));
        assert!(items[0].tags.contains(&"hardware".to_string()));

        let _ = fs::remove_dir_all(root);
    }

    #[test]
    fn search_pages_all_nested_models_without_a_fixed_catalog_cap() {
        let root = temp_root("pagination");
        let dir = root.join("Mechanical Parts").join("Fasteners");
        fs::create_dir_all(&dir).unwrap();
        for index in 0..125 {
            fs::write(dir.join(format!("Part-{index:03}.step")), b"step").unwrap();
        }

        let request = |offset| FreecadLibrarySearchRequest {
            query: String::new(),
            roots: vec![root.to_string_lossy().to_string()],
            limit: Some(50),
            offset,
            include_architecture: false,
        };
        let first = search_freecad_library(&request(0), &request(0).roots).unwrap();
        let second = search_freecad_library(&request(50), &request(50).roots).unwrap();
        let third = search_freecad_library(&request(100), &request(100).roots).unwrap();

        assert_eq!((first.len(), second.len(), third.len()), (50, 50, 25));
        let ids = first
            .iter()
            .chain(&second)
            .chain(&third)
            .map(|item| item.id.as_str())
            .collect::<BTreeSet<_>>();
        assert_eq!(ids.len(), 125);

        let _ = fs::remove_dir_all(root);
    }

    #[test]
    fn search_hides_architecture_by_default() {
        let root = temp_root("architecture");
        let dir = root.join("Architectural Parts").join("Doors");
        fs::create_dir_all(&dir).unwrap();
        fs::write(dir.join("Door.FCStd"), b"fcstd").unwrap();

        let request = FreecadLibrarySearchRequest {
            query: "door".to_string(),
            roots: vec![root.to_string_lossy().to_string()],
            limit: Some(10),
            offset: 0,
            include_architecture: false,
        };
        assert!(search_freecad_library(&request, &request.roots)
            .unwrap()
            .is_empty());

        let request = FreecadLibrarySearchRequest {
            include_architecture: true,
            ..request
        };
        assert_eq!(
            search_freecad_library(&request, &request.roots)
                .unwrap()
                .len(),
            1
        );

        let _ = fs::remove_dir_all(root);
    }

    #[test]
    fn search_marks_stl_obj_and_3mf_as_mesh_only_imports() {
        let root = temp_root("mesh");
        let dir = root.join("Printable");
        fs::create_dir_all(&dir).unwrap();
        fs::write(dir.join("Fan Guard.stl"), b"solid fan\nendsolid fan\n").unwrap();
        fs::write(dir.join("Cable Clip.obj"), b"o clip\n").unwrap();
        fs::write(dir.join("Case.3mf"), b"PK").unwrap();

        let request = FreecadLibrarySearchRequest {
            query: "printable".to_string(),
            roots: vec![root.to_string_lossy().to_string()],
            limit: Some(10),
            offset: 0,
            include_architecture: false,
        };
        let items = search_freecad_library(&request, &request.roots).unwrap();
        assert_eq!(items.len(), 3);
        assert!(items
            .iter()
            .all(|item| item.tags.contains(&"meshOnly".to_string())));
        assert!(items
            .iter()
            .any(|item| item.preferred_format == "stl" && item.name == "Fan Guard"));
        assert!(items.iter().any(|item| item.preferred_format == "obj"));
        assert!(items.iter().any(|item| item.preferred_format == "3mf"));

        let _ = fs::remove_dir_all(root);
    }

    #[test]
    fn import_mesh_from_request_persists_runtime_bundle_without_freecad() {
        let root = temp_root("mesh-import-source");
        let app_root = temp_root("mesh-import-app");
        let dir = root.join("Printable");
        fs::create_dir_all(&dir).unwrap();
        let mesh_path = dir.join("Fan Guard.stl");
        fs::write(&mesh_path, b"solid fan\nendsolid fan\n").unwrap();

        let request = FreecadLibrarySearchRequest {
            query: "fan".to_string(),
            roots: vec![root.to_string_lossy().to_string()],
            limit: Some(10),
            offset: 0,
            include_architecture: false,
        };
        let item = search_freecad_library(&request, &request.roots)
            .unwrap()
            .remove(0);
        let path = import_path_from_request(
            &FreecadLibraryImportRequest {
                item,
                thread_id: None,
                title: None,
            },
            &request.roots,
        )
        .unwrap();
        let bundle = import_library_mesh(
            &path,
            "Fan Guard",
            &TestResolver {
                root: app_root.clone(),
            },
        )
        .unwrap();

        assert_eq!(bundle.source_kind, ModelSourceKind::ImportedMesh);
        assert_eq!(bundle.geometry_backend, GeometryBackend::EckyRust);
        assert_eq!(bundle.viewer_assets[0].format, ViewerAssetFormat::Stl);
        assert!(Path::new(&bundle.viewer_assets[0].path).exists());
        assert!(Path::new(&bundle.manifest_path).exists());

        let _ = fs::remove_dir_all(root);
        let _ = fs::remove_dir_all(app_root);
    }

    #[test]
    fn generated_capture_mesh_preserves_mesh_provenance_and_accuracy_warning() {
        let root = temp_root("capture-generated");
        let app_root = temp_root("capture-generated-app");
        fs::create_dir_all(&root).unwrap();
        let mesh_path = root.join("model.stl");
        fs::write(&mesh_path, b"solid capture\nfacet normal 0 0 1\nouter loop\nvertex 0 0 0\nvertex 1 0 0\nvertex 0 1 0\nendloop\nendfacet\nendsolid capture\n").unwrap();

        let prepared = import_generated_capture_mesh(
            &mesh_path,
            "Capture test",
            "session-test",
            &TestResolver {
                root: app_root.clone(),
            },
        )
        .unwrap();

        assert_eq!(
            prepared.artifact_bundle.source_kind,
            ModelSourceKind::Generated
        );
        assert!(prepared
            .artifact_bundle
            .manifest_path
            .contains("generated-capture"));
        assert!(!app_root
            .join(MODEL_RUNTIME_ROOT)
            .join(IMPORTED_MESH_ARTIFACT_DIR)
            .exists());
        assert_eq!(
            prepared.model_manifest.source_kind,
            ModelSourceKind::Generated
        );
        assert_eq!(
            prepared
                .model_manifest
                .geometry_provenance
                .as_ref()
                .unwrap()
                .representation,
            GeometryRepresentation::MeshNative
        );
        assert!(prepared
            .model_manifest
            .warnings
            .iter()
            .any(|warning| warning.contains("Photogrammetry")));
        let _ = fs::remove_dir_all(root);
        let _ = fs::remove_dir_all(app_root);
    }
}
