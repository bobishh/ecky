<script lang="ts">
  import { DICTATION_PACK_CHANGED, watchDictationPack } from '../audio/dictationPack';
  import { formatBackendError, installDictationPack, removeDictationPack } from '../tauri/client';
  import type { DictationPack } from '../tauri/contracts';

  let { languageCode }: { languageCode: string } = $props();
  let pack = $state.raw<DictationPack | null>(null);
  let busy = $state(false);
  let error = $state('');

  function refreshAll() {
    window.dispatchEvent(new Event(DICTATION_PACK_CHANGED));
  }

  $effect(() => watchDictationPack(
    languageCode,
    (status) => { pack = status; error = ''; },
    (cause) => { error = formatBackendError(cause); },
  ));

  async function changePack() {
    if (busy || !pack) return;
    const language = languageCode;
    busy = true;
    error = '';
    try {
      if (pack.installed) await removeDictationPack(language);
      else await installDictationPack(language);
      refreshAll();
    } catch (cause) {
      if (language === languageCode) error = formatBackendError(cause);
    } finally {
      busy = false;
    }
  }
</script>

<section aria-label="Offline speech pack">
  <div>One download covers English (en-US), Russian (ru-RU) and Ukrainian (uk-UA).</div>
  <div class="pack-status" aria-live="polite">
    {#if pack}
      <div>
        <strong>{pack.installed ? 'Installed' : 'Not installed'}</strong> ·
        {(pack.downloadBytes / 1_000_000).toFixed(1)} MB
        {#if !pack.language} · Unsupported language. Choose a code above.{/if}
      </div>
      <button
        type="button"
        class="btn btn-xs"
        disabled={busy || (!pack.language && !pack.installed)}
        onclick={changePack}
      >
        {#if pack.installed}
          {busy ? 'Removing…' : 'Remove pack'}
        {:else}
          {busy ? 'Downloading…' : error ? 'Retry download' : 'Download pack'}
        {/if}
      </button>
    {:else if error}
      <button type="button" class="btn btn-xs" onclick={refreshAll}>Retry check</button>
    {:else}
      Checking speech pack…
    {/if}
  </div>
  {#if error}<div role="alert">{error}</div>{/if}
  <div>
    <a href="https://github.com/dkaraush/tinyasr/blob/c2e03f26442ab2e4b9e14c3919a85eede2f86d84/LICENSE">TinyASR license</a>
    · <a href="https://github.com/snakers4/silero-vad/blob/446da2ad95fc90d67a3b12e12ea3f5410b9b3ec4/LICENSE">Silero VAD license</a>
  </div>
</section>

<style>
  section {
    display: grid;
    gap: 6px;
    padding: 10px;
    border: 1px solid var(--bg-300);
    font-size: 0.7rem;
    line-height: 1.4;
    color: var(--text-dim);
    overflow-wrap: anywhere;
  }

  .pack-status {
    display: flex;
    gap: 6px;
    align-items: center;
    justify-content: space-between;
    flex-wrap: wrap;
    min-height: 28px;
    color: var(--text);
  }

  button { min-width: 116px; }
  a { color: var(--primary); }
  [role="alert"] { color: var(--red); }
</style>
