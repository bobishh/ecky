import { get, writable } from 'svelte/store';
import type { AgyVoiceSnapshot } from '../tauri/contracts';

type Owner = 'codex' | 'agy' | 'dictation' | 'settings';
const owner = writable<Owner | null>(null);

// Claim before requesting permission. Agy's terminal survives Dialogue and thread changes.
export const microphone = {
  subscribe: owner.subscribe,
  claim(next: Owner): boolean {
    if (get(owner)) return false;
    owner.set(next);
    return true;
  },
  release(current: Owner) {
    if (get(owner) === current) owner.set(null);
  },
  projectAgy(snapshot: AgyVoiceSnapshot | null) {
    switch (snapshot?.phase) {
      case 'waiting':
      case 'starting':
      case 'connecting':
      case 'connected':
        owner.set('agy');
        break;
      default:
        microphone.release('agy');
    }
  },
};
