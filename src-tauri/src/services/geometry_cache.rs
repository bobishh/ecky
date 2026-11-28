use std::collections::HashMap;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

use rusqlite::Connection;

use crate::contracts::{validate_model_runtime_bundle, AppError, AppResult};
use crate::db;
use crate::models::{AppState, PathResolver};

const DEFAULT_GEOMETRY_CACHE_GIB: u32 = 8;
const UNPUBLISHED_GRACE_PERIOD: Duration = Duration::from_secs(24 * 60 * 60);

#[derive(Default)]
struct Candidate {
    folder: Option<PathBuf>,
    message_ids: Vec<String>,
    bytes: u64,
    last_used: Option<SystemTime>,
}

fn record_access(candidate: &mut Candidate, time: Option<SystemTime>) {
    candidate.last_used = candidate.last_used.max(time);
}

fn folder_bytes(path: &Path) -> io::Result<u64> {
    let mut bytes = 0u64;
    for entry in fs::read_dir(path)? {
        let entry = entry?;
        let kind = entry.file_type()?;
        if kind.is_dir() {
            bytes = bytes.saturating_add(folder_bytes(&entry.path())?);
        } else if kind.is_file() {
            bytes = bytes.saturating_add(entry.metadata()?.len());
        }
    }
    Ok(bytes)
}

fn read_dirs(root: &Path) -> io::Result<Vec<fs::DirEntry>> {
    match fs::symlink_metadata(root) {
        Ok(metadata) if metadata.is_dir() => fs::read_dir(root)?.collect(),
        Ok(_) => Err(io::Error::other("Geometry cache root must be a directory.")),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(Vec::new()),
        Err(error) => Err(error),
    }
}

/// Recent unreferenced outputs may be waiting for their version transaction.
fn stale_unpublished_bundle(name: &str, modified: Option<SystemTime>) -> bool {
    name.strip_prefix("generated-direct-occt-")
        .is_some_and(|hash| hash.len() == 12 && hash.bytes().all(|byte| byte.is_ascii_hexdigit()))
        && modified
            .and_then(|time| time.elapsed().ok())
            .is_some_and(|age| age >= UNPUBLISHED_GRACE_PERIOD)
}

pub(crate) fn trim(
    conn: &Connection,
    runtime_root: &Path,
    budget: u64,
    current_model_id: Option<&str>,
) -> AppResult<()> {
    let (historical, mut protected) =
        db::historical_geometry(conn).map_err(|error| AppError::persistence(error.to_string()))?;
    protected.extend(current_model_id.map(str::to_owned));
    let mut candidates = HashMap::<String, Candidate>::new();
    for version in historical {
        if protected.contains(&version.model_id) {
            continue;
        }
        let candidate = candidates.entry(version.model_id).or_default();
        candidate.message_ids.push(version.message_id);
        candidate.bytes = candidate.bytes.saturating_add(version.topology_bytes);
        record_access(
            candidate,
            SystemTime::UNIX_EPOCH.checked_add(Duration::from_secs(version.timestamp)),
        );
    }

    let mut scan = || -> io::Result<_> {
        for dir in read_dirs(&runtime_root.join("generated"))? {
            let name = dir.file_name().to_string_lossy().into_owned();
            if protected.contains(&name) || !dir.file_type()?.is_dir() {
                continue;
            }
            let modified = dir.metadata()?.modified().ok();
            let path = dir.path();
            let stale =
                stale_unpublished_bundle(&name, modified) && path.join("bundle.json").is_file();
            if !candidates.contains_key(&name) && !stale {
                continue;
            }
            let bytes = folder_bytes(&path)?;
            let candidate = candidates.entry(name).or_default();
            candidate.folder = Some(path);
            candidate.bytes = candidate.bytes.saturating_add(bytes);
            record_access(candidate, modified);
        }
        // Production cache entries are independent copies of the generated
        // bundle. A closed entry contains only replaceable OCCT outputs.
        let mut reusable = Vec::new();
        for dir in read_dirs(&runtime_root.join("direct-occt-geometry"))? {
            let path = dir.path();
            if dir.file_type()?.is_dir() && path.join("geometry-cache.json").is_file() {
                reusable.push(Candidate {
                    bytes: folder_bytes(&path)?,
                    last_used: dir.metadata()?.modified().ok(),
                    folder: Some(path),
                    message_ids: Vec::new(),
                });
            }
        }
        Ok(reusable)
    };
    let reusable = scan().map_err(|error| AppError::persistence(error.to_string()))?;
    let mut entries: Vec<_> = candidates.into_values().chain(reusable).collect();
    entries.sort_by_key(|entry| entry.last_used);
    let mut total = entries
        .iter()
        .fold(0u64, |total, entry| total.saturating_add(entry.bytes));
    let mut evicted_chunks = false;
    for entry in entries {
        if total <= budget {
            break;
        }
        if entry.bytes == 0 {
            continue;
        }
        // Record the miss first. On interruption the next open can still reuse
        // the files if they survived, or reconstruct the saved version.
        if !entry.message_ids.is_empty() {
            db::evict_version_geometry(conn, &entry.message_ids)
                .map_err(|error| AppError::persistence(error.to_string()))?;
            evicted_chunks = true;
        }
        if let Some(folder) = entry.folder {
            match fs::remove_dir_all(&folder) {
                Ok(()) => {}
                Err(error) if error.kind() == io::ErrorKind::NotFound => {}
                Err(error) => {
                    return Err(AppError::persistence(format!(
                        "Failed to remove cached geometry at '{}': {error}",
                        folder.display()
                    )));
                }
            }
        }
        total = total.saturating_sub(entry.bytes);
    }
    if evicted_chunks {
        reclaim_database_pages(conn).map_err(|error| AppError::persistence(error.to_string()))?;
    }
    Ok(())
}

