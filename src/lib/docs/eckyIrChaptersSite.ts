import {
  docsHeadingSlug,
  escapeHtml,
  parseDocsDocument,
  renderMarkdownFragment,
} from './eckyIrGuide';
import {
  normalizeDocsBasePath,
  renderDocsDocumentShell,
  type DocsNavItem,
  type DocsSearchEntry,
} from './docsTheme';

export type StaticChapterCheckpoint = {
  id: string;
  source: string;
  code: string;
  assetPath?: string;
};

export type StaticChapter = {
  id: string;
  sectionSlug: string;
  title: string;
  markdown: string;
  checkpoints: StaticChapterCheckpoint[];
};

export type ChaptersSiteOptions = {
  basePath: string;
  epubPath: string;
  introductionMarkdown?: string;
};

export function buildChaptersSitePages(
  chapters: StaticChapter[],
  options: ChaptersSiteOptions,
): Map<string, string> {
  const pages = new Map<string, string>();
  pages.set('chapters/index.html', buildChaptersIndexHtml(chapters, options));
  for (const chapter of chapters) {
    pages.set(
      `chapters/${chapter.sectionSlug}/index.html`,
      buildChapterHtml(chapter, chapters, options),
    );
  }
  return pages;
}

export function buildChaptersIndexHtml(
  chapters: StaticChapter[],
  options: ChaptersSiteOptions,
): string {
  const base = normalizeDocsBasePath(options.basePath);
  const cards = chapters
    .map(
      (chapter, index) => `<a class="docs-pager__link" href="${chapterRoute(chapter, options)}">
        <span>Chapter ${String(index + 1).padStart(2, '0')}</span>
        <strong>${escapeHtml(stripChapterPrefix(chapter.title))}</strong>
      </a>`,
    )
    .join('');
  const introduction = parseDocsDocument(options.introductionMarkdown ?? '# Parametric Craft');

  const mainHtml = `
    <section class="docs-main__section">
      <p class="docs-main__eyebrow">ECKY CAD / BOOK</p>
      <h1 class="docs-main__heading">${escapeHtml(introduction.title)}</h1>
      <div class="docs-main__body">${introduction.summaryHtml}</div>
      <nav class="docs-pager docs-pager--chapters" aria-label="Chapters">${cards}</nav>
    </section>
  `;

  return renderDocsDocumentShell({
    pageTitle: `${introduction.title} · Ecky CAD`,
    metaDescription: 'Learn parametric CAD in Ecky through eight real printable and mechanical objects.',
    basePath: options.basePath,
    epubPath: options.epubPath,
    activeNav: 'chapters',
    headerTitle: 'Parametric Craft',
    headerTitleHref: `${base}/chapters/`,
    tocHeading: 'Parametric Craft',
    tocAriaLabel: 'Book chapters',
    tocItems: buildChapterToc(chapters, options, null),
    mainHtml,
    footerLabel: 'Ecky CAD · Parametric Craft',
    footerLinkHref: `${base}/`,
    footerLinkText: 'Language Reference',
    includeAnalytics: true,
  });
}

function buildChapterHtml(
  chapter: StaticChapter,
  chapters: StaticChapter[],
  options: ChaptersSiteOptions,
): string {
  const base = normalizeDocsBasePath(options.basePath);
  const index = chapters.findIndex((candidate) => candidate.id === chapter.id);
  const previous = index > 0 ? chapters[index - 1] : null;
  const next = index < chapters.length - 1 ? chapters[index + 1] : null;
  const totalStr = String(chapters.length).padStart(2, '0');
  const sourceBlocks = uniqueSources(chapter.checkpoints).map((checkpoint) => renderSource(checkpoint)).join('');

  const mainHtml = `
    <section class="docs-main__section">
      <p class="docs-main__eyebrow">CHAPTER ${String(index + 1).padStart(2, '0')} / ${totalStr}</p>
      <h1 class="docs-main__heading">${escapeHtml(chapter.title)}</h1>
      <div class="docs-main__body">${renderChapterContents(chapter.markdown)}${renderChapterMarkdown(chapter.markdown)}</div>
      ${sourceBlocks ? `<section class="docs-chapter-sources" aria-label="Ecky sources"><h2>Complete examples</h2>${sourceBlocks}</section>` : ''}
    </section>
    ${renderPager(previous, next, options)}
  `;

  return renderDocsDocumentShell({
    pageTitle: `${chapter.title} · Parametric Craft`,
    metaDescription: 'Learn parametric CAD in Ecky with studio renders, technical diagrams, and downloadable .ecky models.',
    basePath: options.basePath,
    epubPath: options.epubPath,
    activeNav: 'chapters',
    headerTitle: 'Parametric Craft',
    headerTitleHref: `${base}/chapters/`,
    tocHeading: 'Parametric Craft',
    tocAriaLabel: 'Book chapters',
    tocItems: buildChapterToc(chapters, options, chapter.id),
    mainHtml,
    footerLabel: 'Ecky CAD · Parametric Craft',
    footerLinkHref: `${base}/`,
    footerLinkText: 'Language Reference',
    includeAnalytics: true,
  });
}

