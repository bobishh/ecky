mod audio;
mod live;
mod pack;

use std::path::PathBuf;
use tauri::{AppHandle, State};
use tokio::sync::{mpsc, watch};
use uuid::Uuid;

use crate::contracts::{AppError, AppResult, DictationPack, PromptTranscription};
use crate::models::PathResolver;

struct Active {
    id: String,
    cancel: watch::Sender<bool>,
    blocks: mpsc::Sender<live::Message>,
}

#[derive(Default)]
pub struct Dictation {
    pack_change: tokio::sync::Mutex<()>,
    active: std::sync::Mutex<Option<Active>>,
}

impl Dictation {
    fn begin(
        &self,
        id: &str,
        blocks: mpsc::Sender<live::Message>,
    ) -> AppResult<watch::Receiver<bool>> {
        Uuid::parse_str(id).map_err(|_| AppError::validation("Invalid dictation attempt."))?;
        let mut active = self.active.lock().map_err(|_| worker_error())?;
        if active.as_ref().is_some_and(|a| !a.cancel.is_closed()) {
            return Err(AppError::conflict(
                "Dictation is still running. Wait or cancel it.",
            ));
        }
        let (cancel, rx) = watch::channel(false);
        *active = Some(Active {
            id: id.to_owned(),
            cancel,
            blocks,
        });
        Ok(rx)
    }

    fn cancel(&self, id: &str) -> AppResult<()> {
        let mut active = self.active.lock().map_err(|_| worker_error())?;
        if active.as_ref().is_some_and(|a| a.id == id) {
            if let Some(a) = active.take() {
                a.cancel.send_replace(true);
            }
        }
        Ok(())
    }

    pub(crate) fn shutdown(&self) {
        if let Ok(mut active) = self.active.lock() {
            if let Some(a) = active.take() {
                a.cancel.send_replace(true);
            }
        }
    }
}

fn worker_error() -> AppError {
    AppError::internal("Dictation failed. Retry or reinstall the speech pack in Settings.")
}

fn cancelled() -> AppError {
    AppError::conflict("Dictation cancelled.")
}

fn pack_root(app: &dyn PathResolver) -> PathBuf {
    app.app_data_dir().join("dictation")
}

#[tauri::command]
#[specta::specta]
pub async fn get_dictation_pack(app: AppHandle, language_code: String) -> AppResult<DictationPack> {
    let root = pack_root(&app);
    tokio::task::spawn_blocking(move || pack::status(&root, &language_code))
        .await
        .map_err(|_| worker_error())
}

#[tauri::command]
#[specta::specta]
pub async fn install_dictation_pack(
    app: AppHandle,
    speech: State<'_, Dictation>,
    language_code: String,
) -> AppResult<DictationPack> {
    let _change = speech.pack_change.lock().await;
    pack::install(&pack_root(&app), &language_code).await
}

#[tauri::command]
#[specta::specta]
pub async fn remove_dictation_pack(
    app: AppHandle,
    speech: State<'_, Dictation>,
    language_code: String,
) -> AppResult<DictationPack> {
    let _change = speech.pack_change.lock().await;
    let root = pack_root(&app);
    tokio::task::spawn_blocking(move || pack::remove(&root, &language_code))
        .await
        .map_err(|_| worker_error())?
}

#[tauri::command]
#[specta::specta]
pub fn cancel_prompt_transcription(
    speech: State<'_, Dictation>,
    attempt_id: String,
) -> AppResult<()> {
    speech.cancel(&attempt_id)
}

#[tauri::command]
#[specta::specta]
pub async fn start_prompt_dictation(
    attempt_id: String,
    language_code: String,
    speech: State<'_, Dictation>,
    app: AppHandle,
) -> AppResult<()> {
    speech
        .start_local(pack_root(&app), attempt_id, &language_code)
        .await
}

#[tauri::command]
#[specta::specta]
pub async fn push_prompt_dictation(
    input: crate::contracts::DictationBlock,
    speech: State<'_, Dictation>,
) -> AppResult<crate::contracts::DictationUpdate> {
    speech.push_local(input).await
}

#[tauri::command]
#[specta::specta]
pub async fn finish_prompt_dictation(
    attempt_id: String,
    sequence: u64,
    speech: State<'_, Dictation>,
) -> AppResult<PromptTranscription> {
    speech.finish_local(&attempt_id, sequence).await
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn cancellation_only_invalidates_its_own_attempt() {
        let speech = Dictation::default();
        let id = Uuid::new_v4().to_string();
        let (tx, _rx) = mpsc::channel(1);
        let first = speech.begin(&id, tx.clone()).unwrap();
        assert!(speech.begin(&id, tx.clone()).is_err());
        speech.cancel(&id).unwrap();
        assert!(*first.borrow());
        let next = speech.begin(&Uuid::new_v4().to_string(), tx).unwrap();
        speech.cancel(&id).unwrap();
        assert!(!*next.borrow());
    }
}
