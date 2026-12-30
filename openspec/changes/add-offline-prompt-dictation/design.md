## Context

`src/lib/audio/pushToTalk.ts` owns microphone capture. Dialogue owns editable draft text and selection. Rust validates the saved engine and owns recognition and cancellation.

## Decisions

1. Keep the engine and language in EDN. Local is the default. Start an attempt by UUID and language before microphone capture. Only explicit NVIDIA requests matching the saved preference may use the WAV command and access credentials. Pass remote audio in memory through stdin and kill the adapter on cancellation.
2. Use the upstream [TinyASR Rust library](https://github.com/dkaraush/tinyasr/tree/c2e03f26442ab2e4b9e14c3919a85eede2f86d84) as the shared recognition implementation with Kamikin. Pin compatible code and model revisions. Use one Session per attempt on a blocking worker. Push ordered mono PCM16 blocks of at most 8192 samples. Preserve resampler phase for 16 kHz input to the model. Keep one request in flight and at most 32 unacknowledged blocks. Fail explicitly on overload, gaps or sample rate changes. There is no duration limit or replay buffer. Do not copy the decoder or introduce a sibling checkout dependency.
3. Resolve BCP-47 preferences against supported model languages while preserving script distinctions. Start with the shared English, Russian and Ukrainian pack. Select one language per recording. A pack covering three languages does not guarantee recognition of code switching. Include required voice activity data, verified sizes, digests and license notices. Install atomically in app storage and allow removal.
4. Bind each attempt to its original thread or new-project draft, mode, provider and draft lifetime before requesting permission. Reject submission while dictating. Cancel on scope change, clear, interruption, unmount or Escape. Release capture, pending samples and worker on every terminal path. Reject stale and duplicate completions, including after returning to the same thread. Append Commit deltas in the composer preview and replace the entire provisional suffix with each Partial. Drain on release and call finish once. Insert the corrected result as a single undoable edit, preserving typed text and selection.
5. Keep local Dictate distinct from live Voice. Only one microphone owner can run at a time. A disabled composer stays disabled. MCP idle and agent replies keep their current behavior.

## Risks and verification

A decimal or thread designation error can change a part. Compare expected and observed values for decimal dimensions, units, hole counts, M6 × 1 threads and mixed Russian-English CAD terms. Report exact critical-value matches separately from general transcription quality. Use consented or synthetic fixtures, never private project audio. Keep remote comparison optional and separate from local tests.

A missing pack or failed decoder must leave typing available. Rollback can disable the local choice while keeping drafts readable and requiring an explicit choice before any remote transcription.
