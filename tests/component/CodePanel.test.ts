import { afterEach, expect, it, vi } from 'vitest';
import { render, waitFor } from '@testing-library/svelte';
import { undo } from '@codemirror/commands';
import { EditorView } from '@codemirror/view';
import CodePanel from '../../src/lib/CodePanel.svelte';

afterEach(() => vi.restoreAllMocks());

it('selects the referenced line when source is already loaded at mount', async () => {
  vi.spyOn(window, 'requestAnimationFrame').mockReturnValue(1);
  const { container } = render(CodePanel, {
    props: { code: '; first\n(param height 80mm)\n; last', sourceLanguage: 'ecky', highlightLine: 2 },
  });
  await waitFor(() => {
    expect(container.querySelector('.cm-activeLine')?.textContent).toBe('(param height 80mm)');
  });
});

it('keeps the referenced line selected when editor language changes', async () => {
  vi.spyOn(window, 'requestAnimationFrame').mockReturnValue(1);
  const { container, rerender } = render(CodePanel, {
    props: { code: '; first\n(param height 80mm)\n; last', sourceLanguage: 'ecky', highlightLine: 2 },
  });
  await rerender({ sourceLanguage: 'legacyPython' });
  await waitFor(() => {
    expect(container.querySelector('.cm-activeLine')?.textContent).toBe('(param height 80mm)');
  });
});

it('keeps edits, selection, and undo history across editor reconfiguration', async () => {
  vi.spyOn(window, 'requestAnimationFrame').mockReturnValue(1);
  const onchange = vi.fn();
  const { container, rerender } = render(CodePanel, {
    props: { code: 'initial', sourceLanguage: 'ecky', onchange },
  });
  const editor = EditorView.findFromDOM(container.querySelector<HTMLElement>('.cm-editor')!)!;
  editor.dispatch({ changes: { from: 7, insert: ' edit' }, selection: { anchor: 12 } });
  expect(onchange).toHaveBeenLastCalledWith('initial edit');

  await rerender({ code: 'initial edit', sourceLanguage: 'legacyPython', readOnly: true });
  expect(editor.state.readOnly).toBe(true);
  expect(editor.state.selection.main.anchor).toBe(12);

  await rerender({ readOnly: false });
  expect(undo(editor)).toBe(true);
  expect(editor.state.doc.toString()).toBe('initial');
});
