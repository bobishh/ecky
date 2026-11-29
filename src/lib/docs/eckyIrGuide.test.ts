import assert from 'node:assert/strict';
import fs from 'node:fs';
import path from 'node:path';
import test from 'node:test';

import {
  docsSourcePath,
  isDocsRoute,
  parseDocsDocument,
  renderMarkdownFragment,
  resolveSection,
  resolveDocsAnchor,
} from './eckyIrGuide';

function docsFixture(): string {
  return fs.readFileSync(path.join(process.cwd(), 'public', 'docs', 'ecky-ir.md'), 'utf8');
}

function bookFixture(): string {
  return fs.readFileSync(path.join(process.cwd(), 'public', 'tutorials', 'ecky-book.md'), 'utf8');
}

test('isDocsRoute matches docs and learn guide paths only', () => {
  assert.equal(isDocsRoute('/docs/ecky-ir'), true);
  assert.equal(isDocsRoute('/ecky-ir/'), true);
  assert.equal(isDocsRoute('/learn/ecky-ir/intro'), true);
  assert.equal(isDocsRoute('/'), false);
  assert.equal(isDocsRoute('/docs/direct-occt'), false);
});

test('docsSourcePath always resolves the canonical reference', () => {
  assert.equal(docsSourcePath('/learn/ecky-ir'), '/docs/ecky-ir.md');
  assert.equal(docsSourcePath('/docs/ecky-ir/union'), '/docs/ecky-ir.md');
  assert.equal(docsSourcePath('/'), '/docs/ecky-ir.md');
});

test('parseDocsDocument reads reference markdown into title and organized sections', () => {
  const parsed = parseDocsDocument(docsFixture());

  assert.equal(parsed.title, 'Ecky Language Reference');
  assert.ok(parsed.summaryHtml.includes('Exact forms'));
  assert.equal(parsed.sections[0]?.title, 'Operation Index');
  assert.ok(parsed.sections.some((section) => section.title === 'Language Overview'));
  assert.ok(parsed.sections.some((section) => section.title === 'Verify and Analysis Clauses'));
  assert.ok(parsed.sections.some((section) => section.title === 'Primitive Solids and Sketches'));
  assert.ok(!parsed.sections.some((section) => section.title.startsWith('Level ')));
});

test('parseDocsDocument reads Parametric Craft book as eight ordered chapters', () => {
  const parsed = parseDocsDocument(bookFixture());

  assert.match(parsed.title, /Parametric Craft/);
  assert.equal(parsed.sections.length, 8);
  assert.equal(parsed.sections[0]?.title, 'Chapter 1: Solids, Axes, and Overlap');
  assert.equal(parsed.sections[7]?.title, 'Chapter 8: Verification, Analysis, and Production Export');
});

test('parseDocsDocument extracts snippets and renders syntax-highlighted scheme blocks', () => {
  const parsed = parseDocsDocument(docsFixture());
  const forms = resolveSection(parsed.sections, 'forms-and-structure');
  const params = resolveSection(parsed.sections, 'params-and-controls');
  const verify = resolveSection(parsed.sections, 'verify-and-analysis-clauses');

  assert.match(forms?.snippet ?? '', /\(model/);
  assert.match(forms?.bodyHtml ?? '', /class="ek-kw"/);
  assert.match(params?.bodyHtml ?? '', /Bare lengths are millimetres/i);
  assert.match(verify?.snippet ?? '', /\(verify/);
  assert.match(verify?.bodyHtml ?? '', /clearance min-distance/i);
});

test('renderMarkdownFragment renders block images as figures, callouts, italics, and highlights Scheme', () => {
  const html = renderMarkdownFragment(
    '![Studio render](assets/example.png)\n\n> **Design rule:** Always *overlap* solids.\n\n```scheme\n(model (part a (box 10 10 10)))\n```',
    { assetBasePath: '/docs' },
  );

  assert.match(html, /<figure><img src="\/docs\/assets\/example\.png" alt="Studio render" \/><figcaption>Studio render<\/figcaption><\/figure>/);
  assert.match(html, /<blockquote class="docs-callout">/);
  assert.match(html, /<em>overlap<\/em>/);
  assert.match(html, /class="ek-kw">model<\/span>/);
  assert.match(html, /class="ek-op">box<\/span>/);
});

test('renderMarkdownFragment omits hidden HTML comments and blocks javascript URLs', () => {
  const html = renderMarkdownFragment('before\n\n<!-- hidden -->\n\n[bad](javascript:alert(1))\n\nafter');
  assert.match(html, /before/);
  assert.match(html, /after/);
  assert.doesNotMatch(html, /hidden/);
  assert.doesNotMatch(html, /href="javascript/);
});

test('renderMarkdownFragment gives signature headings anchors and renders markdown tables', () => {
  const html = renderMarkdownFragment(
    '### `box`\n\n| Form | Reference |\n| --- | --- |\n| [`box`](#box) | Primitive Solids and Sketches |',
  );

  assert.match(html, /<h3 id="box"><code>box<\/code><\/h3>/);
  assert.match(html, /<table>/);
  assert.match(html, /<td><a href="#box"><code>box<\/code><\/a><\/td>/);
});

test('Given a reference index link When resolving an operation Then its mounted section is selected', () => {
  const { sections } = parseDocsDocument(docsFixture());
  assert.equal(resolveDocsAnchor(sections, '#box', 'operation-index')?.section.slug, 'primitive-solids-and-sketches');
  assert.equal(resolveDocsAnchor(sections, '#translate', 'operation-index')?.section.slug, 'booleans-and-transforms');
  assert.equal(resolveDocsAnchor(sections, '#missing-operation', 'operation-index'), null);
});

test('Given an authored chapter anchor When rendering Then link and heading retain the same identity', () => {
  const html = renderMarkdownFragment('### Wheel fit {#tractor-fit}\n\n[Measure the gap](#tractor-fit)');
  assert.match(html, /<h3 id="tractor-fit">Wheel fit<\/h3>/);
  assert.match(html, /href="#tractor-fit"/);
  assert.doesNotMatch(html, /\{#/);
});
