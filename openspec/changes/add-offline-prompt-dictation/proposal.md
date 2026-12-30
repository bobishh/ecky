## Why

Ecky's push-to-talk control currently needs an NVIDIA key, a bundled Python client and a network round trip. A designer should be able to dictate a dimension while offline and correct it before any provider sees the request.

## What Changes

- Add local TinyASR dictation to editable Dialogue prompts in Generate and provider modes. Offer language packs on demand.
- Show provisional words while Dictate is held without a duration cutoff. On release, append the corrected text once. Block submission until completion. Discard audio after every outcome.
- Keep Codex and Antigravity live conversations separate. Preserve explicitly selected NVIDIA transcription in its existing supported mode during evaluation. Never send audio there as a fallback.
- Measure recognition of CAD terminology and dimensions before deciding whether to retire NVIDIA support.

## Capabilities

### New Capabilities

- `offline-prompt-dictation` covers pack setup, local transcription, safe draft insertion and separation from provider voice sessions.

## Impact

Changes affect Dialogue, voice settings, Tauri speech commands, desktop packaging and tests. Generation, CAD history, provider sessions, speech playback and MCP request handling retain their existing owners. Local transcription does not make remote generation offline.
