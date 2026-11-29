import assert from 'node:assert/strict';
import fs from 'node:fs';
import path from 'node:path';
import test from 'node:test';

import { buildEckyIrBook } from './eckyIrBook';
import { buildLearningMarkdown, readPublishedChapters } from '../../../scripts/ecky_ir_content';

const root = process.cwd();

test('buildEckyIrBook assembles Parametric Craft chapters and assets into multi-file book structure', () => {
  const { chapters } = readPublishedChapters(root, 'https://ecky-cad.com/docs', '');
  const docsMarkdown = buildLearningMarkdown(
    chapters,
    fs.readFileSync(path.join(root, 'docs/books/ecky-ir/introduction.md'), 'utf8'),
  );

  const book = buildEckyIrBook({
    docsMarkdown,
    assetSourceRoot: 'docs/books/ecky-ir',
  });

  assert.match(book.title, /Parametric Craft/);
  assert.match(book.html, /Table of Contents/i);
  assert.equal(book.chapters.length, 8);
  assert.equal(book.chapters[0]?.title, 'Chapter 1: Solids, Axes, and Overlap');
  assert.equal(book.chapters[0]?.filename, 'sec-01-chapter-1-solids-axes-and-overlap.xhtml');
  assert.ok(book.assets.some((a) => a.mediaType === 'image/png'));
  assert.ok(book.assets.some((a) => a.mediaType === 'image/svg+xml'));
  assert.match(book.html, /class="ek-kw"/);
  assert.match(book.html, /class="docs-callout"/);
  assert.doesNotMatch(book.html, /ECKY_AGENT_REFERENCE/);
});

test('Given repeated headings When building multi-file EPUB chapters Then anchors are unique and resolve locally', () => {
  const book = buildEckyIrBook({
    docsMarkdown: '# Book\n\n## First\n\n### tag\n\n[first](#tag)\n\n## Second\n\n### tag\n\n[second](#tag)',
  });
  const ids = [...book.html.matchAll(/id="([^"]+)"/g)].map((match) => match[1]);
  assert.equal(ids.length, new Set(ids).size);
  assert.match(book.chapters[0].bodyHtml, /href="#sec-01-first-tag"/);
  assert.match(book.chapters[1].bodyHtml, /href="#sec-02-second-tag"/);
});
