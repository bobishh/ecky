import type { DialogueState } from '../composables/dialogueState';
import type { SttEngine } from '../tauri/contracts';

const NVIDIA_WAV_LIMIT = 64 * 1024 * 1024;
const WAV_HEADER = 44;

export function supportsPromptVoiceInput(dialogueState: DialogueState, engine: SttEngine = 'local'): boolean {
  return dialogueState.mode === 'generate' || (dialogueState.mode === 'provider' && engine === 'local');
}

export interface PromptAudioCapture {
  base64Data: string;
  mimeType: string;
}

export interface PromptAudioRecorder<Result = PromptAudioCapture> {
  start(): Promise<void>;
  stop(): Promise<Result>;
  cancel(): void;
}

type Samples = (samples: Float32Array, sampleRate: number) => void;

interface PcmInput {
  start(onSamples: Samples, onError: (error: unknown) => void): Promise<void>;
  stop(): Promise<unknown>;
  cancel(): void;
}

type PushToTalkWindow = Window &
  typeof globalThis & {
    __ECKY_TEST_AUDIO_RECORDER__?: PromptAudioRecorder & PcmInput;
    webkitAudioContext?: typeof AudioContext;
  };

function pushToTalkWindow(): PushToTalkWindow | null {
  if (typeof window === 'undefined') return null;
  return window as PushToTalkWindow;
}

export function bytesToBase64(bytes: Uint8Array): string {
  let encoded = '';
  // Multiple of three keeps padding in the last block only.
  const chunkSize = 0x6000;
  for (let i = 0; i < bytes.length; i += chunkSize) {
    encoded += btoa(String.fromCharCode(...bytes.subarray(i, i + chunkSize)));
  }
  return encoded;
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

function writeAscii(view: DataView, offset: number, value: string) {
  for (let i = 0; i < value.length; i += 1) {
    view.setUint8(offset + i, value.charCodeAt(i));
  }
}

export function encodePcm16Wav(chunks: Uint8Array[], sampleRate: number): Uint8Array {
  const bytesPerSample = 2;
  const dataBytes = chunks.reduce((sum, chunk) => sum + chunk.length, 0);
  const buffer = new ArrayBuffer(WAV_HEADER + dataBytes);
  const view = new DataView(buffer);

  writeAscii(view, 0, 'RIFF');
  view.setUint32(4, 36 + dataBytes, true);
  writeAscii(view, 8, 'WAVE');
  writeAscii(view, 12, 'fmt ');
  view.setUint32(16, 16, true);
  view.setUint16(20, 1, true);
  view.setUint16(22, 1, true);
  view.setUint32(24, sampleRate, true);
  view.setUint32(28, sampleRate * bytesPerSample, true);
  view.setUint16(32, bytesPerSample, true);
  view.setUint16(34, 16, true);
  writeAscii(view, 36, 'data');
  view.setUint32(40, dataBytes, true);

  const wav = new Uint8Array(buffer);
  let offset = WAV_HEADER;
  for (const chunk of chunks) {
    wav.set(chunk, offset);
    offset += chunk.length;
  }
  return wav;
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

// Only the explicitly selected NVIDIA adapter accepts a complete WAV.
export function createPromptAudioRecorder(onError: (error: unknown) => void): PromptAudioRecorder {
  const mock = pushToTalkWindow()?.__ECKY_TEST_AUDIO_RECORDER__;
  if (mock) return mock;
  const input = new BrowserPcmInput();
  const chunks: Uint8Array[] = [];
  let sampleRate = 0;
  let size = WAV_HEADER;
  function cancel() {
    input.cancel();
    chunks.length = 0;
  }
  function fail(error: unknown) {
    cancel();
    onError(error);
  }
  return {
    cancel,
    start: () => input.start((samples, rate) => {
      size += samples.length * 2;
      if (size > NVIDIA_WAV_LIMIT) {
        fail(new Error('Recording exceeds the NVIDIA Speech 64 MiB limit. Use local dictation or split your recording.'));
        return;
      }
      sampleRate = rate;
      chunks.push(encodePcm16(samples));
    }, fail),
    async stop() {
      try {
        await input.stop();
        if (!chunks.length) throw new Error('Microphone recording failed: no audio captured.');
        const wav = encodePcm16Wav(chunks, sampleRate);
        return { base64Data: bytesToBase64(wav), mimeType: 'audio/wav' };
      } finally {
        chunks.length = 0;
      }
    },
  };
}
