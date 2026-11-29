/**
 * Build the Ecky CAD Documentation Site (Book Chapters + Language Reference + Search Index).
 *
 * Output: target/book/dist/docs-site/
 * Run:    npm run build:docs-site
 */
import fs from 'node:fs';
import path from 'node:path';

import { parseDocsDocument } from '../src/lib/docs/eckyIrGuide';
import {
  buildDocsClientScript,
  buildDocsSitePages,
  buildReferenceSearchEntries,
} from '../src/lib/docs/eckyIrDocsSite';
import {
  buildChapterSearchEntries,
  buildChaptersSitePages,
} from '../src/lib/docs/eckyIrChaptersSite';
import { readPublishedChapters, syncEckyIrContent } from './ecky_ir_content';

const root = process.cwd();
const docsSourcePath = path.join(root, 'public', 'docs', 'ecky-ir.md');
const outputDir = path.join(root, 'target', 'book', 'dist', 'docs-site');

syncEckyIrContent(root);
const docsMarkdown = fs.readFileSync(docsSourcePath, 'utf8');
const doc = parseDocsDocument(docsMarkdown, { assetBasePath: '/docs' });

const referenceOptions = {
  basePath: '/docs',
  rawMarkdownPath: '/docs/ecky-ir.md',
  epubPath: '/docs/ecky-ir-field-guide.epub',
};

const pages = buildDocsSitePages(doc, referenceOptions);

const { chapters, exampleFiles, imageFiles } = readPublishedChapters(root);
const chapterOptions = {
  basePath: '/docs',
  epubPath: '/docs/ecky-ir-field-guide.epub',
  introductionMarkdown: fs.readFileSync(path.join(root, 'docs/books/ecky-ir/introduction.md'), 'utf8'),
};
const chapterPages = buildChaptersSitePages(chapters, chapterOptions);
for (const [relativePath, html] of chapterPages) pages.set(relativePath, html);

const searchIndex = [
  ...buildChapterSearchEntries(chapters, chapterOptions),
  ...buildReferenceSearchEntries(doc, referenceOptions),
];

fs.rmSync(outputDir, { recursive: true, force: true });
for (const [relativePath, html] of pages) {
  const outputPath = path.join(outputDir, relativePath);
  fs.mkdirSync(path.dirname(outputPath), { recursive: true });
  fs.writeFileSync(outputPath, html);
}
for (const [relativePath, bytes] of [...exampleFiles, ...imageFiles]) {
  const outputPath = path.join(outputDir, relativePath);
  fs.mkdirSync(path.dirname(outputPath), { recursive: true });
  fs.writeFileSync(outputPath, bytes);
}
fs.writeFileSync(path.join(outputDir, 'docs.js'), buildDocsClientScript());
fs.writeFileSync(path.join(outputDir, 'search-index.json'), JSON.stringify(searchIndex));

console.log(`Docs site: ${outputDir}`);
console.log(`  ${pages.size} reference and chapter pages rendered (${searchIndex.length} search entries)`);
