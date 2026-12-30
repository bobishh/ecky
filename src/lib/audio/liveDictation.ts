import {
  cancelPromptTranscription, finishPromptDictation, pushPromptDictation, startPromptDictation,
} from '../tauri/client';
import type { DictationBlock, DictationUpdate, PromptTranscription } from '../tauri/contracts';
import { createPcmInput, encodePcm16, type PromptAudioRecorder } from './pushToTalk';

const MAX_PENDING_BLOCKS = 32;

type Options = {
  attemptId: string;
  languageCode: string;
  onUpdate: (update: DictationUpdate) => void;
  onError: (error: unknown) => void;
};

export function createLiveDictation({
  attemptId, languageCode, onUpdate, onError,
}: Options): PromptAudioRecorder {
  const input = createPcmInput();
  const pending: DictationBlock[] = [];
  let sequence = 0;
  let started = false;
  let closed = false;
  let failure: unknown;
  let draining: Promise<void> | undefined;
  let finishing: Promise<PromptTranscription> | undefined;

  function closeSession() {
    void cancelPromptTranscription(attemptId).catch(() => {});
  }

  function cancel() {
    if (closed) return;
    closed = true;
    pending.length = 0;
    input.cancel();
    if (started) closeSession();
  }

  function fail(error: unknown) {
    if (closed) return;
    failure = error;
    cancel();
    if (!finishing) onError(error);
  }

  function requireActive() {
    if (closed) throw failure ?? new DOMException('Dictation canceled.', 'AbortError');
  }

  function checkResponse(id: string) {
    requireActive();
    if (id !== attemptId) throw new Error('Dictation response did not match the recording. Hold Dictate and try again.');
  }

  // Only one IPC request in flight. Keep its block in the queue until acknowledged.
  async function drain() {
    try {
      while (pending.length) {
        const update = await pushPromptDictation(pending[0]);
        checkResponse(update.attemptId);
        pending.shift();
        onUpdate(update);
      }
    } catch (error) {
      fail(error);
    } finally {
      draining = undefined;
    }
  }

  function enqueue(samples: Float32Array, sampleRate: number) {
    if (closed || finishing) return;
    if (pending.length >= MAX_PENDING_BLOCKS) {
      fail(new Error('Local dictation could not keep up. Close busy apps and try again.'));
      return;
    }
    if (!samples.length || samples.length > 8192) {
      fail(new Error('Unexpected microphone block size. Reconnect your microphone and try again.'));
      return;
    }
    const base64Data = btoa(String.fromCharCode(...encodePcm16(samples)));
    pending.push({ attemptId, sequence: sequence++, sampleRate, base64Data });
    draining ??= drain();
  }

  async function finish() {
    try {
      await input.stop();
      await draining;
      requireActive();
      const result = await finishPromptDictation(attemptId, sequence);
      checkResponse(result.attemptId);
      closed = true;
      return result;
    } catch (error) {
      cancel();
      throw error;
    }
  }

  return {
    async start() {
      requireActive();
      if (started) throw new Error('Dictation is already running.');
      started = true;
      await startPromptDictation(attemptId, languageCode);
      // Cancellation can reach Rust before registration. A late successful open needs cleanup too.
      if (closed) return closeSession();
      try {
        await input.start(enqueue, fail);
      } catch (error) {
        cancel();
        throw error;
      }
    },
    stop: () => finishing ??= finish(),
    cancel,
  };
}
