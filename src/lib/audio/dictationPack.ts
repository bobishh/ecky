import { getDictationPack } from '../tauri/client';
import type { DictationPack } from '../tauri/contracts';

export const DICTATION_PACK_CHANGED = 'ecky:dictation-pack-changed';

// Rust verifies pack digests. Wait for language edits to settle and ignore superseded checks.
export function watchDictationPack(
  languageCode: string,
  onStatus: (pack: DictationPack | null) => void,
  onError: (error: unknown) => void,
): () => void {
  let timer: ReturnType<typeof setTimeout>;
  let revision = 0;
  function refresh() {
    clearTimeout(timer);
    const check = ++revision;
    onStatus(null);
    timer = setTimeout(async () => {
      try {
        const pack = await getDictationPack(languageCode);
        if (check === revision) onStatus(pack);
      } catch (cause) {
        if (check === revision) onError(cause);
      }
    }, 250);
  }
  window.addEventListener(DICTATION_PACK_CHANGED, refresh);
  refresh();
  return () => {
    revision++;
    clearTimeout(timer);
    window.removeEventListener(DICTATION_PACK_CHANGED, refresh);
  };
}
