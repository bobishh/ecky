import { render, waitFor } from '@testing-library/svelte';
import { expect, it, vi } from 'vitest';
import ProviderMarkdown from '../../src/lib/ProviderMarkdown.svelte';
import { renderProviderMermaid } from '../../src/lib/providerMermaid';

vi.mock('../../src/lib/providerMermaid', () => ({
  formatProviderMermaidError: String,
  renderProviderMermaid: vi.fn(async () => '<svg aria-label="Rendered diagram"></svg>'),
}));

it('reuses an unchanged diagram while adjacent Markdown streams in', async () => {
  const diagram = '```mermaid\nflowchart LR\n  A --> B\n```';
  const { container, rerender } = render(ProviderMarkdown, { content: diagram });
  await waitFor(() => expect(container.querySelector('.provider-mermaid svg')).not.toBeNull());

  await rerender({ content: `${diagram}\n\nMore details` });
  await waitFor(() => expect(container.querySelector('.provider-mermaid svg')).not.toBeNull());
  expect(container.textContent).toContain('More details');
  expect(renderProviderMermaid).toHaveBeenCalledTimes(1);
});
