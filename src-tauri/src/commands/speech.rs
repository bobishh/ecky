mod audio;
mod live;
mod pack;

use crate::contracts::{DictationPack, SttEngine};
use std::path::PathBuf;
use tokio::{
    io::AsyncWriteExt,
    sync::{mpsc, watch},
};

use base64::{engine::general_purpose::STANDARD, Engine as _};
use serde::Deserialize;
use tauri::{AppHandle, State};
use tokio::process::Command;
use uuid::Uuid;

use crate::contracts::{AppError, AppErrorCode, AppResult, Config, Engine};
use crate::contracts::{PromptTranscription, TranscribePromptAudioInput};
use crate::models::{AppState, PathResolver};

const NVIDIA_SPEECH_PROVIDER: &str = "nvidia-speech";
const DEFAULT_NVIDIA_SPEECH_SERVER: &str = "grpc.nvcf.nvidia.com:443";
const DEFAULT_NVIDIA_SPEECH_MODEL: &str = "parakeet-tdt-0.6b-v2";
const DEFAULT_NVIDIA_SPEECH_FUNCTION_ID: &str = "d3fe9151-442b-4204-a70d-5fcc597fd610";
const DEFAULT_NVIDIA_SPEECH_LANGUAGE: &str = "en-US";
const SPEECH_PYTHON_RESOURCE_CANDIDATES: &[&str] =
    &["runtime/speech/bin/python3", "runtime/speech/bin/python"];
const SPEECH_PYTHON_FALLBACK_CANDIDATES: &[&str] = &[
    ".dist/speech-runtime/bin/python3",
    ".dist/speech-runtime/bin/python",
];

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct PythonSpeechResult {
    text: Option<String>,
    error: Option<String>,
    details: Option<String>,
    code: Option<String>,
}

#[derive(Debug, Clone)]
struct NvidiaSpeechEngine {
    api_key: String,
}

#[derive(Debug, Clone)]
struct NvidiaSpeechRuntime {
    server: String,
    function_id: String,
    model: String,
    language_code: String,
    python_cmd: PathBuf,
}

impl NvidiaSpeechRuntime {
    fn from_input(input: &TranscribePromptAudioInput, app: &dyn PathResolver) -> AppResult<Self> {
        Ok(Self {
            server: std::env::var("ECKY_NVIDIA_SPEECH_SERVER")
                .unwrap_or_else(|_| DEFAULT_NVIDIA_SPEECH_SERVER.to_string()),
            function_id: std::env::var("ECKY_NVIDIA_SPEECH_FUNCTION_ID")
                .unwrap_or_else(|_| DEFAULT_NVIDIA_SPEECH_FUNCTION_ID.to_string()),
            model: std::env::var("ECKY_NVIDIA_SPEECH_MODEL")
                .unwrap_or_else(|_| DEFAULT_NVIDIA_SPEECH_MODEL.to_string()),
            language_code: input
                .language_code
                .as_deref()
                .map(str::trim)
                .filter(|value| !value.is_empty())
                .map(str::to_string)
                .or_else(|| std::env::var("ECKY_NVIDIA_SPEECH_LANGUAGE").ok())
                .unwrap_or_else(|| DEFAULT_NVIDIA_SPEECH_LANGUAGE.to_string()),
            python_cmd: resolve_speech_python_cmd(app)?,
        })
    }
}

fn resolve_speech_python_cmd(app: &dyn PathResolver) -> AppResult<PathBuf> {
    if let Ok(cmd) = std::env::var("ECKY_NVIDIA_SPEECH_PYTHON") {
        let trimmed = cmd.trim();
        if !trimmed.is_empty() {
            return Ok(PathBuf::from(trimmed));
        }
    }

    for resource in SPEECH_PYTHON_RESOURCE_CANDIDATES {
        if let Some(path) = app.resource_path(resource) {
            if path.exists() {
                return Ok(path);
            }
        }
    }

    for fallback in SPEECH_PYTHON_FALLBACK_CANDIDATES {
        let path = PathBuf::from(fallback);
        if path.exists() {
            return Ok(path);
        }
    }

    Err(AppError::provider(
        "Bundled NVIDIA Speech runtime is missing. Reinstall Ecky or run runtime repair.",
    ))
}

