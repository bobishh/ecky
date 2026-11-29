import { escapeHtml, parseDocsDocument } from './eckyIrGuide';
import { renderEckyHighlightStyles } from './docsTheme';

export type EckyIrBookInput = {
  docsMarkdown: string;
  assetSourceRoot?: string;
};

export type EckyIrBookChapter = {
  id: string;
  filename: string;
  title: string;
  bodyHtml: string;
};

export type EckyIrBookAsset = {
  sourcePath: string;
  outputPath: string;
  mediaType: string;
};

export type EckyIrBook = {
  title: string;
  summaryHtml: string;
  chapters: EckyIrBookChapter[];
  assets: EckyIrBookAsset[];
  html: string;
};

export function buildEckyIrBook(input: EckyIrBookInput): EckyIrBook {
  const docs = parseDocsDocument(input.docsMarkdown);
  const title = docs.title;
  const assets = collectBookAssets(
    input.docsMarkdown,
    input.assetSourceRoot ?? 'docs/books/ecky-ir',
  );

  const chapters: EckyIrBookChapter[] = docs.sections.map((section, index) => {
    const id = `sec-${String(index + 1).padStart(2, '0')}-${section.slug}`;
    return {
      id,
      filename: `${id}.xhtml`,
      title: section.title,
      bodyHtml: section.bodyHtml,
    };
  });

  // Namespace heading IDs per chapter and resolve internal `#anchor` and `/docs/<section>/#<anchor>` links
  // across multi-file EPUB spine documents as well as single-file HTML.
  const sectionFileBySlug = new Map<string, string>();
  const sectionIdBySlug = new Map<string, string>();
  docs.sections.forEach((section, index) => {
    sectionFileBySlug.set(section.slug, chapters[index].filename);
    sectionIdBySlug.set(section.slug, chapters[index].id);
  });

  const anchorTargetByRawId = new Map<string, { chapterId: string; filename: string; id: string }>();
  const localAnchors = chapters.map((chapter) => {
    const anchors = new Map<string, string>();
    const occurrences = new Map<string, number>();
    chapter.bodyHtml = chapter.bodyHtml.replace(/id="([^"]+)"/g, (_, id: string) => {
      const count = (occurrences.get(id) ?? 0) + 1;
      occurrences.set(id, count);
      const target = `${chapter.id}-${id}${count > 1 ? `-${count}` : ''}`;
      if (!anchors.has(id)) anchors.set(id, target);
      if (!anchorTargetByRawId.has(id)) {
        anchorTargetByRawId.set(id, { chapterId: chapter.id, filename: chapter.filename, id: target });
      }
      return `id="${target}"`;
    });
    return anchors;
  });

  // Produce EPUB-ready inter-file hrefs on `chapter.bodyHtml` and single-file hrefs for `html`.
  const htmlChapters = chapters.map((chapter, index) => {
    const rewrittenForSingleHtml = chapter.bodyHtml
      .replace(/href="(?:https:\/\/ecky-cad\.com)?\/docs\/([a-z0-9-]+)\/#([a-z0-9_-]+)"/g, (link, _slug: string, rawId: string) => {
        const hit = anchorTargetByRawId.get(rawId);
        return hit ? `href="#${hit.id}"` : link;
      })
      .replace(/href="#([^"]+)"/g, (link, id: string) => {
        const local = localAnchors[index].get(id);
        if (local) return `href="#${local}"`;
        const global = anchorTargetByRawId.get(id);
        return global ? `href="#${global.id}"` : link;
      });

    // Mutate chapter.bodyHtml for multi-file EPUB XHTML navigation.
    chapter.bodyHtml = chapter.bodyHtml
      .replace(/href="(?:https:\/\/ecky-cad\.com)?\/docs\/([a-z0-9-]+)\/#([a-z0-9_-]+)"/g, (link, _slug: string, rawId: string) => {
        const hit = anchorTargetByRawId.get(rawId);
        return hit ? `href="${hit.filename}#${hit.id}"` : link;
      })
      .replace(/href="(?:https:\/\/ecky-cad\.com)?\/docs\/"/g, () => {
        const firstRef = sectionFileBySlug.get('operation-index');
        return firstRef ? `href="${firstRef}"` : 'href="https://ecky-cad.com/docs/"';
      })
      .replace(/href="#([^"]+)"/g, (link, id: string) => {
        const local = localAnchors[index].get(id);
        if (local) return `href="#${local}"`;
        const global = anchorTargetByRawId.get(id);
        return global ? `href="${global.filename}#${global.id}"` : link;
      });

    return { ...chapter, bodyHtml: rewrittenForSingleHtml };
  });

  const tocHtml = htmlChapters
    .map((chapter) => `<li><a href="#${chapter.id}">${escapeHtml(chapter.title)}</a></li>`)
    .join('');
  const chaptersHtml = htmlChapters
    .map(
      (chapter) => `
        <section class="chapter" id="${chapter.id}">
          <h2>${escapeHtml(chapter.title)}</h2>
          ${chapter.bodyHtml}
        </section>`,
    )
    .join('');

  const html = `<!doctype html>
<html lang="en">
  <head>
    <meta charset="utf-8" />
    <meta name="viewport" content="width=device-width, initial-scale=1" />
    <title>${escapeHtml(title)}</title>
    <style>${bookPrintStyles()}</style>
  </head>
  <body>
    <section class="cover">
      <p class="kicker">Ecky CAD / Parametric Craft &amp; Reference</p>
      <h1>${escapeHtml(title)}</h1>
      <div class="summary">
        ${docs.summaryHtml}
      </div>
    </section>
    <nav class="toc" id="toc">
      <h2>Table of Contents</h2>
      <ol>${tocHtml}</ol>
    </nav>
    ${chaptersHtml}
  </body>
</html>`;

  return {
    title,
    summaryHtml: docs.summaryHtml,
    chapters,
    assets,
    html,
  };
}

