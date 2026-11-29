import { Marked, type Tokens } from 'marked';
import { highlightEckyHtml, isEckyLanguage } from './eckyHighlight';

export type DocsSectionStatus = 'ready' | 'pending';

export type DocsSection = {
  slug: string;
  title: string;
  status: DocsSectionStatus;
  bodyMarkdown: string;
  bodyHtml: string;
  snippet: string | null;
};

export type DocsDocument = {
  title: string;
  summaryHtml: string;
  sections: DocsSection[];
};

export type DocsRenderOptions = {
  assetBasePath?: string;
};

export function docsDownloadFilename(href: string): string | null {
  if (!/^\/docs\/examples\/[a-z\d_.-]+\.ecky$/i.test(href)) return null;
  return href.split('/').at(-1)!.replace(/^[a-f\d]{12}-/i, '');
}

const STATUS_SUFFIX = /\s+\[(pending|ready)\]\s*$/i;
const AGENT_REFERENCE = /<!-- ECKY_AGENT_REFERENCE_START -->[\s\S]*?<!-- ECKY_AGENT_REFERENCE_END -->/g;

export function isDocsRoute(pathname: string): boolean {
  return pathname === '/docs/ecky-ir'
    || pathname === '/learn/ecky-ir'
    || pathname === '/ecky-ir'
    || pathname === '/ecky-ir/'
    || pathname.startsWith('/docs/ecky-ir/')
    || pathname.startsWith('/learn/ecky-ir/');
}

export function docsSourcePath(pathname = '/'): string {
  void pathname;
  return '/docs/ecky-ir.md';
}

