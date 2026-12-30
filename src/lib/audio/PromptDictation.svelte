<script lang="ts">
  import { onDestroy } from 'svelte';
  import { cancelPromptTranscription, formatBackendError, transcribePromptAudio } from '../tauri/client';
  import type { PromptTranscription, SttEngine } from '../tauri/contracts';
  import { watchDictationPack } from './dictationPack';
  import { microphone } from './microphone';
  import { createLiveDictation } from './liveDictation';
  import { createPromptAudioRecorder, type PromptAudioRecorder } from './pushToTalk';

  let { engine, languageCode, disabled, preview = $bindable(), onTranscript }: {
    engine: SttEngine;
    languageCode: string;
    disabled: boolean;
    preview: { committed: string; provisional: string } | null;
    onTranscript: (text: string) => void;
  } = $props();

  type Attempt = {
    id: string;
    recorder: PromptAudioRecorder | PromptAudioRecorder<PromptTranscription>;
    remoteSubmitted: boolean;
    gesture: string | number;
  };
  let active: Attempt | null = null;
  let phase = $state<'idle' | 'permission' | 'listening' | 'transcribing'>('idle');
  let error = $state('');
  let packHint = $state('Checking offline dictation…');
  const local = $derived(engine === 'local');
  const micBusy = $derived($microphone !== null && $microphone !== 'dictation');
  const unavailable = $derived(disabled || micBusy || (local && Boolean(packHint)));
  const help = $derived(local
    ? packHint || `Hold to dictate locally · ${languageCode}`
    : `Hold to send audio to NVIDIA · ${languageCode}`);

  $effect(() => {
    if (!local) return;
    return watchDictationPack(languageCode, (pack) => {
      error = '';
      if (!pack) packHint = 'Checking offline dictation…';
      else if (!pack.language) packHint = 'Select a supported dictation language in Settings → App.';
      else if (!pack.installed) packHint = 'Install the dictation pack in Settings → App.';
      else packHint = '';
    }, (cause) => { packHint = formatBackendError(cause); });
  });

  export function pending() {
    return phase !== 'idle';
  }

  // The parent keys this control by draft and provider. Invalidate synchronously
  // before any recorder, permission or backend callbacks can publish a result.
  export function cancel() {
    const attempt = active;
    if (!attempt) return;
    active = null;
    phase = 'idle';
    preview = null;
    attempt.recorder.cancel();
    microphone.release('dictation');
    if (attempt.remoteSubmitted) void cancelPromptTranscription(attempt.id).catch(() => {});
  }

  onDestroy(cancel);
  $effect(() => {
    if (unavailable) cancel();
  });

  function fail(id: string, cause: unknown) {
    if (active?.id !== id) return;
    cancel();
    error = cause instanceof DOMException && cause.name === 'NotAllowedError'
      ? 'Allow microphone access for Ecky in privacy settings, then try again.'
      : formatBackendError(cause);
  }

  async function start(gesture: string | number) {
    if (unavailable || active) return;
    const id = crypto.randomUUID();
    if (!microphone.claim('dictation')) return;
    const onError = (cause: unknown) => fail(id, cause);
    const recorder = local
      ? createLiveDictation({
          attemptId: id,
          languageCode,
          onError,
          onUpdate(update) {
            if (active?.id !== id) return;
            preview = {
              committed: (preview?.committed ?? '') + update.committed,
              provisional: update.provisional,
            };
          },
        })
      : createPromptAudioRecorder(onError);
    const attempt: Attempt = { id, recorder, remoteSubmitted: false, gesture };
    active = attempt;
    phase = 'permission';
    error = '';
    try {
      await recorder.start();
      if (active === attempt) phase = 'listening';
    } catch (cause) {
      fail(id, cause);
    }
  }

  async function finish(gesture: string | number) {
    const attempt = active;
    if (attempt?.gesture !== gesture || phase === 'transcribing') return;
    if (phase === 'permission') {
      cancel();
      error = 'Hold Dictate until the microphone is ready, then speak.';
      return;
    }
    if (unavailable) return cancel();
    phase = 'transcribing';
    try {
      const pending = attempt.recorder.stop();
      microphone.release('dictation');
      const capture = await pending;
      if (active !== attempt || unavailable) return;
      let result: PromptTranscription;
      if ('base64Data' in capture) {
        if (engine !== 'nvidia') throw new Error('Unexpected local audio response. Please try again.');
        attempt.remoteSubmitted = true;
        result = await transcribePromptAudio({ ...capture, engine, languageCode, attemptId: attempt.id });
      } else {
        result = capture;
      }
      if (active !== attempt || unavailable) return;
      if (result.attemptId !== attempt.id || !result.text.trim()) {
        error = 'No matching speech received. Hold Dictate and try again.';
        return;
      }
      onTranscript(result.text);
    } catch (cause) {
      if (active === attempt) error = formatBackendError(cause);
    } finally {
      if (active === attempt) {
        active = null;
        preview = null;
        phase = 'idle';
      }
    }
  }

  function pointerDown(event: PointerEvent) {
    if (event.button !== 0 || active) return;
    event.preventDefault();
    (event.currentTarget as HTMLButtonElement).setPointerCapture(event.pointerId);
    void start(event.pointerId);
  }

  function keyDown(event: KeyboardEvent) {
    if (event.key !== ' ' && event.key !== 'Enter') return;
    event.preventDefault();
    if (!event.repeat) void start(event.key);
  }
</script>

<svelte:window onkeydown={(event) => { if (event.key === 'Escape') cancel(); }} />

<div class="dictation">
  <button
    type="button"
    class="btn btn-xs btn-ghost"
    class:listening={phase === 'listening'}
    aria-label={local ? 'Dictate locally' : 'Dictate with NVIDIA'}
    title={help}
    disabled={unavailable || phase === 'transcribing'}
    onpointerdown={pointerDown}
    onpointerup={(event) => void finish(event.pointerId)}
    onpointercancel={cancel}
    onkeydown={keyDown}
    onkeyup={(event) => void finish(event.key)}
    onblur={() => { if (phase === 'permission' || phase === 'listening') cancel(); }}
  >{local ? 'DICTATE' : 'DICTATE · NVIDIA'}</button>
  <span class="dictation-status" class:error={Boolean(error)} role="status">
    {#if phase === 'permission'}WAITING FOR MICROPHONE…
    {:else if phase === 'listening'}LISTENING · {local ? 'Release to append' : 'Release to transcribe'}
    {:else if phase === 'transcribing'}TRANSCRIBING…
    {:else if micBusy}Microphone in use
    {:else}{error || help}{/if}
  </span>
  {#if phase !== 'idle'}
    <button type="button" class="btn btn-xs btn-ghost" aria-label="Cancel dictation" onclick={cancel}>CANCEL</button>
  {/if}
</div>

<style>
  .dictation {
    flex: 1 1 240px;
    min-width: 0;
    display: flex;
    align-items: center;
    gap: 8px;
    min-height: 30px;
  }
  button {
    flex: none;
    user-select: none;
    touch-action: none;
  }
  .listening {
    background: var(--secondary);
    color: var(--bg-100);
  }
  span {
    flex: 1;
    display: grid;
    align-items: safe center;
    height: 2.6em;
    line-height: 1.3;
    overflow: auto;
    overflow-wrap: anywhere;
    white-space: pre-line;
    color: var(--secondary);
    font-family: var(--font-mono);
    font-size: var(--ui-font-caption);
  }
  .error { color: var(--red); }
</style>
