import type { DialogueState } from '../composables/dialogueState';
import type { PromptTranscription } from '../tauri/contracts';

export function supportsPromptVoiceInput(dialogueState: DialogueState): boolean {
  return dialogueState.mode === 'generate' || dialogueState.mode === 'provider';
}

export interface PromptAudioRecorder {
  start(): Promise<void>;
  stop(): Promise<PromptTranscription>;
  cancel(): void;
}

type Samples = (samples: Float32Array, sampleRate: number) => void;

interface PcmInput {
  start(onSamples: Samples, onError: (error: unknown) => void): Promise<void>;
  stop(): Promise<void>;
  cancel(): void;
}

type PushToTalkWindow = Window &
  typeof globalThis & {
    __ECKY_TEST_AUDIO_RECORDER__?: PcmInput;
    webkitAudioContext?: typeof AudioContext;
  };

function pushToTalkWindow(): PushToTalkWindow | null {
  if (typeof window === 'undefined') return null;
  return window as PushToTalkWindow;
}

export function encodePcm16(samples: Float32Array): Uint8Array {
  const bytes = new Uint8Array(samples.length * 2);
  const view = new DataView(bytes.buffer);
  for (let i = 0; i < samples.length; i++) {
    const sample = Math.max(-1, Math.min(1, samples[i]));
    view.setInt16(2 * i, sample * (sample < 0 ? 0x8000 : 0x7fff), true);
  }
  return bytes;
}

export function appendTranscriptToPrompt(currentPrompt: string, transcript: string): string {
  const cleanTranscript = transcript.trim();
  if (!cleanTranscript) return currentPrompt;
  if (!currentPrompt.trim()) return cleanTranscript;
  if (/\s$/.test(currentPrompt)) return `${currentPrompt}${cleanTranscript}`;
  return `${currentPrompt} ${cleanTranscript}`;
}

class BrowserPcmInput implements PcmInput {
  private context: AudioContext | null = null;
  private processor: ScriptProcessorNode | null = null;
  private source: MediaStreamAudioSourceNode | null = null;
  private stream: MediaStream | null = null;
  private started = false;
  private canceled = false;

  async start(onSamples: Samples, onError: (error: unknown) => void): Promise<void> {
    try {
      await this.connect(onSamples, onError);
    } catch (error) {
      this.cancel();
      throw error;
    }
  }

  private async connect(onSamples: Samples, onError: (error: unknown) => void) {
    const win = pushToTalkWindow();
    const AudioContextCtor = win?.AudioContext ?? win?.webkitAudioContext;
    if (!AudioContextCtor) {
      throw new Error('Microphone recording failed: AudioContext is unavailable.');
    }
    if (!navigator.mediaDevices?.getUserMedia) {
      throw new Error('Microphone recording failed: mediaDevices.getUserMedia is unavailable.');
    }

    const stream = await navigator.mediaDevices.getUserMedia({
      audio: {
        channelCount: 1,
        echoCancellation: true,
        noiseSuppression: true,
      },
    });
    if (this.canceled) {
      for (const track of stream.getTracks()) track.stop();
      return;
    }
    this.stream = stream;
    const interrupted = () => {
      if (this.stream === stream) onError(new Error('Recording interrupted. Check your microphone and try again.'));
    };
    for (const track of stream.getTracks()) track.onended = interrupted;
    this.context = new AudioContextCtor();
    const sampleRate = this.context.sampleRate;
    if (this.context.state === 'suspended') {
      await this.context.resume();
      if (this.canceled) return;
    }
    this.context.onstatechange = () => {
      if (this.context?.state !== 'running') interrupted();
    };
    this.source = this.context.createMediaStreamSource(this.stream);
    this.processor = this.context.createScriptProcessor(4096, 1, 1);
    this.processor.onaudioprocess = (event) => {
      if (this.stream !== stream) return;
      try {
        onSamples(event.inputBuffer.getChannelData(0), sampleRate);
      } catch (error) {
        onError(error);
      }
    };
    this.source.connect(this.processor);
    this.processor.connect(this.context.destination);
    this.started = true;
  }

  async stop(): Promise<void> {
    if (!this.started) throw new Error('Microphone recording failed: no active recording.');
    await this.cleanup();
  }

  cancel(): void {
    this.canceled = true;
    void this.cleanup();
  }

  private async cleanup() {
    this.started = false;
    if (this.processor) this.processor.onaudioprocess = null;
    try {
      this.processor?.disconnect();
    } catch {
      // Browser node may already be disconnected.
    }
    try {
      this.source?.disconnect();
    } catch {
      // Browser node may already be disconnected.
    }
    for (const track of this.stream?.getTracks() ?? []) {
      track.onended = null;
      track.stop();
    }
    const context = this.context;
    if (context) context.onstatechange = null;
    this.context = null;
    this.processor = null;
    this.source = null;
    this.stream = null;
    if (context && context.state !== 'closed') {
      await context.close().catch(() => undefined);
    }
  }
}

export function createPcmInput(): PcmInput {
  return pushToTalkWindow()?.__ECKY_TEST_AUDIO_RECORDER__ ?? new BrowserPcmInput();
}
