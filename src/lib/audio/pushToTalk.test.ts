import assert from 'node:assert/strict';
import test from 'node:test';

import { appendTranscriptToPrompt, createPromptAudioRecorder, encodePcm16, encodePcm16Wav, supportsPromptVoiceInput } from './pushToTalk';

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
  const wav = encodePcm16Wav([encodePcm16(new Float32Array([-2, 0, 2]))], 16_000);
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
    const recorder = createPromptAudioRecorder(error => assert.fail(String(error)));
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

function installCapture(t: test.TestContext) {
  let processor: ScriptProcessorNode;
  let stops = 0;
  let closes = 0;
  const track = { stop: () => { stops++; }, onended: null as (() => void) | null };
  const originalNavigator = Object.getOwnPropertyDescriptor(globalThis, 'navigator');
  const originalWindow = Object.getOwnPropertyDescriptor(globalThis, 'window');
  t.after(() => {
    if (originalNavigator) Object.defineProperty(globalThis, 'navigator', originalNavigator);
    else Reflect.deleteProperty(globalThis, 'navigator');
    if (originalWindow) Object.defineProperty(globalThis, 'window', originalWindow);
    else Reflect.deleteProperty(globalThis, 'window');
  });
  Object.defineProperty(globalThis, 'navigator', {
    configurable: true, value: { mediaDevices: { getUserMedia: async () => ({
      getTracks: () => [track],
    }) } },
  });
  Object.defineProperty(globalThis, 'window', {
    configurable: true, value: { AudioContext: class {
      sampleRate = 16_000;
      createMediaStreamSource() { return { connect() {}, disconnect() {} }; }
      createScriptProcessor() {
        processor = { connect() {}, disconnect() {} } as unknown as ScriptProcessorNode;
        return processor;
      }
      async close() { closes++; }
    } },
  });
  const block = new Float32Array(4096);
  block.set([-1, 1]);
  return {
    emit() {
      processor.onaudioprocess?.({ inputBuffer: { getChannelData: () => block } } as unknown as AudioProcessingEvent);
    },
    stops: () => stops,
    interrupt: () => track.onended?.(),
    assertReleased() {
      assert.equal(stops, 1);
      assert.equal(closes, 1);
      assert.equal(track.onended, null);
      assert.equal(processor.onaudioprocess, null);
    },
  };
}

test('Given explicit NVIDIA When speech exceeds 65 seconds Then retain the entire WAV', async (t) => {
  const audio = installCapture(t);
  const recorder = createPromptAudioRecorder(error => assert.fail(String(error)));
  await recorder.start();
  for (let i = 0; i < 256; i++) audio.emit();
  const capture = await recorder.stop();
  audio.assertReleased();
  assert.equal(capture.mimeType, 'audio/wav');
  assert.equal(Buffer.from(capture.base64Data, 'base64').length, 44 + 256 * 4096 * 2);
});

test('Given explicit NVIDIA When WAV exceeds the 64 MiB transport limit Then release and fail without truncation', async (t) => {
  const audio = installCapture(t);
  const errors: unknown[] = [];
  const recorder = createPromptAudioRecorder(error => errors.push(error));
  await recorder.start();
  for (let i = 0; i < 8191; i++) audio.emit();
  assert.equal(errors.length, 0);
  audio.emit();
  audio.emit();
  assert.equal(errors.length, 1);
  assert.match(String(errors[0]), /NVIDIA.*64 MiB/);
  audio.assertReleased();
  await assert.rejects(recorder.stop());
});

async function installLocal(t: test.TestContext, intercept?: (command: string) => Promise<unknown> | undefined) {
  const audio = installCapture(t);
  const { createLiveDictation } = await import('./liveDictation');
  const commands: string[] = [];
  const updates: string[] = [];
  const errors: unknown[] = [];
  const attemptId = 'synthetic';
  let sequence = 0;
  Object.assign(window, { __TAURI_INTERNALS__: {
    async invoke(cmd: string, args: Record<string, any>) {
      commands.push(cmd);
      const deferred = intercept?.(cmd);
      if (deferred) return deferred;
      switch (cmd) {
        case 'start_prompt_dictation':
          assert.deepEqual(args, { attemptId, languageCode: 'en-US' });
          return;
        case 'push_prompt_dictation': {
          const { base64Data, ...metadata } = args.input;
          assert.deepEqual(metadata, { attemptId, sequence, sampleRate: 16_000 });
          const pcm = Buffer.from(base64Data, 'base64');
          assert.equal(pcm.length, 4096 * 2);
          assert.equal(pcm.readInt16LE(0), -32768);
          assert.equal(pcm.readInt16LE(2), 32767);
          sequence++;
          return { attemptId, committed: sequence === 1 ? 'two holes' : '', provisional: sequence === 1 ? ' six' : ' 6.5 mm' };
        }
        case 'finish_prompt_dictation':
          assert.deepEqual(args, { attemptId, sequence });
          return { attemptId, provider: 'local', model: 'test', text: 'two holes 6.5 mm' };
        case 'cancel_prompt_transcription':
          assert.deepEqual(args, { attemptId });
          return;
        default: assert.fail(`Unexpected invocation: ${cmd}`);
      }
    },
  } });
  const session = createLiveDictation({
    attemptId, languageCode: 'en-US',
    onUpdate: ({ committed, provisional }) => updates.push(committed + provisional),
    onError: error => errors.push(error),
  });
  return { ...audio, session, commands, updates, errors };
}