fn is_nvidia_engine(engine: &Engine) -> bool {
    let haystack = format!(
        "{} {} {} {}",
        engine.provider, engine.base_url, engine.model, engine.name
    )
    .to_lowercase();
    haystack.contains("nvidia")
        || haystack.contains("integrate.api.nvidia.com")
        || haystack.contains("nim")
}

fn selected_nvidia_speech_engine(config: &Config) -> AppResult<NvidiaSpeechEngine> {
    if let Some(connection_type) = config.connection_type.as_deref() {
        if connection_type.starts_with("provider:") || connection_type == "mcp" {
            return Err(AppError::provider(format!(
                "Voice input is not supported for {connection_type}. Standalone NVIDIA Speech transcription is available only in API mode."
            )));
        }
    }
    let selected = config
        .engines
        .iter()
        .find(|engine| engine.id == config.selected_engine_id);
    let engine = selected
        .filter(|engine| {
            engine.enabled && is_nvidia_engine(engine) && !engine.api_key.trim().is_empty()
        })
        .or_else(|| {
            config.engines.iter().find(|engine| {
                engine.enabled && is_nvidia_engine(engine) && !engine.api_key.trim().is_empty()
            })
        })
        .ok_or_else(|| {
            AppError::provider(
                "NVIDIA Speech transcription needs an enabled NVIDIA NIM engine with an API key.",
            )
        })?;

    Ok(NvidiaSpeechEngine {
        api_key: engine.api_key.clone(),
    })
}

fn python_adapter_source() -> &'static str {
    r#"
import json
import os
import sys

audio_path = sys.argv[1]
server = sys.argv[2]
function_id = sys.argv[3]
language_code = sys.argv[4]
api_key = os.environ.get("NVIDIA_API_KEY", "")

try:
    import grpc
    import riva.client
except Exception as exc:
    print(json.dumps({
        "error": "Bundled NVIDIA Speech runtime is missing the Riva client.",
        "details": f"Reinstall Ecky or rebuild the bundled speech runtime. Import error: {type(exc).__name__}: {exc}",
    }), file=sys.stderr)
    sys.exit(2)

try:
    auth = riva.client.Auth(
        use_ssl=True,
        uri=server,
        metadata_args=[
            ["function-id", function_id],
            ["authorization", f"Bearer {api_key}"],
        ],
        options=[
            ("grpc.max_receive_message_length", 64 * 1024 * 1024),
            ("grpc.max_send_message_length", 64 * 1024 * 1024),
        ],
    )
    asr_service = riva.client.ASRService(auth)
    config = riva.client.RecognitionConfig(
        language_code=language_code,
        max_alternatives=1,
        enable_automatic_punctuation=True,
    )
    with open(audio_path, "rb") as fh:
        data = fh.read()
    response = asr_service.offline_recognize(data, config)
    text = " ".join(
        result.alternatives[0].transcript.strip()
        for result in response.results
        if result.alternatives and result.alternatives[0].transcript.strip()
    ).strip()
    print(json.dumps({"text": text}))
except grpc.RpcError as exc:
    print(json.dumps({
        "error": "NVIDIA Speech provider error.",
        "details": exc.details() or str(exc),
        "code": str(exc.code()),
    }), file=sys.stderr)
    sys.exit(3)
except Exception as exc:
    print(json.dumps({
        "error": "NVIDIA Speech adapter error.",
        "details": f"{type(exc).__name__}: {exc}",
    }), file=sys.stderr)
    sys.exit(4)
"#
}