fn reclaim_database_pages(conn: &Connection) -> rusqlite::Result<()> {
    // SQLite yields one row per released page. Exhaust the statement so
    // the transaction can release the entire freelist before checkpointing.
    {
        let mut statement = conn.prepare("PRAGMA incremental_vacuum")?;
        let mut pages = statement.query([])?;
        while pages.next()?.is_some() {}
    }
    conn.query_row("PRAGMA wal_checkpoint(TRUNCATE)", [], |_| Ok(()))
}

pub(crate) fn start(state: AppState, app: tauri::AppHandle) {
    tauri::async_runtime::spawn(async move {
        state.geometry_cache_changed.notify_one();
        loop {
            state.geometry_cache_changed.notified().await;
            let worker = state.clone();
            let app = app.clone();
            let result = tauri::async_runtime::spawn_blocking(move || {
                let cache = worker.geometry_cache_lock.blocking_lock();
                let Ok(_render) = worker.render_lock.try_lock() else {
                    drop(cache);
                    let _render = worker.render_lock.blocking_lock();
                    worker.geometry_cache_changed.notify_one();
                    return Ok(());
                };
                let conn = worker.db.blocking_lock();
                let budget_gib = worker
                    .config
                    .lock()
                    .map_err(|_| AppError::internal("Cannot read geometry cache settings."))?
                    .geometry_cache_gib
                    .unwrap_or(DEFAULT_GEOMETRY_CACHE_GIB);
                let budget = u64::from(budget_gib) * (1 << 30);
                let current = worker
                    .last_snapshot
                    .lock()
                    .map_err(|_| AppError::internal("Cannot read the active geometry snapshot."))?
                    .as_ref()
                    .and_then(|snapshot| snapshot.artifact_bundle.as_ref())
                    .map(|bundle| bundle.model_id.clone());
                let root = crate::model_runtime::runtime_root(&app)?;
                trim(&conn, &root, budget, current.as_deref())
            })
            .await;
            match result {
                Ok(Ok(())) => {}
                Ok(Err(error)) => state.push_log(format!("Geometry cache cleanup: {error}")),
                Err(error) => state.push_log(format!("Geometry cache worker: {error}")),
            }
        }
    });
}

pub(crate) async fn restore_if_evicted(
    state: &AppState,
    app: &dyn PathResolver,
    thread_id: &str,
    message_id: &str,
) -> AppResult<()> {
    let message = {
        let conn = state.db.lock().await;
        if !db::version_geometry_is_evicted(&conn, message_id)
            .map_err(|error| AppError::persistence(error.to_string()))?
        {
            return Ok(());
        }
        db::get_thread_message_version(&conn, thread_id, message_id)
            .map_err(|error| AppError::persistence(error.to_string()))?
            .ok_or_else(|| AppError::not_found("Cached version not found."))?
    };
    let design = message
        .output
        .as_ref()
        .ok_or_else(|| AppError::not_found("Saved source for cached version not found."))?;
    let bundle = crate::services::render::render_model_with_previous_manifest_silent(
        &design.macro_code,
        &design.initial_params,
        Some(design.macro_dialect.clone()),
        Some(design.geometry_backend),
        design.post_processing.as_ref(),
        message.model_manifest.as_ref(),
        state,
        app,
    )
    .await?;
    let manifest = crate::model_runtime::read_model_manifest(app, &bundle.model_id)?;
    validate_model_runtime_bundle(&manifest, &bundle)?;
    let conn = state.db.lock().await;
    db::restore_version_geometry(&conn, thread_id, &message, &bundle, &manifest)
        .map_err(|error| AppError::persistence(error.to_string()))
}
