<script lang="ts">
  import { onDestroy } from 'svelte';
  import { cancelPromptTranscription, formatBackendError, transcribePromptAudio } from '../tauri/client';
  import type { SttEngine } from '../tauri/contracts';
  import { watchDictationPack } from './dictationPack';
  import { microphone } from './microphone';
  import { createPromptAudioRecorder, MAX_RECORDING_SECONDS, type PromptAudioRecorder } from './pushToTalk';

  let { engine, languageCode, disabled, onTranscript }: {
    engine: SttEngine;
    languageCode: string;
    disabled: boolean;
    onTranscript: (text: string) => void;
  } = $props();

  type Attempt = {
    id: string;
    recorder: PromptAudioRecorder;
    timer?: number;
    submitted: boolean;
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
    ? packHint || `Hold to dictate locally · ${languageCode} · ${MAX_RECORDING_SECONDS} s max`
    : `Hold to send audio to NVIDIA · ${languageCode} · ${MAX_RECORDING_SECONDS} s max`);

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

  // The parent keys this control by draft and provider. Invalidate synchronously
  // before any recorder, permission or backend callbacks can publish a result.
  export function cancel() {
    const attempt = active;
    if (!attempt) return;
    active = null;
    phase = 'idle';
    window.clearTimeout(attempt.timer);
    attempt.recorder.cancel();
    microphone.release('dictation');
    if (attempt.submitted) void cancelPromptTranscription(attempt.id).catch(() => {});
  }

  onDestroy(cancel);
  $effect(() => {
    if (unavailable) cancel();
  });

  async function start(gesture: string | number) {
    if (unavailable || active) return;
    const attempt: Attempt = { id: crypto.randomUUID(), recorder: createPromptAudioRecorder(), submitted: false, gesture };
    if (!microphone.claim('dictation')) return;
    active = attempt;
    phase = 'permission';
    error = '';
    try {
      await attempt.recorder.start();
      if (active !== attempt) return;
      phase = 'listening';
      attempt.timer = window.setTimeout(() => {
        if (active !== attempt) return;
        cancel();
        error = `Recording stopped. Try a shorter prompt (under ${MAX_RECORDING_SECONDS} seconds).`;
      }, MAX_RECORDING_SECONDS * 1000);
    } catch (cause) {
      if (active !== attempt) return;
      cancel();
      error = cause instanceof DOMException && cause.name === 'NotAllowedError'
        ? 'Allow microphone access for Ecky in privacy settings, then try again.'
        : formatBackendError(cause);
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
    window.clearTimeout(attempt.timer);
    phase = 'transcribing';
    try {
      const capture = await attempt.recorder.stop();
      if (active !== attempt) return;
      microphone.release('dictation');
      attempt.submitted = true;
      const result = await transcribePromptAudio({ ...capture, engine, languageCode, attemptId: attempt.id });
      if (active !== attempt || unavailable) return;
      if (result.attemptId !== attempt.id || !result.text.trim()) {
        error = 'No matching speech received. Hold Dictate and try again.';
        return;
      }
      onTranscript(result.text);
    } catch (cause) {
      if (active !== attempt) return;
      attempt.recorder.cancel();
      microphone.release('dictation');
      error = formatBackendError(cause);
    } finally {
      if (active === attempt) {
        active = null;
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
    {:else if phase === 'listening'}LISTENING · Release to transcribe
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
