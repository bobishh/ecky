## 1. Specify the user flow

- [x] 1.1 Extend push-to-talk acceptance coverage for Generate and provider prompts, draft edits, delayed replies, denied permission and live voice exclusion.
- [x] 1.2 Reproduce missing local support with failing Rust and frontend logic tests. Cover WAV sample rates, language mapping, corrupt packs and absence of cloud fallback.

## 2. Implement local recognition

- [x] 2.1 Pin TinyASR, compatible assets and notices. Implement verified on-demand installation, reuse, retry and removal.
- [x] 2.2 Route local commands before NVIDIA setup. Decode in memory, bound recordings, run inference off the UI thread, cancel safely and redact errors.
- [x] 2.3 Update settings, generated bindings and Dialogue together. Preserve provider Voice controls, draft persistence and existing remote opt-in behavior.

## 3. Verify delivery

- [x] 3.1 Run focused Rust, frontend and isolated Playwright tests. Verify the packaged Tauri path offline with a real model and fixture, including a failure case.
- [x] 3.2 Measure CAD critical-value accuracy, mixed-language errors, cold start, release-to-text latency and memory. Check for unexpected network traffic and temporary audio files.
- [x] 3.3 Document pack management, privacy and the separate provider send step. Validate the change with OpenSpec in strict mode.