export function parseDocsDocument(markdown: string, options: DocsRenderOptions = {}): DocsDocument {
  const normalized = stripAgentReferenceProjection(markdown).replace(/\r\n/g, '\n').trim();
  const sections = splitSections(normalized, options);
  const titleMatch = normalized.match(/^#\s+(.+)$/m);
  const title = titleMatch?.[1]?.trim() || 'Parametric Craft: Ecky CAD';
  const summaryMarkdown = extractSummary(normalized);

  return {
    title,
    summaryHtml: renderMarkdownFragment(summaryMarkdown, options),
    sections,
  };
}

export function stripAgentReferenceProjection(markdown: string): string {
  return markdown.replace(AGENT_REFERENCE, '').trimEnd();
}

export function resolveSection(
  sections: DocsSection[],
  slug: string | null | undefined,
): DocsSection | null {
  if (!sections.length) return null;
  if (!slug) return sections[0];
  return sections.find((section) => section.slug === slug) ?? sections[0];
}

/** Resolve against the whole document before mounting a section. */
export function resolveDocsAnchor(
  sections: DocsSection[],
  hash: string,
  activeSlug?: string | null,
): { section: DocsSection; id: string } | null {
  if (!hash.startsWith('#')) return null;
  let id: string;
  try {
    id = decodeURIComponent(hash.slice(1));
  } catch {
    return null;
  }
  if (!id) return null;
  const candidates = [
    ...sections.filter((section) => section.slug === activeSlug),
    ...sections.filter((section) => section.slug !== activeSlug),
  ];
  for (const section of candidates) {
    if (
      section.slug === id
      || [...section.bodyHtml.matchAll(/\bid="([^"]+)"/g)].some((match) => match[1] === id)
    ) {
      return { section, id };
    }
  }
  return null;
}

export function renderMarkdownFragment(markdown: string, options: DocsRenderOptions = {}): string {
  const cleaned = markdown
    .replace(/\r\n/g, '\n')
    .replace(/^\s*<!--[\s\S]*?-->\s*$/gm, '');

  const instance = new Marked({
    gfm: true,
    breaks: false,
  });

  instance.use({
    renderer: {
      heading(token: Tokens.Heading) {
        const rawText = token.text.trim();
        const anchored = parseAnchoredHeading(rawText);
        const inner = anchored.hasExplicitId
          ? this.parser.parseInline(instance.lexer(anchored.title)[0]?.type === 'paragraph'
            ? (instance.lexer(anchored.title)[0] as Tokens.Paragraph).tokens
            : token.tokens)
          : this.parser.parseInline(token.tokens);
        return `<h${token.depth} id="${escapeHtml(anchored.id)}">${inner}</h${token.depth}>\n`;
      },

      code(token: Tokens.Code) {
        const lang = (token.lang ?? '').trim();
        const code = token.text.replace(/\s+$/, '');
        const className = lang ? ` class="language-${escapeHtml(lang)}"` : '';
        const highlighted = isEckyLanguage(lang) ? highlightEckyHtml(code) : escapeHtml(code);
        return `<pre data-lang="${escapeHtml(lang || 'text')}"><code${className}>${highlighted}</code></pre>\n`;
      },

      paragraph(token: Tokens.Paragraph) {
        // Standalone image paragraph becomes a semantic <figure> with caption.
        if (token.tokens.length === 1 && token.tokens[0]?.type === 'image') {
          const img = token.tokens[0] as Tokens.Image;
          const src = resolveAssetSrc(img.href.trim(), options);
          const alt = img.text.trim();
          return `<figure><img src="${escapeHtml(src)}" alt="${escapeHtml(alt)}" /><figcaption>${escapeHtml(alt)}</figcaption></figure>\n`;
        }
        return `<p>${this.parser.parseInline(token.tokens)}</p>\n`;
      },

      image(token: Tokens.Image) {
        const src = resolveAssetSrc(token.href.trim(), options);
        const alt = token.text.trim();
        return `<img src="${escapeHtml(src)}" alt="${escapeHtml(alt)}" />`;
      },

      link(token: Tokens.Link) {
        const href = token.href.trim();
        const label = this.parser.parseInline(token.tokens);
        if (!isSafeHref(href)) return label;
        const filename = docsDownloadFilename(href);
        const downloadAttr = filename ? ` download="${escapeHtml(filename)}"` : '';
        return `<a href="${escapeHtml(href)}"${downloadAttr}>${label}</a>`;
      },

      blockquote(token: Tokens.Blockquote) {
        const body = this.parser.parse(token.tokens);
        return `<blockquote class="docs-callout">${body}</blockquote>\n`;
      },

      hr() {
        return '<hr />\n';
      },

      br() {
        return '<br />';
      },
    },
  });

  return (instance.parse(cleaned) as string).trim();
}

function splitSections(markdown: string, options: DocsRenderOptions): DocsSection[] {
  const lines = markdown.split('\n');
  const sections: DocsSection[] = [];
  let currentTitle: string | null = null;
  let currentStatus: DocsSectionStatus = 'ready';
  let currentBody: string[] = [];

  function pushCurrent() {
    if (!currentTitle) return;
    const bodyMarkdown = currentBody.join('\n').trim();
    sections.push({
      slug: slugify(currentTitle),
      title: currentTitle,
      status: currentStatus,
      bodyMarkdown,
      bodyHtml: renderMarkdownFragment(bodyMarkdown, options),
      snippet: extractFirstSnippet(bodyMarkdown),
    });
  }

  for (const line of lines) {
    const headingMatch = line.match(/^##\s+(.+)$/);
    if (!headingMatch) {
      if (currentTitle) currentBody.push(line);
      continue;
    }

    pushCurrent();
    const parsedHeading = parseSectionHeading(headingMatch[1]);
    currentTitle = parsedHeading.title;
    currentStatus = parsedHeading.status;
    currentBody = [];
  }

  pushCurrent();
  return sections;
}

function parseSectionHeading(rawHeading: string): { title: string; status: DocsSectionStatus } {
  const matched = rawHeading.match(STATUS_SUFFIX);
  if (!matched) {
    return { title: rawHeading.trim(), status: 'ready' };
  }

  return {
    title: rawHeading.replace(STATUS_SUFFIX, '').trim(),
    status: matched[1].toLowerCase() as DocsSectionStatus,
  };
}

function extractSummary(markdown: string): string {
  const withoutTitle = markdown.replace(/^#\s+.+$/m, '').trimStart();
  const nextSectionIndex = withoutTitle.search(/^##\s+/m);
  if (nextSectionIndex === -1) return withoutTitle.trim();
  return withoutTitle.slice(0, nextSectionIndex).trim();
}

function extractFirstSnippet(markdown: string): string | null {
  const matched = markdown.match(/```[a-zA-Z0-9_-]*\n([\s\S]*?)```/);
  return matched?.[1]?.trim() || null;
}

function parseAnchoredHeading(value: string): { title: string; id: string; hasExplicitId: boolean } {
  const match = value.match(/^(.*?)\s*\{#([a-z0-9-]+)\}$/);
  if (match) {
    return { title: match[1].trim(), id: match[2], hasExplicitId: true };
  }
  return { title: value, id: docsHeadingSlug(value), hasExplicitId: false };
}

export function docsHeadingSlug(value: string): string {
  return slugify(value.replace(/[`*_]/g, ''));
}

function isSafeHref(href: string): boolean {
  if (!href) return false;
  if (href.startsWith('#') || (href.startsWith('/') && !href.startsWith('//'))) return true;
  if (/^https?:\/\//i.test(href)) return true;
  // Relative file links (e.g. "../cairn.md", "chapters/01.md") must not carry an unknown scheme.
  return !/^[a-z][a-z0-9+.-]*:/i.test(href);
}

function resolveAssetSrc(src: string, options: DocsRenderOptions): string {
  if (!options.assetBasePath || /^(?:[a-z]+:|\/|#)/i.test(src)) return src;
  return `${options.assetBasePath.replace(/\/?$/, '/')}${src.replace(/^\/+/, '')}`;
}

export function escapeHtml(text: string): string {
  return text
    .replaceAll('&', '&amp;')
    .replaceAll('<', '&lt;')
    .replaceAll('>', '&gt;')
    .replaceAll('"', '&quot;');
}

function slugify(value: string): string {
  return value
    .toLowerCase()
    .replace(/[^a-z0-9]+/g, '-')
    .replace(/^-+|-+$/g, '')
    .trim();
}
