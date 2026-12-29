## Context

`src/lib/audio/pushToTalk.ts` captures mono PCM16 WAV at the audio context's sample rate. `PromptPanel.svelte` currently appends the result after an asynchronous call. Its active thread can change while the call runs. `src-tauri/src/commands/speech.rs` currently selects an NVIDIA engine and uses a temporary file. The local path must branch before either operation.

## Decisions

1. Use the existing transcription command. Rust owns engine choice, pack availability, input validation and recognition. Pass the selected language and a unique attempt identity. Return final text with engine and model identity or a typed failure. Keep settings in the existing EDN configuration. Default new setups to local. Preserve existing language choices and expose any remote choice explicitly before recording.
2. Use the upstream [TinyASR Rust library](https://github.com/dkaraush/tinyasr/tree/c2e03f26442ab2e4b9e14c3919a85eede2f86d84) as the shared recognition implementation with Kamikin. Pin compatible code and model revisions. Use its file decoder after release. Decode bounded WAV in memory, resample to 16 kHz mono float and run inference off the UI thread. Do not copy the decoder or introduce a sibling checkout dependency.
3. Resolve BCP-47 preferences against supported model languages while preserving script distinctions. Start with the shared English, Russian and Ukrainian pack. Select one language per recording. A pack covering three languages does not guarantee recognition of code switching. Include required voice activity data, verified sizes, digests and license notices. Install atomically in app storage and allow removal.
4. Bind each attempt to its original thread or new-project draft, mode, provider and draft lifetime before requesting permission. Cancel on scope change, send, clear, unmount or explicit cancellation. Reject stale and duplicate completions, including after returning to the same thread. Append once to the latest text using the existing spacing and draft persistence rules.
5. Keep local Dictate distinct from live Voice. Only one microphone owner can run at a time. A disabled composer stays disabled. MCP idle and agent replies keep their current behavior.

## Risks and verification

A decimal or thread designation error can change a part. Compare expected and observed values for decimal dimensions, units, hole counts, M6 × 1 threads and mixed Russian-English CAD terms. Report exact critical-value matches separately from general transcription quality. Use consented or synthetic fixtures, never private project audio. Keep remote comparison optional and separate from local tests.

A missing pack or failed decoder must leave typing available. Rollback can disable the local choice while keeping drafts readable and requiring an explicit choice before any remote transcription.
