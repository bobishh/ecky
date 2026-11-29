<script lang="ts">
  import { parseDocsDocument, type DocsSection } from './docs/eckyIrGuide';
  import tutorialMarkdown from '../../public/tutorials/ecky-book.md?raw';

  type OpenAttemptPayload = {
    code: string;
    title: string;
  };

  let {
    onOpenAttempt = undefined,
  }: {
    onOpenAttempt?: (payload: OpenAttemptPayload) => void;
  } = $props();

  const campaign = parseDocsDocument(tutorialMarkdown);
  let selectedSlug = $state<string>(campaign.sections[0]?.slug ?? 'introduction');
  const selectedSection = $derived<DocsSection | null>(
    selectedSlug === 'introduction'
      ? null
      : (campaign.sections.find((section) => section.slug === selectedSlug) ?? campaign.sections[0] ?? null),
  );

  function selectSection(slug: string) {
    selectedSlug = slug;
  }

  function extractSnippets(markdown: string): string[] {
    const matches = markdown.matchAll(/```[a-zA-Z0-9_-]*\n([\s\S]*?)```/g);
    const snippets: string[] = [];
    for (const match of matches) {
      const snippet = match[1]?.trim();
      if (snippet) snippets.push(snippet);
    }
    return snippets;
  }

  function chooseAttemptSnippet(snippets: string[]): string | null {
    return snippets.find((snippet) => /(?:^|\n)\(model\b/.test(snippet)) ?? null;
  }

  function openAttempt() {
    if (!selectedSection) return;
    const snippetList = extractSnippets(selectedSection.bodyMarkdown);
    const snippet = chooseAttemptSnippet(snippetList);
    if (!snippet) return;
    const normalizedTitle = selectedSection.title.replace(/^\s*(?:Level|Chapter)\s+\d{1,2}:\s*/i, '');
    onOpenAttempt?.({
      code: snippet,
      title: normalizedTitle,
    });
  }
</script>

<section class="chapters" aria-label="Ecky campaign chapters">
  <header class="chapters__header">
    <p>Ecky CAD Book</p>
    <h1>Parametric Craft</h1>
  </header>

  <div class="chapters__body">
    <aside class="chapters__list" aria-label="Campaign levels">
      {#if campaign.summaryHtml}
        <button
          type="button"
          class={['chapters__level', selectedSlug === 'introduction' && 'chapters__level--active']}
          onclick={() => selectSection('introduction')}
        >
          Introduction
        </button>
      {/if}
      {#each campaign.sections as section (section.slug)}
        <button
          type="button"
          class={['chapters__level', selectedSection?.slug === section.slug && 'chapters__level--active']}
          onclick={() => selectSection(section.slug)}
        >
          {section.title}
        </button>
      {/each}
    </aside>

    <article class="chapters__content">
      {#if selectedSlug === 'introduction' && campaign.summaryHtml}
        <h2>Introduction</h2>
        {@html campaign.summaryHtml}
      {:else if selectedSection}
        <h2>{selectedSection.title}</h2>
        {@html selectedSection.bodyHtml}
        <div class="chapters__actions">
          <button
            type="button"
            class="chapters__attempt"
            onclick={openAttempt}
            disabled={!selectedSection.snippet || !onOpenAttempt}
          >
            OPEN ATTEMPT IN CODE
          </button>
        </div>
      {:else}
        <p>No campaign lesson selected.</p>
      {/if}
    </article>
  </div>
</section>

<style>
  .chapters {
    height: 100%;
    min-height: 0;
    display: grid;
    grid-template-rows: auto 1fr;
    gap: 14px;
    padding: 14px;
    overflow: hidden;
    border: 1px solid var(--bg-300);
    color: var(--text);
    background: linear-gradient(180deg, #111524 0%, #090c14 100%);
  }

  .chapters__header p {
    margin: 0;
    color: var(--secondary);
    font-size: 11px;
    letter-spacing: 0.14em;
    text-transform: uppercase;
  }

  .chapters__header h1 {
    margin: 6px 0 0;
    font-size: 28px;
    line-height: 1;
  }

  .chapters__body {
    min-height: 0;
    display: grid;
    grid-template-columns: minmax(240px, 280px) minmax(0, 1fr);
    gap: 14px;
    overflow: hidden;
  }

  .chapters__list {
    min-height: 0;
    display: grid;
    gap: 8px;
    align-content: start;
    overflow: auto;
    padding-right: 4px;
  }

  .chapters__content {
    min-height: 0;
    min-width: 0;
    display: grid;
    gap: 14px;
    align-content: start;
    overflow: auto;
  }

  .chapters__level,
  .chapters__attempt {
    width: 100%;
    border: 1px solid var(--bg-300);
    background: rgba(15, 19, 32, 0.92);
    color: var(--text);
    padding: 10px;
    font: inherit;
    cursor: pointer;
  }

  .chapters__level--active {
    border-color: var(--secondary);
    color: var(--secondary);
  }

  .chapters__attempt {
    width: fit-content;
    justify-self: end;
    letter-spacing: 0.08em;
    text-transform: uppercase;
  }

  .chapters__content h2 {
    margin: 0;
    font-size: 22px;
  }

  .chapters__content :global(pre) {
    min-height: 0;
    max-height: 560px;
    overflow: auto;
    border: 1px solid var(--bg-300);
    margin: 0;
    padding: 12px 14px;
    background: #0c0f1b;
    color: #d7dce8;
    font-size: 13px;
    line-height: 1.55;
  }

  .chapters__content :global(blockquote.docs-callout) {
    margin: 6px 0;
    padding: 10px 14px;
    border: 1px solid var(--bg-300);
    border-left: 3px solid var(--primary);
    background: rgba(200, 146, 79, 0.08);
  }

  .chapters__content :global(figure) {
    margin: 6px 0;
  }

  .chapters__content :global(figcaption) {
    margin-top: 6px;
    font-size: 12px;
    color: var(--text-dim);
  }

  .chapters__content :global(img) {
    max-width: 100%;
    height: auto;
    border: 1px solid var(--bg-300);
  }

  .chapters__content :global(.ek-com) { color: #6c7696; font-style: italic; }
  .chapters__content :global(.ek-kw) { color: #e1b766; font-weight: 500; }
  .chapters__content :global(.ek-kind) { color: #d59ad6; }
  .chapters__content :global(.ek-op) { color: #7ac9a8; font-weight: 500; }
  .chapters__content :global(.ek-fn) { color: #8ab4e8; }
  .chapters__content :global(.ek-name) { color: #f4d99e; font-weight: 600; }
  .chapters__content :global(.ek-call) { color: #9fc4f0; }
  .chapters__content :global(.ek-str) { color: #a7d48c; }
  .chapters__content :global(.ek-num) { color: #e89674; }
  .chapters__content :global(.ek-atom) { color: #c7a6ea; }
  .chapters__content :global(.ek-p1) { color: #c8924f; }
  .chapters__content :global(.ek-p2) { color: #7a9ec9; }
  .chapters__content :global(.ek-p3) { color: #6da88d; }

  .chapters__content :global(p),
  .chapters__content :global(li) {
    color: var(--text-dim);
  }

  .chapters__content :global(ol),
  .chapters__content :global(ul) {
    margin-left: 1.25rem;
  }

  @media (max-width: 860px) {
    .chapters__body {
      grid-template-columns: 1fr;
      overflow: visible;
    }

    .chapters__list {
      grid-auto-flow: column;
      grid-auto-columns: minmax(150px, 1fr);
      overflow-x: auto;
      grid-auto-flow: column;
      grid-template-rows: repeat(auto-fill, minmax(0, 1fr));
    }

    .chapters__level {
      min-width: 150px;
    }
  }
</style>