fn parse_python_failure(stderr: &[u8], stdout: &[u8], key: &str) -> AppError {
    let raw_stderr = String::from_utf8_lossy(stderr).trim().to_string();
    let raw_stdout = String::from_utf8_lossy(stdout).trim().to_string();
    let raw = if raw_stderr.is_empty() {
        raw_stdout
    } else {
        raw_stderr
    };

    if let Ok(parsed) = serde_json::from_str::<PythonSpeechResult>(&raw) {
        let message = parsed
            .error
            .unwrap_or_else(|| "NVIDIA Speech transcription failed.".to_string());
        let details = [parsed.code, parsed.details]
            .into_iter()
            .flatten()
            .filter(|part| !part.trim().is_empty())
            .collect::<Vec<_>>()
            .join("\n");
        let message = crate::llm::redact_provider_error(&message, key);
        let details = crate::llm::redact_provider_error(&details, key);
        if details.is_empty() {
            AppError::provider(message)
        } else {
            AppError::with_details(AppErrorCode::Provider, message, details)
        }
    } else {
        AppError::provider(
            "NVIDIA Speech transcription failed. Check the speech runtime and connection.",
        )
    }
}

async fn transcribe_with_nvidia_speech(
    engine: NvidiaSpeechEngine,
    runtime: NvidiaSpeechRuntime,
    audio: Vec<u8>,
    attempt_id: String,
) -> AppResult<PromptTranscription> {
    let mut child = Command::new(&runtime.python_cmd)
        .arg("-c")
        .arg(python_adapter_source())
        // Both supported desktop platforms expose stdin as a file descriptor.
        .arg("/dev/fd/0")
        .stdin(std::process::Stdio::piped())
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::piped())
        .arg(&runtime.server)
        .arg(&runtime.function_id)
        .arg(&runtime.language_code)
        .env("NVIDIA_API_KEY", &engine.api_key)
        .kill_on_drop(true)
        .spawn()
        .map_err(|err| {
            AppError::with_details(
                AppErrorCode::Provider,
                format!(
                    "Failed to start NVIDIA Speech adapter with {}.",
                    runtime.python_cmd.display()
                ),
                err.to_string(),
            )
        })?;

    let mut stdin = child.stdin.take().ok_or_else(worker_error)?;
    // Read adapter diagnostics concurrently. Close stdin at EOF, even on error.
    let (sent, output) = tokio::join!(
        async move { stdin.write_all(&audio).await },
        child.wait_with_output()
    );
    let output =
        output.map_err(|_| AppError::provider("NVIDIA Speech adapter stopped unexpectedly."))?;
    if !output.status.success() {
        return Err(parse_python_failure(
            &output.stderr,
            &output.stdout,
            &engine.api_key,
        ));
    }

    sent.map_err(|_| AppError::provider("Could not stream recording to NVIDIA Speech."))?;
    let stdout = String::from_utf8_lossy(&output.stdout);
    let parsed = serde_json::from_str::<PythonSpeechResult>(stdout.trim())
        .map_err(|_| AppError::provider("NVIDIA Speech adapter returned invalid JSON."))?;
    let text = parsed.text.unwrap_or_default().trim().to_string();
    if text.is_empty() {
        return Err(AppError::provider(
            "NVIDIA Speech returned an empty transcript.",
        ));
    }

    Ok(PromptTranscription {
        attempt_id,
        text,
        provider: NVIDIA_SPEECH_PROVIDER.to_string(),
        model: runtime.model,
    })
}

