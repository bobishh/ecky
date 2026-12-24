<script lang="ts">
  import { onMount, onDestroy } from 'svelte';
  import { Compartment, EditorState } from '@codemirror/state';
  import { EditorView, basicSetup } from 'codemirror';
  import { python } from '@codemirror/lang-python';
  import { oneDark } from '@codemirror/theme-one-dark';
  import type { ViewUpdate } from '@codemirror/view';
  import { eckyLanguageSupport } from './eckyLanguage';
  import { usesPythonEditorMode } from './codeEditorMode';

  let {
    code = $bindable(''),
    sourceLanguage = null,
    readOnly = false,
    onchange,
    highlightLine = null,
  }: {
    code?: string;
    sourceLanguage?: string | null;
    readOnly?: boolean;
    onchange?: (code: string) => void;
    highlightLine?: number | null;
  } = $props();

  let editorContainer: HTMLDivElement;
  let view: EditorView | null = null;
  const language = new Compartment();
  const editability = new Compartment();

  function languageExtension(source: string | null) {
    if (usesPythonEditorMode(source)) return python();
    if (source === 'ecky') return eckyLanguageSupport();
    return [];
  }

  function editabilityExtensions(readonly: boolean) {
    return [EditorState.readOnly.of(readonly), EditorView.editable.of(!readonly)];
  }

  function editorExtensions() {
    return [
      basicSetup,
      language.of(languageExtension(sourceLanguage)),
      editability.of(editabilityExtensions(readOnly)),
      oneDark,
      EditorView.updateListener.of((update: ViewUpdate) => {
        if (update.docChanged) {
          const newCode = update.state.doc.toString();
          if (newCode !== code) {
            code = newCode;
            if (onchange) onchange(newCode);
          }
        }
      }),
      EditorView.theme({
        '&': { height: '100%', fontSize: '14px', fontFamily: 'var(--font-mono)' },
        '.cm-scroller': { overflow: 'auto' },
        '.cm-ecky-comment': { color: '#6e7b95', fontStyle: 'italic' },
        '.cm-ecky-keyword': { color: '#d4a04f', fontWeight: '700' },
        '.cm-ecky-kind': { color: '#d98f70', fontWeight: '700' },
        '.cm-ecky-op': { color: '#62b6ab' },
        '.cm-ecky-helper': { color: '#a98fd1' },
        '.cm-ecky-name': { color: '#f0d49a', fontWeight: '700' },
        '.cm-ecky-call': { color: '#e2c089' },
        '.cm-ecky-number': { color: '#7db2d7' },
        '.cm-ecky-string': { color: '#8ebf86' },
        '.cm-ecky-atom': { color: '#cf8d5a' },
        '.cm-ecky-symbol': { color: '#d7deea' },
        '.cm-ecky-paren-1': { color: '#8a93ad' },
        '.cm-ecky-paren-2': { color: '#7fa3a0' },
        '.cm-ecky-paren-3': { color: '#9d8fbd' },
      }),
    ];
  }

  onMount(() => {
    const startState = EditorState.create({
      doc: code,
      extensions: editorExtensions(),
    });

    view = new EditorView({
      state: startState,
      parent: editorContainer
    });
    focusHighlightedLine();
  });

  onDestroy(() => {
    if (view) {
      view.destroy();
    }
  });

  function focusHighlightedLine() {
    if (!view || highlightLine === null || highlightLine <= 0) return;
    const line = view.state.doc.line(Math.min(highlightLine, view.state.doc.lines));
    view.dispatch({
      selection: { anchor: line.from, head: line.to },
      scrollIntoView: true,
    });
    view.focus();
  }

  // Watch for external code changes (e.g. loading a different version)
  $effect(() => {
    if (view && view.state.doc.toString() !== code) {
      view.dispatch({
        changes: { from: 0, to: view.state.doc.length, insert: code },
      });
      focusHighlightedLine();
    }
  });

  // Scroll editor to a highlighted line (e.g. on compile error)
  $effect(() => {
    focusHighlightedLine();
  });

  $effect(() => {
    view?.dispatch({ effects: language.reconfigure(languageExtension(sourceLanguage)) });
  });

  $effect(() => {
    view?.dispatch({ effects: editability.reconfigure(editabilityExtensions(readOnly)) });
  });
</script>

<div class="code-panel code-container">
  <div class="code-editor" bind:this={editorContainer}></div>
</div>

<style>
  .code-panel {
    height: 100%;
    width: 100%;
    background: var(--bg-100);
    display: flex;
    flex-direction: column;
    overflow: hidden;
  }

  .code-editor {
    flex: 1;
    min-height: 0;
    overflow: hidden;
  }

  .code-panel :global(.cm-editor) {
    height: 100%;
    outline: none !important;
  }

  .code-panel :global(.cm-editor .cm-ecky-comment) {
    color: #6e7b95 !important;
  }

  .code-panel :global(.cm-editor .cm-ecky-keyword) {
    color: #d4a04f !important;
    font-weight: 700 !important;
  }

  .code-panel :global(.cm-editor .cm-ecky-number) {
    color: #7db2d7 !important;
  }

  .code-panel :global(.cm-editor .cm-ecky-string) {
    color: #8ebf86 !important;
  }

  .code-panel :global(.cm-editor .cm-ecky-atom) {
    color: #cf8d5a !important;
  }

  .code-panel :global(.cm-editor .cm-ecky-symbol) {
    color: #d7deea !important;
  }

  .code-panel :global(.cm-editor .cm-ecky-kind) {
    color: #d98f70 !important;
    font-weight: 700 !important;
  }

  .code-panel :global(.cm-editor .cm-ecky-op) {
    color: #62b6ab !important;
  }

  .code-panel :global(.cm-editor .cm-ecky-helper) {
    color: #a98fd1 !important;
  }

  .code-panel :global(.cm-editor .cm-ecky-name) {
    color: #f0d49a !important;
    font-weight: 700 !important;
  }

  .code-panel :global(.cm-editor .cm-ecky-call) {
    color: #e2c089 !important;
  }

  .code-panel :global(.cm-editor .cm-ecky-paren-1) {
    color: #8a93ad !important;
  }

  .code-panel :global(.cm-editor .cm-ecky-paren-2) {
    color: #7fa3a0 !important;
  }

  .code-panel :global(.cm-editor .cm-ecky-paren-3) {
    color: #9d8fbd !important;
  }
</style>
