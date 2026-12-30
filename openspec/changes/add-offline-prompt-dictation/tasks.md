## 1. Specify the user flow

- [x] 1.1 Extend push-to-talk acceptance coverage for Generate and provider prompts, draft edits, delayed replies, denied permission and live voice exclusion.
- [x] 1.2 Reproduce missing local support with failing Rust and frontend logic tests. Cover PCM sample rates, language mapping, corrupt packs and absence of cloud fallback.

## 2. Implement local recognition

- [x] 2.1 Pin TinyASR, compatible assets and notices. Implement verified on-demand installation, reuse, retry and removal.
- [x] 2.2 Resample and decode ordered PCM blocks in bounded memory, run inference off the UI thread, cancel safely and redact errors.
- [x] 2.3 Update settings, generated bindings and Dialogue together. Preserve provider Voice controls and draft persistence.

## 3. Verify delivery

- [x] 3.1 Run focused Rust, frontend and isolated Playwright tests. Verify the packaged Tauri path offline with a real model and fixture, including a failure case.
- [x] 3.2 Measure CAD critical-value accuracy, mixed-language errors, cold start, release-to-text latency and memory. Check for unexpected network traffic and temporary audio files.
- [x] 3.3 Document pack management, privacy and the separate provider send step. Validate the change with OpenSpec in strict mode.

## 4. Stream long dictation

- [x] 4.1 Replace whole-recording local transcription with a worker running one TinyASR session. Test continuous resampling, sequence checks, overload and corrections.
- [x] 4.2 Preview words in Dialogue and block submission until finalization. Cover edits, selection, undo, cancellation and retry.
- [x] 4.3 Keep audio volatile throughout a dictation attempt. Exercise long synthetic input and cleanup on every terminal path.
- [x] 4.4 Remove the remote dictation engine, commands, recording format and packaging. Import the language from older preferences.