export function buildChapterSearchEntries(
  chapters: StaticChapter[],
  options: ChaptersSiteOptions,
): DocsSearchEntry[] {
  const entries: DocsSearchEntry[] = [];
  for (const chapter of chapters) {
    const route = chapterRoute(chapter, options);
    const body = chapter.markdown
      .replace(/^---\s*\n[\s\S]*?\n---\s*\n/, '')
      .replace(/^#\s+.+\n+/, '');
    const firstPara = body
      .replace(/```[\s\S]*?```/g, '')
      .split('\n')
      .map((line) => line.trim())
      .find((line) => line && !line.startsWith('#') && !line.startsWith('!'));

    entries.push({
      title: chapter.title,
      section: 'Book',
      kind: 'chapter',
      url: route,
      excerpt: (firstPara ?? '').replace(/[`*_]/g, '').slice(0, 120),
    });

    for (const match of body.matchAll(/^##\s+(.+?)(?:\s*\{#([a-z0-9-]+)\})?$/gm)) {
      const title = (match[1] ?? '').trim();
      const id = match[2] || docsHeadingSlug(title);
      entries.push({
        title: title.replaceAll('`', ''),
        section: chapter.title,
        kind: 'chapter',
        url: `${route}#${id}`,
        excerpt: `Section in ${chapter.title}`,
      });
    }
  }
  return entries;
}

function buildChapterToc(
  chapters: StaticChapter[],
  options: ChaptersSiteOptions,
  activeId: string | null,
): DocsNavItem[] {
  const base = normalizeDocsBasePath(options.basePath);
  return [
    {
      href: `${base}/chapters/`,
      label: 'Introduction',
      current: activeId === null,
    },
    ...chapters.map((chapter) => ({
      href: chapterRoute(chapter, options),
      label: chapter.title,
      current: chapter.id === activeId,
      slug: chapter.sectionSlug,
    })),
  ];
}

function stripChapterPrefix(title: string): string {
  return title.replace(/^Chapter\s+\d+:\s*/i, '');
}

function renderChapterMarkdown(markdown: string): string {
  const withoutFrontMatter = markdown.replace(/^---\s*\n[\s\S]*?\n---\s*\n/, '');
  const withoutTitle = withoutFrontMatter.replace(/^#\s+.+\n+/, '');
  const normalizedHeadings = withoutTitle
    .replace(/^###\s+/gm, '#### ')
    .replace(/^##\s+/gm, '### ');
  return renderMarkdownFragment(normalizedHeadings);
}

function renderChapterContents(markdown: string): string {
  const headings = [...markdown.matchAll(/^## (.+?)(?: \{#([a-z0-9-]+)\})?$/gm)];
  if (!headings.length) return '';
  return `<nav class="chapter-contents" aria-label="On this page"><span>On this page</span>${headings
    .map(([, title, id]) => `<a href="#${id || docsHeadingSlug(title)}">${escapeHtml(title.replaceAll('`', ''))}</a>`)
    .join('')}</nav>`;
}

function uniqueSources(checkpoints: StaticChapterCheckpoint[]): StaticChapterCheckpoint[] {
  const bySource = new Map<string, StaticChapterCheckpoint>();
  for (const checkpoint of checkpoints) {
    const existing = bySource.get(checkpoint.source);
    if (existing) {
      bySource.set(checkpoint.source, { ...existing, id: `${existing.id} ${checkpoint.id}` });
    } else {
      bySource.set(checkpoint.source, checkpoint);
    }
  }
  return [...bySource.values()];
}

function renderSource(checkpoint: StaticChapterCheckpoint): string {
  const asset = checkpoint.assetPath
    ? `<figure><img src="${escapeHtml(checkpoint.assetPath)}" alt="Rendered ${escapeHtml(checkpoint.id)} checkpoint" /></figure>`
    : '';
  return `<article class="docs-chapter-source" data-checkpoint-id="${escapeHtml(checkpoint.id)}" data-checkpoint-source="${escapeHtml(checkpoint.source)}">
    <h3><code>${escapeHtml(checkpoint.source)}</code></h3>${asset}
    <pre><code class="language-ecky">${escapeHtml(checkpoint.code)}</code></pre>
  </article>`;
}

function renderPager(
  previous: StaticChapter | null,
  next: StaticChapter | null,
  options: ChaptersSiteOptions,
): string {
  const previousLink = previous
    ? `<a class="docs-pager__link docs-pager__link--previous" href="${chapterRoute(previous, options)}"><span>Previous</span><strong>← ${escapeHtml(previous.title)}</strong></a>`
    : '<span></span>';
  const nextLink = next
    ? `<a class="docs-pager__link docs-pager__link--next" href="${chapterRoute(next, options)}"><span>Next</span><strong>${escapeHtml(next.title)} →</strong></a>`
    : '<span></span>';
  return `<nav class="docs-pager" aria-label="Chapter navigation">${previousLink}${nextLink}</nav>`;
}

function chapterRoute(chapter: StaticChapter, options: ChaptersSiteOptions): string {
  return `${normalizeDocsBasePath(options.basePath)}/chapters/${chapter.sectionSlug}/`;
}