export function bookPrintStyles(): string {
  return `html {
  font-family: "Iowan Old Style", "Palatino Linotype", "Book Antiqua", Palatino, Georgia, serif;
  color: #1f1a15;
  background: #f7f2e8;
}

body {
  margin: 0 auto;
  max-width: 50rem;
  padding: 2rem 1.5rem 3.5rem;
  line-height: 1.65;
}

.cover,
.chapter,
.toc {
  page-break-after: always;
}

.cover {
  min-height: 75vh;
  border: 2px solid #8b6a2b;
  padding: 2.25rem;
  background: #fbf7ef;
}

.chapter {
  padding: 1rem 0;
}

.kicker,
.toc h2 {
  text-transform: uppercase;
  letter-spacing: 0.12em;
  font-size: 0.78rem;
  color: #8b6a2b;
  margin: 0 0 0.75rem;
  font-family: "Avenir Next", "Helvetica Neue", sans-serif;
}

h1,
h2,
h3,
h4 {
  font-family: "Avenir Next", "Helvetica Neue", sans-serif;
  line-height: 1.18;
  color: #1a140d;
}

h1 {
  font-size: 2.5rem;
  margin: 0 0 1.25rem;
}

h2 {
  font-size: 1.75rem;
  margin: 0 0 1.1rem;
  padding-bottom: 0.45rem;
  border-bottom: 2px solid #c3a25f;
}

h3 {
  font-size: 1.2rem;
  margin-top: 1.9rem;
  margin-bottom: 0.55rem;
}

h4 {
  font-size: 1rem;
  margin-top: 1.4rem;
  margin-bottom: 0.4rem;
  color: #6b4c18;
}

p {
  margin: 0 0 0.95rem;
}

ul,
ol {
  margin: 0 0 1.1rem;
  padding-left: 1.35rem;
}

li {
  margin-bottom: 0.35rem;
}

blockquote.docs-callout {
  margin: 1.15rem 0;
  padding: 0.8rem 1rem;
  border-left: 3px solid #8b6a2b;
  background: #efe7d8;
}

code,
pre {
  font-family: "SF Mono", "Fira Code", "Cascadia Code", ui-monospace, monospace;
}

code {
  background: rgba(139, 106, 43, 0.11);
  padding: 0.08rem 0.24rem;
  font-size: 0.88em;
}

pre {
  overflow-x: auto;
  background: #f2ece0;
  color: #231f1a;
  padding: 0.9rem 1rem;
  border: 1px solid #c9b58e;
  line-height: 1.45;
  font-size: 0.82rem;
  white-space: pre-wrap;
  margin: 0.9rem 0 1.25rem;
}

pre code {
  background: none;
  padding: 0;
  font-size: inherit;
}

table {
  width: 100%;
  border-collapse: collapse;
  margin: 1rem 0 1.3rem;
  font-size: 0.88rem;
}

th,
td {
  border: 1px solid #cbb996;
  padding: 0.45rem 0.6rem;
  text-align: left;
  vertical-align: top;
}

th {
  background: #ece3d1;
  font-family: "Avenir Next", "Helvetica Neue", sans-serif;
}

a {
  color: #6b4c18;
  text-decoration: underline;
}

figure {
  margin: 1.25rem 0 1.5rem;
  page-break-inside: avoid;
}

figure img {
  display: block;
  width: 100%;
  height: auto;
  border: 1px solid #8b6a2b;
  background: #101424;
}

figcaption {
  margin-top: 0.45rem;
  font-size: 0.88rem;
  color: #5a4731;
}

${renderEckyHighlightStyles('light')}`;
}

function collectBookAssets(docsMarkdown: string, assetSourceRoot: string): EckyIrBookAsset[] {
  const assets = new Map<string, EckyIrBookAsset>();

  for (const matched of docsMarkdown.matchAll(/!\[[^\]]*\]\(([^)]+)\)/g)) {
    const outputPath = matched[1]?.trim();
    if (!outputPath || /^(?:https?:|\/)/.test(outputPath)) continue;
    registerAsset(assets, assetSourceRoot, outputPath);
  }

  return [...assets.values()];
}

function registerAsset(
  store: Map<string, EckyIrBookAsset>,
  assetSourceRoot: string,
  outputPath: string,
) {
  if (store.has(outputPath)) return;

  store.set(outputPath, {
    sourcePath: joinAssetPath(assetSourceRoot, outputPath),
    outputPath,
    mediaType: mediaTypeFor(outputPath),
  });
}

function joinAssetPath(root: string, outputPath: string): string {
  return `${root.replace(/\/+$/, '')}/${outputPath.replace(/^\/+/, '')}`;
}

function mediaTypeFor(outputPath: string): string {
  if (outputPath.endsWith('.svg')) return 'image/svg+xml';
  if (outputPath.endsWith('.png')) return 'image/png';
  if (outputPath.endsWith('.jpg') || outputPath.endsWith('.jpeg')) return 'image/jpeg';
  return 'application/octet-stream';
}
