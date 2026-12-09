<script lang="ts">
  import { onMount, untrack } from 'svelte';
  import { invoke } from '@tauri-apps/api/core';
  import { Terminal } from '@xterm/xterm';
  import { FitAddon } from '@xterm/addon-fit';
  import '@xterm/xterm/css/xterm.css';

  let { visible, scope = {} }: { visible: boolean; scope?: Record<string, unknown> } = $props();

  let host: HTMLDivElement;
  let terminal: Terminal;
  let fit: FitAddon;
  let session: number | undefined;
  let destroyed = false;
  let status = $state('Starting shell…');
  let starting = $state(true);
  let live = $state(false);
  let timer: ReturnType<typeof setTimeout>;
  const encoder = new TextEncoder();
  let writes = Promise.resolve();

  function close(id: number) {
    return invoke('project_shell_close', { id }).catch(() => undefined);
  }

  async function read(id: number) {
    try {
      const output = await invoke<{ bytes: number[]; exitCode: number | null }>('project_shell_read', { id });
      if (session !== id) return;
      if (output.bytes.length) {
        await new Promise<void>((done) => terminal.write(Uint8Array.from(output.bytes), done));
      }
      if (session !== id) return;
      if (output.exitCode === null) {
        timer = setTimeout(() => void read(id), output.bytes.length ? 0 : visible ? 40 : 150);
      } else {
        stop(id, `Shell exited with code ${output.exitCode}.`);
      }
    } catch (error) {
      stop(id, String(error));
    }
  }

  function stop(id: number, message: string) {
    if (session !== id) return;
    session = undefined;
    live = false;
    status = message;
    void close(id);
  }

  async function start() {
    starting = true;
    status = 'Starting shell…';
    terminal.reset();
    fit.fit();
    try {
      const id = await invoke<number>('project_shell_open', { ...scope, cols: terminal.cols, rows: terminal.rows });
      if (destroyed) {
        void close(id);
        return;
      }
      session = id;
      live = true;
      status = '';
      if (visible) terminal.focus();
      void read(id);
    } catch (error) {
      status = String(error);
    } finally {
      starting = false;
    }
  }

  function focusAndFit() {
    fit.fit();
    terminal.focus();
  }

  onMount(() => {
    terminal = new Terminal({
      cursorBlink: true,
      fontFamily: 'Menlo, Monaco, Consolas, monospace',
      fontSize: 13,
      scrollback: 5000,
      theme: { background: '#0d1117', foreground: '#e1e9f1', cursor: '#8bb6bc' },
    });
    fit = new FitAddon();
    terminal.loadAddon(fit);
    const element = host;
    terminal.open(element);
    const stopKeyPropagation = (event: KeyboardEvent) => event.stopPropagation();
    element.addEventListener('keydown', stopKeyPropagation);
    terminal.onResize(({ cols, rows }) => {
      const id = session;
      if (id !== undefined) {
        void invoke('project_shell_resize', { id, cols, rows }).catch((error) => {
          if (id === session) status = String(error);
        });
      }
    });
    terminal.onData((data) => {
      const id = session;
      if (id === undefined) return;
      const bytes = encoder.encode(data);
      writes = writes.then(async () => {
        for (let offset = 0; offset < bytes.length && session === id; offset += 4096) {
          await invoke('project_shell_write', { id, bytes: Array.from(bytes.subarray(offset, offset + 4096)) });
        }
      }).catch((error) => {
        if (id === session) status = String(error);
      });
    });
    const observer = new ResizeObserver(() => {
      if (visible) fit.fit();
    });
    observer.observe(element);
    void start();
    return () => {
      destroyed = true;
      clearTimeout(timer);
      if (session !== undefined) void close(session);
      session = undefined;
      observer.disconnect();
      element.removeEventListener('keydown', stopKeyPropagation);
      terminal.dispose();
    };
  });

  $effect(() => {
    if (!visible) return;
    const frame = requestAnimationFrame(() => untrack(focusAndFit));
    return () => cancelAnimationFrame(frame);
  });
</script>

<section class="project-shell" aria-label="Project shell" hidden={!visible}>
  <div class="screen" bind:this={host}></div>
  <div class="status">
    <span role="status">{status}</span>
    {#if !starting && !live}
      <button type="button" class="btn" onclick={() => void start()}>Start shell</button>
    {/if}
  </div>
</section>

<style>
  .project-shell {
    flex: 1;
    display: flex;
    min-width: 0;
    min-height: 0;
    flex-direction: column;
    background: #0d1117;
    color: #e1e9f1;
  }
  .project-shell[hidden] { display: none; }
  .screen { flex: 1; min-height: 0; min-width: 0; overflow: hidden; padding: 8px; }
  .status {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 8px;
    min-height: 28px;
    padding: 0 8px;
    font: 12px Menlo, Monaco, Consolas, monospace;
  }
  .status span { overflow-wrap: anywhere; }
</style>
