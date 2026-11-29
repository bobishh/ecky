import assert from 'node:assert/strict';
import fs from 'node:fs';
import path from 'node:path';
import test from 'node:test';

import { parseDocsDocument } from './eckyIrGuide';
import {
  buildDocsClientScript,
  buildDocsSiteHtml,
  buildDocsSitePages,
  buildReferenceSearchEntries,
  type DocsSiteOptions,
} from './eckyIrDocsSite';

function docsFixture(): string {
  return fs.readFileSync(
    path.join(process.cwd(), 'public', 'docs', 'ecky-ir.md'),
    'utf8',
  );
}

const SITE_OPTIONS: DocsSiteOptions = {
  basePath: '/docs',
  rawMarkdownPath: '/docs/ecky-ir.md',
  epubPath: '/docs/ecky-ir-field-guide.epub',
};

function buildSite(slug = 'operation-index'): string {
  const doc = parseDocsDocument(docsFixture(), { assetBasePath: '/docs' });
  return buildDocsSiteHtml(doc, SITE_OPTIONS, slug);
}

test('Given parsed docs When one page built Then every section title appears as a route link', () => {
  const html = buildSite();
  const doc = parseDocsDocument(docsFixture());

  for (const section of doc.sections) {
    const route = section.slug === 'operation-index'
      ? 'href="/docs/"'
      : `href="/docs/${section.slug}/"`;
    assert.ok(html.includes(route), `TOC missing route for "${section.title}"`);
    assert.ok(html.includes(section.title), `TOC missing title "${section.title}"`);
  }
});

test('Given parsed docs When one section page built Then only that section renders with highlighted code', () => {
  const html = buildSite('primitive-solids-and-sketches');

  assert.ok(html.includes('Primitive Solids and Sketches'));
  assert.match(html, /<pre[^>]*><code class="language-scheme">/);
  assert.match(html, /class="ek-kw"/);
  assert.ok(!html.includes('<h1 class="docs-main__heading">Language Overview</h1>'));
  assert.ok(!/<img src=/.test(html), 'dry reference should not contain tutorial renders');
});

test('Given linked operation index When built Then links resolve to thematic signature routes without backend noise', () => {
  const html = buildSite();

  assert.match(html, /href="\/docs\/primitive-solids-and-sketches\/#box"/);
  assert.match(html, /href="\/docs\/threads-meshes-and-procedural-ops\/#thread"/);
  assert.doesNotMatch(html, /Available backends|build123d|ecky-rust|freecad/i);
});

test('Given parsed docs When all pages built Then one static html file exists per section', () => {
  const doc = parseDocsDocument(docsFixture(), { assetBasePath: '/docs' });
  const pages = buildDocsSitePages(doc, SITE_OPTIONS);

  assert.equal(pages.size, doc.sections.length);
  assert.ok(pages.has('index.html'));
  assert.ok(pages.has('verify-and-analysis-clauses/index.html'));
  assert.ok(pages.has('primitive-solids-and-sketches/index.html'));
  assert.ok(pages.has('components-and-ports/index.html'));
});

test('Given a section page When built Then previous and next navigation is rendered', () => {
  const html = buildSite('language-overview');

  assert.match(html, /aria-label="Section navigation"/);
  assert.match(html, /href="\/docs\/"[^>]*>[\s\S]*Operation Index/);
  assert.match(html, /href="\/docs\/forms-and-structure\/"[^>]*>[\s\S]*Forms and Structure/);
});

test('Given mobile docs shell When built Then accessible drawer, search, and copy controls exist', () => {
  const html = buildSite();
  const script = buildDocsClientScript();

  assert.match(html, /button[^>]+class="docs-menu"[^>]+aria-expanded="false"/);
  assert.match(html, /nav class="docs-toc"[^>]+aria-label="Reference contents"/);
  assert.match(html, /class="docs-search__input"/);
  assert.match(html, /script src="\/docs\/docs\.js" defer/);
  assert.match(script, /aria-expanded/);
  assert.match(script, /Escape/);
  assert.match(script, /search-index\.json/);
  assert.match(script, /docs-copy-btn/);
});

test('Given reference document When search entries built Then operations and sections are indexed', () => {
  const doc = parseDocsDocument(docsFixture(), { assetBasePath: '/docs' });
  const entries = buildReferenceSearchEntries(doc, SITE_OPTIONS);
  assert.ok(entries.some((e) => e.title === 'box' && e.url === '/docs/primitive-solids-and-sketches/#box'));
  assert.ok(entries.some((e) => e.title === 'place-component' && e.url === '/docs/components-and-ports/#place-component'));
});

test('Given parsed docs When site html built Then agent markdown, epub, and Tactical Midnight square theme apply', () => {
  const html = buildSite();

  assert.ok(html.includes('href="/docs/ecky-ir.md"'));
  assert.ok(html.includes('href="/docs/ecky-ir-field-guide.epub"'));
  assert.ok(/#111524/i.test(html), 'dark bg token missing');
  assert.ok(/#c8924f/i.test(html), 'primary bronze token missing');
  assert.ok(/#e1b766/i.test(html), 'secondary bronze token missing');
  assert.ok(/monospace/i.test(html), 'mono font family missing');
  const radiusDeclarations = html.match(/border-radius\s*:\s*[^;}]+/gi) ?? [];
  assert.ok(radiusDeclarations.every((decl) => /border-radius\s*:\s*0/.test(decl)));
  assert.ok(html.startsWith('<!doctype html>'));
  assert.ok(html.includes('</html>'));
});
