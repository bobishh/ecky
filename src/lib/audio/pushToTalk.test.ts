import assert from 'node:assert/strict';
import test from 'node:test';

import { appendTranscriptToPrompt, encodePcm16Wav, supportsPromptVoiceInput } from './pushToTalk';

test('local dictation accepts provider prompts without enabling standalone NVIDIA, MCP or agent replies', () => {
  assert.equal(supportsPromptVoiceInput({ mode: 'generate' }), true);
  assert.equal(supportsPromptVoiceInput({ mode: 'mcp-idle' }), false);
  assert.equal(supportsPromptVoiceInput({ mode: 'agent-reply', requestId: 'request', agentLabel: 'Codex' }), false);
  for (const providerId of ['codex', 'agy', 'grok']) {
    const provider = {
      mode: 'provider', providerId, externalConversationId: null,
      label: providerId, supportsSteer: false, supportsStop: true,
    } as const;
    assert.equal(supportsPromptVoiceInput(provider, 'local'), true);
    assert.equal(supportsPromptVoiceInput(provider, 'nvidia'), false);
  }
});

test('encodePcm16Wav writes mono PCM WAV header and clamps samples', () => {
  const wav = encodePcm16Wav(new Float32Array([-2, 0, 2]), 16_000);
  const view = new DataView(wav.buffer, wav.byteOffset, wav.byteLength);
  const text = new TextDecoder('ascii').decode(wav);

  assert.equal(text.slice(0, 4), 'RIFF');
  assert.equal(text.slice(8, 12), 'WAVE');
  assert.equal(text.slice(12, 16), 'fmt ');
  assert.equal(view.getUint16(20, true), 1);
  assert.equal(view.getUint16(22, true), 1);
  assert.equal(view.getUint32(24, true), 16_000);
  assert.equal(text.slice(36, 40), 'data');
  assert.equal(view.getUint32(40, true), 6);
  assert.equal(view.getInt16(44, true), -32768);
  assert.equal(view.getInt16(46, true), 0);
  assert.equal(view.getInt16(48, true), 32767);
});

test('appendTranscriptToPrompt preserves existing prompt spacing', () => {
  assert.equal(appendTranscriptToPrompt('', ' make a bracket '), 'make a bracket');
  assert.equal(appendTranscriptToPrompt('make a', 'bracket'), 'make a bracket');
  assert.equal(appendTranscriptToPrompt('make a\n', 'bracket'), 'make a\nbracket');
});

test('Given canceled permission When stream arrives Then stop tracks before opening audio context', async () => {
  const originalNavigator = Object.getOwnPropertyDescriptor(globalThis, 'navigator');
  const originalWindow = Object.getOwnPropertyDescriptor(globalThis, 'window');
  let grant!: (stream: unknown) => void;
  let contextCreated = false;
  let stopped = false;
  try {
    Object.defineProperty(globalThis, 'window', {
      configurable: true,
      value: { AudioContext: class { constructor() { contextCreated = true; } } },
    });
    Object.defineProperty(globalThis, 'navigator', {
      configurable: true,
      value: { mediaDevices: { getUserMedia: () => new Promise(resolve => { grant = resolve; }) } },
    });
    const { createPromptAudioRecorder } = await import('./pushToTalk');
    const recorder = createPromptAudioRecorder();
    const starting = recorder.start();
    recorder.cancel();
    grant({ getTracks: () => [{ stop: () => { stopped = true; } }] });
    await starting;
    assert.equal(stopped, true);
    assert.equal(contextCreated, false);
  } finally {
    if (originalNavigator) Object.defineProperty(globalThis, 'navigator', originalNavigator);
    else Reflect.deleteProperty(globalThis, 'navigator');
    if (originalWindow) Object.defineProperty(globalThis, 'window', originalWindow);
    else Reflect.deleteProperty(globalThis, 'window');
  }
});
