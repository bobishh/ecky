import {
  docsHeadingSlug,
  escapeHtml,
  resolveSection,
  type DocsDocument,
  type DocsSection,
} from './eckyIrGuide';
import {
  buildUnifiedDocsClientScript,
  normalizeDocsBasePath,
  renderDocsDocumentShell,
  type DocsSearchEntry,
} from './docsTheme';

export type DocsSiteOptions = {
  basePath: string;
  rawMarkdownPath: string;
  epubPath: string;
};

export function buildDocsSitePages(
  doc: DocsDocument,
  options: DocsSiteOptions,
): Map<string, string> {
  const pages = new Map<string, string>();
  doc.sections.forEach((section, index) => {
    const outputPath = index === 0 ? 'index.html' : `${section.slug}/index.html`;
    pages.set(outputPath, buildDocsSiteHtml(doc, options, section.slug));
  });
  return pages;
}

export function buildDocsSiteHtml(
  doc: DocsDocument,
  options: DocsSiteOptions,
  activeSlug?: string,
): string {
  const active = resolveSection(doc.sections, activeSlug);
  if (!active) throw new Error('Docs reference has no sections');

  const activeIndex = doc.sections.findIndex((section) => section.slug === active.slug);
  const previous = activeIndex > 0 ? doc.sections[activeIndex - 1] : null;
  const next = activeIndex < doc.sections.length - 1 ? doc.sections[activeIndex + 1] : null;
  const referenceRoutes = buildReferenceRoutes(doc.sections, options);
  const bodyHtml = rewriteReferenceLinks(active.bodyHtml, referenceRoutes);
  const statusBadge = active.status === 'pending' ? '<span class="docs-status">Pending</span>' : '';

  const mainHtml = `
    ${activeIndex === 0 ? `<div class="docs-summary">${doc.summaryHtml}</div>` : ''}
    <section class="docs-main__section" id="${escapeHtml(active.slug)}">
      <p class="docs-main__eyebrow">REFERENCE / ${String(activeIndex + 1).padStart(2, '0')} OF ${String(doc.sections.length).padStart(2, '0')}</p>
      <h1 class="docs-main__heading">${escapeHtml(active.title)}${statusBadge}</h1>
      <div class="docs-main__body">${bodyHtml}</div>
    </section>
    ${renderPager(previous, next, doc.sections, options)}
  `;

  return renderDocsDocumentShell({
    pageTitle: `${active.title} · ${doc.title}`,
    metaDescription: 'Ecky CAD language forms, signatures, selectors, and verification grammar.',
    basePath: options.basePath,
    epubPath: options.epubPath,
    rawMarkdownPath: options.rawMarkdownPath,
    activeNav: 'reference',
    headerTitle: doc.title,
    headerTitleHref: sectionRoute(doc.sections[0], doc.sections, options),
    tocHeading: doc.title,
    tocAriaLabel: 'Reference contents',
    tocItems: doc.sections.map((section) => ({
      href: sectionRoute(section, doc.sections, options),
      label: section.title,
      badge: section.status === 'pending' ? 'pending' : undefined,
      current: section.slug === active.slug,
      slug: section.slug,
    })),
    mainHtml,
    footerLabel: doc.title,
    footerLinkHref: options.rawMarkdownPath,
    footerLinkText: 'Raw Markdown',
  });
}

export function buildDocsClientScript(): string {
  return buildUnifiedDocsClientScript();
}

export function buildReferenceSearchEntries(
  doc: DocsDocument,
  options: DocsSiteOptions,
): DocsSearchEntry[] {
  const entries: DocsSearchEntry[] = [];
  for (const section of doc.sections) {
    const route = sectionRoute(section, doc.sections, options);
    const firstParagraph = section.bodyMarkdown
      .replace(/```[\s\S]*?```/g, '')
      .split('\n')
      .map((line) => line.trim())
      .find((line) => line && !line.startsWith('#') && !line.startsWith('|') && !line.startsWith('!'));

    entries.push({
      title: section.title,
      section: 'Language Reference',
      kind: 'reference',
      url: route,
      excerpt: stripInlineMarkdown(firstParagraph ?? '').slice(0, 120),
    });

    const headingMatches = [...section.bodyMarkdown.matchAll(/^###\s+(.+)$/gm)];
    for (const match of headingMatches) {
      const raw = match[1]?.trim() ?? '';
      if (!raw) continue;
      const cleanTitle = raw.replace(/\s*\{#[a-z0-9-]+\}$/, '').replaceAll('`', '');
      const slug = docsHeadingSlug(raw.replace(/\s*\{#[a-z0-9-]+\}$/, ''));
      const after = section.bodyMarkdown.slice((match.index ?? 0) + match[0].length, (match.index ?? 0) + 320);
      const snippetLine = after
        .replace(/```[\s\S]*?```/g, '')
        .split('\n')
        .map((line) => line.trim())
        .find((line) => line && !line.startsWith('#'));

      entries.push({
        title: cleanTitle,
        section: section.title,
        kind: raw.startsWith('`') ? 'op' : 'reference',
        url: `${route}#${slug}`,
        excerpt: stripInlineMarkdown(snippetLine ?? '').slice(0, 120),
      });
    }
  }
  return entries;
}

function stripInlineMarkdown(text: string): string {
  return text
    .replace(/\[([^\]]+)\]\([^)]+\)/g, '$1')
    .replace(/[`*_]/g, '')
    .trim();
}

function renderPager(
  previous: DocsSection | null,
  next: DocsSection | null,
  sections: DocsSection[],
  options: DocsSiteOptions,
): string {
  const previousLink = previous
    ? `<a class="docs-pager__link docs-pager__link--previous" href="${sectionRoute(previous, sections, options)}"><span>Previous</span><strong>← ${escapeHtml(previous.title)}</strong></a>`
    : '<span></span>';
  const nextLink = next
    ? `<a class="docs-pager__link docs-pager__link--next" href="${sectionRoute(next, sections, options)}"><span>Next</span><strong>${escapeHtml(next.title)} →</strong></a>`
    : '<span></span>';
  return `<nav class="docs-pager" aria-label="Section navigation">${previousLink}${nextLink}</nav>`;
}

function buildReferenceRoutes(
  sections: DocsSection[],
  options: DocsSiteOptions,
): Map<string, string> {
  const routes = new Map<string, string>();
  for (const section of sections) {
    const route = sectionRoute(section, sections, options);
    const headings = section.bodyMarkdown.matchAll(/^#{3,4}\s+(.+)$/gm);
    for (const heading of headings) {
      const slug = docsHeadingSlug((heading[1] ?? '').replace(/\s*\{#[a-z0-9-]+\}$/, ''));
      if (slug && !routes.has(slug)) routes.set(slug, `${route}#${slug}`);
    }
  }
  return routes;
}

function rewriteReferenceLinks(html: string, routes: Map<string, string>): string {
  return html.replace(/href="#([a-z0-9_-]+)"/g, (match, slug: string) => {
    const route = routes.get(slug);
    return route ? `href="${route}"` : match;
  });
}

function sectionRoute(
  section: DocsSection,
  sections: DocsSection[],
  options: DocsSiteOptions,
): string {
  const base = normalizeDocsBasePath(options.basePath);
  return section.slug === sections[0]?.slug ? `${base}/` : `${base}/${section.slug}/`;
}
