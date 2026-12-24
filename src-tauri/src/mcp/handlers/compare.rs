use crate::contracts::{AppError, AppErrorCode, AppResult};
use crate::freecad::resolve_resource_path;
use crate::mcp::contracts::{CompareModelsRequest, CompareModelsResponse};
use crate::models::PathResolver;
use std::path::{Path, PathBuf};
use std::time::Duration;

pub async fn handle_compare_models(
    app: &dyn PathResolver,
    req: CompareModelsRequest,
) -> AppResult<CompareModelsResponse> {
    let script_path = resolve_resource_path(
        app,
        "server/compare_metric.py",
        &["../server/compare_metric.py", "server/compare_metric.py"],
    )?;

    let runtime = tokio::runtime::Handle::current();
    let output = tokio::task::spawn_blocking(move || {
        let reference = canonical_mesh_path(&req.ref_path)?;
        let generated = canonical_mesh_path(&req.gen_path)?;
        let mut command = std::process::Command::new("python3");
        command.arg(script_path).arg(reference).arg(generated);
        runtime
            .block_on(crate::services::subprocess::output_with_timeout(
                command,
                Duration::from_secs(30),
            ))
            .map_err(|error| {
                AppError::internal(format!("Failed to execute comparison script: {error}"))
            })
    })
    .await
    .map_err(|error| AppError::internal(format!("Comparison task failed: {error}")))??;

    let stdout = String::from_utf8_lossy(&output.stdout);
    let stderr = String::from_utf8_lossy(&output.stderr);

    if !output.status.success() {
        return Err(AppError::new(
            AppErrorCode::Internal,
            format!("Comparison script failed: {}\n{}", stdout, stderr),
        ));
    }

    let mut ref_vol = 0.0;
    let mut gen_vol = 0.0;
    let mut vol_diff = 0.0;
    let mut bb_err = 0.0;
    let mut status = "UNKNOWN".to_string();

    for line in stdout.lines() {
        if line.starts_with("Reference Volume:") {
            ref_vol = parse_metric(line);
        } else if line.starts_with("Generated Volume:") {
            gen_vol = parse_metric(line);
        } else if line.starts_with("Volume Difference:") {
            vol_diff = parse_metric(line);
        } else if line.starts_with("Bounding Box Match Error:") {
            bb_err = parse_metric(line);
        } else if line.starts_with("Status:") {
            status = line
                .strip_prefix("Status: ")
                .unwrap_or(line)
                .trim()
                .to_string();
        }
    }

    Ok(CompareModelsResponse {
        reference_volume: ref_vol,
        generated_volume: gen_vol,
        volume_difference_percent: vol_diff,
        bounding_box_match_error: bb_err,
        status,
        details: stdout.into_owned(),
    })
}

fn canonical_mesh_path(raw: &str) -> AppResult<PathBuf> {
    let path = Path::new(raw).canonicalize().map_err(|error| {
        AppError::validation(format!("Cannot resolve comparison mesh: {error}"))
    })?;
    let extension = path
        .extension()
        .and_then(|ext| ext.to_str())
        .map(str::to_ascii_lowercase);
    if !path.is_file()
        || !matches!(
            extension.as_deref(),
            Some("stl" | "obj" | "3mf" | "ply" | "glb")
        )
    {
        return Err(AppError::validation(
            "Comparison input must be an existing mesh file.",
        ));
    }
    Ok(path)
}

#[test]
fn compare_models_only_accepts_existing_mesh_files() {
    let root = std::env::temp_dir().join(format!("ecky-compare-path-{}", uuid::Uuid::new_v4()));
    std::fs::create_dir(&root).unwrap();
    let mesh = root.join("model.GLB");
    let other = root.join("private.json");
    std::fs::write(&mesh, b"mesh").unwrap();
    std::fs::write(&other, b"{}").unwrap();
    assert_eq!(
        canonical_mesh_path(mesh.to_str().unwrap()).unwrap(),
        mesh.canonicalize().unwrap()
    );
    for path in [other, root.join("missing.stl"), root.clone()] {
        assert!(canonical_mesh_path(path.to_str().unwrap()).is_err());
    }
    std::fs::remove_dir_all(root).unwrap();
}

fn parse_metric(line: &str) -> f64 {
    line.split(':')
        .nth(1)
        .and_then(|s| s.split_whitespace().next())
        .and_then(|s| s.parse().ok())
        .unwrap_or(0.0)
}