const flush = () => new Promise<void>(resolve => setImmediate(resolve));

test('Given 65.536 s of live PCM When releasing Then ordered previews arrive before one final flush', async (t) => {
  const { session, emit, updates, errors, commands, assertReleased } = await installLocal(t);
  await session.start();
  for (let i = 0; i < 256; i++) {
    emit();
    if (i % 8 === 0) await flush();
  }
  assert.deepEqual(updates.slice(0, 2), ['two holes six', ' 6.5 mm']);
  assert.equal(updates.length, 249);
  assert.equal(commands.includes('finish_prompt_dictation'), false);
  const final = session.stop();
  assertReleased();
  assert.equal((await session.stop()).text, 'two holes 6.5 mm');
  await final;
  assert.equal(updates.length, 256);
  assert.deepEqual(errors, []);
  assert.deepEqual(commands, ['start_prompt_dictation', ...Array(256).fill('push_prompt_dictation'), 'finish_prompt_dictation']);
});

test('Given an overloaded decoder When blocks arrive Then stop and discard queued blocks and late replies', async (t) => {
  let respond!: (value: unknown) => void;
  const { session, emit, commands, stops, errors, updates } = await installLocal(t, command =>
    command === 'push_prompt_dictation' ? new Promise(resolve => { respond = resolve; }) : undefined);
  await session.start();
  for (let i = 0; i < 64; i++) emit();
  assert.equal(stops(), 1);
  assert.equal(errors.length, 1);
  assert.match(String(errors[0]), /keep up/);
  respond({ attemptId: 'synthetic', committed: 'late', provisional: '' });
  await flush();
  assert.deepEqual(updates, []);
  assert.deepEqual(commands, ['start_prompt_dictation', 'push_prompt_dictation', 'cancel_prompt_transcription']);
});

test('Given canceled startup When decoder still opens Then dispose the late session', async (t) => {
  let ready!: () => void;
  const { session, commands, stops, errors } = await installLocal(t, command =>
    command === 'start_prompt_dictation' ? new Promise<void>(resolve => { ready = resolve; }) : undefined);
  const started = session.start();
  session.cancel();
  session.cancel();
  assert.deepEqual(commands, ['start_prompt_dictation', 'cancel_prompt_transcription']);
  ready();
  await started;
  assert.equal(stops(), 0);
  assert.deepEqual(errors, []);
  assert.deepEqual(commands, ['start_prompt_dictation', 'cancel_prompt_transcription', 'cancel_prompt_transcription']);
});

for (const attemptId of ['old', undefined]) {
  test(`Given a preview with ${attemptId ? 'stale' : 'missing'} identity When draining Then discard and release locally`, async (t) => {
    const { session, emit, commands, updates, assertReleased } = await installLocal(t, command =>
      command === 'push_prompt_dictation' ? Promise.resolve({ attemptId, committed: 'stale', provisional: '' }) : undefined);
    await session.start();
    emit();
    await assert.rejects(session.stop(), /match/);
    assertReleased();
    assert.deepEqual(updates, []);
    assert.deepEqual(commands, ['start_prompt_dictation', 'push_prompt_dictation', 'cancel_prompt_transcription']);
  });
}

test('Given cancellation during startup When startup aborts Then only one cancel is needed', async (t) => {
  let abort!: () => void;
  const { session, commands } = await installLocal(t, command => command === 'start_prompt_dictation'
    ? new Promise((_resolve, reject) => { abort = () => reject(new Error('Canceled')); }) : undefined);
  const started = session.start();
  session.cancel();
  abort();
  await assert.rejects(started, /Canceled/);
  assert.deepEqual(commands, ['start_prompt_dictation', 'cancel_prompt_transcription']);
});

test('Given cancellation during finalization When the result arrives Then discard it without restarting capture', async (t) => {
  let reply!: (value: unknown) => void;
  const { session, commands, assertReleased, emit } = await installLocal(t, command =>
    command === 'finish_prompt_dictation' ? new Promise(resolve => { reply = resolve; }) : undefined);
  await session.start();
  emit();
  const final = session.stop();
  await flush();
  session.cancel();
  reply({ attemptId: 'synthetic', text: 'late' });
  await assert.rejects(final, /canceled/);
  assertReleased();
  assert.deepEqual(commands, ['start_prompt_dictation', 'push_prompt_dictation', 'finish_prompt_dictation', 'cancel_prompt_transcription']);
});

test('Given a disconnected microphone When streaming Then release the device and discard local audio', async (t) => {
  const { session, commands, errors, assertReleased, emit, interrupt } = await installLocal(t);
  await session.start();
  emit();
  interrupt();
  await flush();
  assertReleased();
  assert.match(String(errors[0]), /interrupted/);
  assert.deepEqual(commands, ['start_prompt_dictation', 'push_prompt_dictation', 'cancel_prompt_transcription']);
});

test('Given a disconnected microphone When recording for NVIDIA Then discard the entire WAV', async (t) => {
  const audio = installCapture(t);
  const errors: unknown[] = [];
  const recorder = createPromptAudioRecorder(error => errors.push(error));
  await recorder.start();
  audio.emit();
  audio.interrupt();
  audio.assertReleased();
  assert.match(String(errors[0]), /interrupted/);
  await assert.rejects(recorder.stop());
});