struct Active {
    id: String,
    cancel: watch::Sender<bool>,
    local: Option<mpsc::Sender<live::Message>>,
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
        local: Option<mpsc::Sender<live::Message>>,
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
            local,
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

enum Route {
    Local,
    Nvidia(NvidiaSpeechEngine),
}

// Match the choice shown before recording against the saved preference.
// A settings race must never turn an offline attempt into an upload.
fn route(config: &Config, requested: SttEngine) -> AppResult<Route> {
    if requested != config.voice.stt_engine {
        return Err(AppError::conflict(
            "Dictation settings changed. Record again.",
        ));
    }
    match requested {
        SttEngine::Local => Ok(Route::Local),
        SttEngine::Nvidia => selected_nvidia_speech_engine(config).map(Route::Nvidia),
    }
}

#[tauri::command]
#[specta::specta]
pub async fn start_prompt_dictation(
    attempt_id: String,
    language_code: String,
    state: State<'_, AppState>,
    speech: State<'_, Dictation>,
    app: AppHandle,
) -> AppResult<()> {
    {
        let config = state.config.lock().map_err(|_| worker_error())?;
        route(&config, SttEngine::Local)?;
    }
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

#[tauri::command]
#[specta::specta]
pub async fn transcribe_prompt_audio(
    input: TranscribePromptAudioInput,
    state: State<'_, AppState>,
    speech: State<'_, Dictation>,
    app: AppHandle,
) -> AppResult<PromptTranscription> {
    const NVIDIA_LIMIT: usize = 64 * 1024 * 1024;
    if input.engine != SttEngine::Nvidia
        || input.mime_type != "audio/wav"
        || input.base64_data.is_empty()
        || input.base64_data.len() > NVIDIA_LIMIT.div_ceil(3) * 4
    {
        return Err(AppError::validation(
            "NVIDIA Speech requires a WAV recording up to 64 MiB.",
        ));
    }
    let engine = {
        let config = state.config.lock().map_err(|_| worker_error())?;
        let Route::Nvidia(engine) = route(&config, input.engine)? else {
            return Err(cancelled());
        };
        engine
    };
    let cancel = speech.begin(&input.attempt_id, None)?;
    let runtime = NvidiaSpeechRuntime::from_input(&input, &app)?;
    let audio = STANDARD
        .decode(input.base64_data)
        .map_err(|_| AppError::validation("Invalid recording. Hold Dictate and try again."))?;
    if audio.len() > NVIDIA_LIMIT {
        return Err(AppError::validation(
            "NVIDIA Speech exceeds its 64 MiB limit.",
        ));
    }
    remote_attempt(engine, runtime, audio, input.attempt_id, cancel).await
}

async fn remote_attempt(
    engine: NvidiaSpeechEngine,
    runtime: NvidiaSpeechRuntime,
    audio: Vec<u8>,
    id: String,
    mut cancel: watch::Receiver<bool>,
) -> AppResult<PromptTranscription> {
    tokio::select! {
        biased;
        _ = cancel.changed() => Err(cancelled()),
        result = transcribe_with_nvidia_speech(engine, runtime, audio, id) => result,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::contracts::{Config, EngineKind, GeometryBackend, McpConfig, SourceLanguage};

    fn engine(id: &str, name: &str, base_url: &str, api_key: &str, enabled: bool) -> Engine {
        Engine {
            id: id.to_string(),
            name: name.to_string(),
            provider: "openai".to_string(),
            api_key: api_key.to_string(),
            model: "deepseek-ai/deepseek-v4-pro".to_string(),
            light_model: String::new(),
            base_url: base_url.to_string(),
            enabled,
            vision_overrides: std::collections::HashMap::new(),
        }
    }

    fn config(engines: Vec<Engine>, selected_engine_id: &str) -> Config {
        Config {
            cairn: None,
            engines,
            selected_engine_id: selected_engine_id.to_string(),
            freecad_cmd: String::new(),
            cad_text_font_path: String::new(),
            freecad_library_roots: Vec::new(),
            assets: vec![],
            microwave: None,
            voice: crate::contracts::VoiceConfig::default(),
            mcp: McpConfig::default(),
            fem_compute: crate::contracts::FemComputeConfig::default(),
            has_seen_onboarding: true,
            connection_type: None,
            provider_models: crate::contracts::ProviderModels::default(),
            jev_classifier: Default::default(),
            default_engine_kind: EngineKind::Freecad,
            default_source_language: SourceLanguage::LegacyPython,
            default_geometry_backend: GeometryBackend::Freecad,
            max_generation_attempts: 3,
            max_verify_attempts: 0,
            geometry_cache_gib: None,
            projects_root: None,
            experimental_modules: Default::default(),
            custom_backends: Vec::new(),
            selected_custom_backend_id: None,
        }
    }

    #[test]
    fn managed_dialogue_never_falls_back_to_nvidia_speech() {
        for connection_type in ["provider:codex", "provider:agy", "provider:grok", "mcp"] {
            let mut cfg = config(
                vec![engine(
                    "nim",
                    "NVIDIA NIM",
                    "https://integrate.api.nvidia.com/v1",
                    "nim-key",
                    true,
                )],
                "nim",
            );
            cfg.connection_type = Some(connection_type.to_string());
            let err = selected_nvidia_speech_engine(&cfg)
                .expect_err("managed dialogue must reject standalone STT");
            assert!(err.message.contains(connection_type));
            assert!(err.message.contains("not supported"));
        }
    }

    #[test]
    fn selected_nvidia_speech_engine_uses_selected_nim_key() {
        let cfg = config(
            vec![
                engine(
                    "openai",
                    "OpenAI",
                    "https://api.openai.com/v1",
                    "openai-key",
                    true,
                ),
                engine(
                    "nim",
                    "NVIDIA NIM",
                    "https://integrate.api.nvidia.com/v1",
                    "nim-key",
                    true,
                ),
            ],
            "nim",
        );

        let selected = selected_nvidia_speech_engine(&cfg).expect("engine");

        assert_eq!(selected.api_key, "nim-key");
    }

    #[test]
    fn selected_nvidia_speech_engine_falls_back_to_enabled_nim_key() {
        let cfg = config(
            vec![
                engine(
                    "openai",
                    "OpenAI",
                    "https://api.openai.com/v1",
                    "openai-key",
                    true,
                ),
                engine(
                    "nim",
                    "NVIDIA NIM",
                    "https://integrate.api.nvidia.com/v1",
                    "nim-key",
                    true,
                ),
            ],
            "openai",
        );

        let selected = selected_nvidia_speech_engine(&cfg).expect("engine");

        assert_eq!(selected.api_key, "nim-key");
    }

    #[test]
    fn selected_nvidia_speech_engine_requires_enabled_nim_key() {
        let cfg = config(
            vec![engine(
                "nim",
                "NVIDIA NIM",
                "https://integrate.api.nvidia.com/v1",
                "",
                true,
            )],
            "nim",
        );

        let err = selected_nvidia_speech_engine(&cfg).expect_err("missing key");

        assert!(err.message.contains("NVIDIA NIM engine"));
    }

    #[test]
    fn parse_python_failure_preserves_provider_detail() {
        let err = parse_python_failure(
            br#"{"error":"NVIDIA Speech provider error.","details":"401 Unauthorized: invalid API key","code":"StatusCode.UNAUTHENTICATED"}"#,
            b"",
            "secret",
        );

        assert!(err.message.contains("provider error"));
        assert!(err.details.unwrap().contains("401 Unauthorized"));
    }

    #[test]
    fn python_adapter_error_points_to_bundled_runtime_not_user_pip() {
        let source = python_adapter_source();

        assert!(source.contains("bundled speech runtime"));
        assert!(!source.contains("pip install"));
    }

    #[test]
    fn local_route_needs_no_key_and_never_selects_a_remote_engine() {
        for connection in [None, Some("provider:codex"), Some("provider:agy")] {
            for engines in [vec![], vec![engine("nim", "NVIDIA", "", "secret", true)]] {
                let mut cfg = config(engines, "nim");
                cfg.connection_type = connection.map(str::to_owned);
                assert!(matches!(route(&cfg, SttEngine::Local), Ok(Route::Local)));
                assert!(route(&cfg, SttEngine::Nvidia).is_err());
                cfg.voice.stt_engine = SttEngine::Nvidia;
                assert!(route(&cfg, SttEngine::Local).is_err());
                assert_eq!(
                    route(&cfg, SttEngine::Nvidia).is_ok(),
                    connection.is_none() && !cfg.engines.is_empty()
                );
            }
        }
    }

    #[test]
    fn cancellation_only_invalidates_its_own_attempt() {
        let speech = Dictation::default();
        let id = Uuid::new_v4().to_string();
        let first = speech.begin(&id, None).unwrap();
        assert!(speech.begin(&id, None).is_err());
        speech.cancel(&id).unwrap();
        assert!(*first.borrow());
        let next = speech.begin(&Uuid::new_v4().to_string(), None).unwrap();
        speech.cancel(&id).unwrap();
        assert!(!*next.borrow());
    }

    #[test]
    fn voice_engine_survives_edn_save_and_reload() {
        let mut cfg = config(vec![], "default");
        cfg.voice.stt_engine = SttEngine::Nvidia;
        let saved = crate::contracts::encode_config(&cfg).unwrap();
        assert_eq!(
            crate::contracts::decode_config(&saved).unwrap().voice,
            cfg.voice
        );
    }

    #[test]
    fn errors_hide_provider_credentials_and_unstructured_output() {
        let failure = parse_python_failure(
            br#"{"error":"Provider error","details":"Keep 401 but redact secret"}"#,
            b"",
            "secret",
        );
        assert!(!failure.details.as_ref().unwrap().contains("secret"));
        assert!(failure.details.unwrap().contains("401"));
        assert!(parse_python_failure(b"", b"private transcript", "secret")
            .details
            .is_none());
    }

    #[test]
    fn given_no_cloud_opt_in_when_loading_voice_preferences_then_use_local() {
        let voice: crate::contracts::VoiceConfig =
            serde_json::from_str(r#"{"sttLanguageCode":"ru-RU"}"#).unwrap();
        let value = serde_json::to_value(voice).unwrap();
        assert_eq!(value["sttEngine"], "local");
        assert_eq!(value["sttLanguageCode"], "ru-RU");
    }

    #[cfg(unix)]
    #[tokio::test]
    async fn remote_audio_uses_a_pipe_on_success_failure_and_cancellation() {
        use std::os::unix::fs::PermissionsExt;
        let root = tempfile::tempdir().unwrap();
        let adapter = root.path().join("adapter");
        std::fs::write(
            &adapter,
            r#"#!/bin/sh
test "$3" = /dev/fd/0 || exit 1
if [ "$4" = cancel ]; then exec sleep 30; fi
test "$(wc -c < "$3")" -eq 2097196 || exit 1
test "$4" = success || exit 1
echo '{"text":"6.5 mm"}'
"#,
        )
        .unwrap();
        std::fs::set_permissions(&adapter, std::fs::Permissions::from_mode(0o700)).unwrap();
        let speech = Dictation::default();
        for end in ["success", "error", "cancel"] {
            let id = Uuid::new_v4().to_string();
            let rx = speech.begin(&id, None).unwrap();
            let runtime = NvidiaSpeechRuntime {
                server: end.into(),
                function_id: String::new(),
                model: "test".into(),
                language_code: "en".into(),
                python_cmd: adapter.clone(),
            };
            let attempt = remote_attempt(
                NvidiaSpeechEngine {
                    api_key: String::new(),
                },
                runtime,
                vec![0; 2097196],
                id.clone(),
                rx,
            );
            tokio::pin!(attempt);
            if end == "cancel" {
                tokio::select! {
                    biased;
                    result=&mut attempt=>panic!("unexpected completion: {result:?}"),
                    _=tokio::task::yield_now()=>speech.cancel(&id).unwrap(),
                }
            }
            let result = attempt.await;
            match end {
                "success" => assert_eq!(result.unwrap().text, "6.5 mm"),
                "cancel" => assert!(result.unwrap_err().message.contains("cancelled")),
                _ => assert!(result.unwrap_err().message.contains("failed")),
            }
            assert_eq!(std::fs::read_dir(root.path()).unwrap().count(), 1);
        }
    }
}
