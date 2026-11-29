import { execFileSync } from 'node:child_process';
import fs from 'node:fs';
import path from 'node:path';

import { bookPrintStyles, buildEckyIrBook } from '../src/lib/docs/eckyIrBook';
import { buildLearningMarkdown, readPublishedChapters, syncEckyIrContent } from './ecky_ir_content';

const root = process.cwd();
const bookTargetDir = path.join(root, 'target', 'book');
const outputDir = path.join(bookTargetDir, 'dist', 'books');
const htmlPath = path.join(outputDir, 'ecky-ir-field-guide.html');
const epubPath = path.join(outputDir, 'ecky-ir-field-guide.epub');
const epubWorkDir = path.join(outputDir, 'ecky-ir-field-guide-epub');
const referenceSourcePath = path.join(root, 'public', 'docs', 'ecky-ir.md');
const publicDocsDir = path.join(root, 'public', 'docs');

syncEckyIrContent(root);
const { chapters, exampleFiles, imageFiles } = readPublishedChapters(
  root,
  'https://ecky-cad.com/docs',
  '',
);
const docsMarkdown = [
  buildLearningMarkdown(
    chapters,
    fs.readFileSync(path.join(root, 'docs/books/ecky-ir/introduction.md'), 'utf8'),
  ),
  fs.readFileSync(referenceSourcePath, 'utf8').replace(/^# .+\n/, ''),
].join('\n\n');

const book = buildEckyIrBook({
  docsMarkdown,
  assetSourceRoot: 'docs/books/ecky-ir',
});

fs.mkdirSync(outputDir, { recursive: true });
fs.rmSync(path.join(outputDir, 'assets'), { recursive: true, force: true });
fs.mkdirSync(path.join(outputDir, 'assets'), { recursive: true });
fs.writeFileSync(htmlPath, book.html);
copyHtmlAssets(book);
writeEpub(book);
publishToPublicDocs(book, exampleFiles, imageFiles);

console.log(`HTML: ${htmlPath}`);
console.log(`EPUB: ${epubPath} (${book.chapters.length} spine chapters, ${book.assets.length} embedded assets)`);
console.log(`Published book artifacts to: ${publicDocsDir}`);

function writeEpub(builtBook: ReturnType<typeof buildEckyIrBook>) {
  const metaInfDir = path.join(epubWorkDir, 'META-INF');
  const oebpsDir = path.join(epubWorkDir, 'OEBPS');

  fs.rmSync(epubWorkDir, { recursive: true, force: true });
  fs.mkdirSync(metaInfDir, { recursive: true });
  fs.mkdirSync(oebpsDir, { recursive: true });

  fs.writeFileSync(path.join(epubWorkDir, 'mimetype'), 'application/epub+zip');
  fs.writeFileSync(
    path.join(metaInfDir, 'container.xml'),
    `<?xml version="1.0" encoding="UTF-8"?>
<container version="1.0" xmlns="urn:oasis:names:tc:opendocument:xmlns:container">
  <rootfiles>
    <rootfile full-path="OEBPS/package.opf" media-type="application/oebps-package+xml"/>
  </rootfiles>
</container>`,
  );

  fs.writeFileSync(path.join(oebpsDir, 'styles.css'), bookPrintStyles());
  fs.writeFileSync(path.join(oebpsDir, 'cover.xhtml'), bookCoverXhtml(builtBook));
  fs.writeFileSync(path.join(oebpsDir, 'nav.xhtml'), bookNavXhtml(builtBook));
  for (const chapter of builtBook.chapters) {
    fs.writeFileSync(path.join(oebpsDir, chapter.filename), bookChapterXhtml(builtBook.title, chapter));
  }
  fs.writeFileSync(path.join(oebpsDir, 'package.opf'), bookPackageOpf(builtBook));
  copyEpubAssets(builtBook, oebpsDir);

  fs.rmSync(epubPath, { force: true });
  execFileSync('zip', ['-X0', epubPath, 'mimetype'], {
    cwd: epubWorkDir,
    stdio: 'pipe',
  });
  execFileSync('zip', ['-Xur9D', epubPath, 'META-INF', 'OEBPS'], {
    cwd: epubWorkDir,
    stdio: 'pipe',
  });
}

function bookCoverXhtml(builtBook: ReturnType<typeof buildEckyIrBook>): string {
  return `<?xml version="1.0" encoding="UTF-8"?>
<html xmlns="http://www.w3.org/1999/xhtml" xmlns:epub="http://www.idpf.org/2007/ops" lang="en" xml:lang="en">
  <head>
    <title>${escapeXml(builtBook.title)}</title>
    <link rel="stylesheet" type="text/css" href="styles.css" />
  </head>
  <body>
    <section class="cover" epub:type="titlepage">
      <p class="kicker">Ecky CAD / Book &amp; Language Reference</p>
      <h1>${escapeXml(builtBook.title)}</h1>
      <div class="summary">
        ${builtBook.summaryHtml}
      </div>
    </section>
  </body>
</html>`;
}

function bookChapterXhtml(
  bookTitle: string,
  chapter: ReturnType<typeof buildEckyIrBook>['chapters'][number],
): string {
  return `<?xml version="1.0" encoding="UTF-8"?>
<html xmlns="http://www.w3.org/1999/xhtml" xmlns:epub="http://www.idpf.org/2007/ops" lang="en" xml:lang="en">
  <head>
    <title>${escapeXml(chapter.title)} · ${escapeXml(bookTitle)}</title>
    <link rel="stylesheet" type="text/css" href="styles.css" />
  </head>
  <body>
    <section class="chapter" id="${escapeXml(chapter.id)}" epub:type="chapter">
      <h2>${escapeXml(chapter.title)}</h2>
      ${chapter.bodyHtml}
    </section>
  </body>
</html>`;
}

function bookNavXhtml(builtBook: ReturnType<typeof buildEckyIrBook>): string {
  const items = builtBook.chapters
    .map(
      (chapter) =>
        `<li><a href="${escapeXml(chapter.filename)}">${escapeXml(chapter.title)}</a></li>`,
    )
    .join('\n        ');
  const firstChapter = builtBook.chapters[0]?.filename ?? 'cover.xhtml';

  return `<?xml version="1.0" encoding="UTF-8"?>
<html xmlns="http://www.w3.org/1999/xhtml" xmlns:epub="http://www.idpf.org/2007/ops" lang="en" xml:lang="en">
  <head>
    <title>Table of Contents</title>
    <link rel="stylesheet" type="text/css" href="styles.css" />
  </head>
  <body>
    <nav epub:type="toc" id="toc">
      <h1>Table of Contents</h1>
      <ol>
        <li><a href="cover.xhtml">Introduction</a></li>
        ${items}
      </ol>
    </nav>
    <nav epub:type="landmarks" hidden="">
      <ol>
        <li><a epub:type="cover" href="cover.xhtml">Cover</a></li>
        <li><a epub:type="bodymatter" href="${escapeXml(firstChapter)}">Start Reading</a></li>
      </ol>
    </nav>
  </body>
</html>`;
}

function bookPackageOpf(builtBook: ReturnType<typeof buildEckyIrBook>): string {
  const chapterItems = builtBook.chapters
    .map(
      (chapter) =>
        `<item id="${escapeXml(chapter.id)}" href="${escapeXml(chapter.filename)}" media-type="application/xhtml+xml" />`,
    )
    .join('\n    ');
  const spineRefs = builtBook.chapters
    .map((chapter) => `<itemref idref="${escapeXml(chapter.id)}" />`)
    .join('\n    ');
  const assetItems = builtBook.assets
    .map(
      (asset, index) =>
        `<item id="asset-${index}" href="${escapeXml(asset.outputPath)}" media-type="${escapeXml(asset.mediaType)}" />`,
    )
    .join('\n    ');

  return `<?xml version="1.0" encoding="UTF-8"?>
<package version="3.0" unique-identifier="bookid" xmlns="http://www.idpf.org/2007/opf">
  <metadata xmlns:dc="http://purl.org/dc/elements/1.1/">
    <dc:identifier id="bookid">urn:ecky:parametric-craft</dc:identifier>
    <dc:title>${escapeXml(builtBook.title)}</dc:title>
    <dc:language>en</dc:language>
    <dc:creator>Ecky CAD</dc:creator>
    <meta property="dcterms:modified">${new Date().toISOString().replace(/\.\d{3}Z$/, 'Z')}</meta>
  </metadata>
  <manifest>
    <item id="nav" href="nav.xhtml" media-type="application/xhtml+xml" properties="nav" />
    <item id="cover" href="cover.xhtml" media-type="application/xhtml+xml" />
    <item id="styles" href="styles.css" media-type="text/css" />
    ${chapterItems}
    ${assetItems}
  </manifest>
  <spine>
    <itemref idref="cover" />
    ${spineRefs}
  </spine>
</package>`;
}

function publishToPublicDocs(
  builtBook: ReturnType<typeof buildEckyIrBook>,
  exampleFiles: Map<string, Buffer>,
  imageFiles: Map<string, Buffer>,
) {
  fs.mkdirSync(publicDocsDir, { recursive: true });
  fs.copyFileSync(epubPath, path.join(publicDocsDir, 'ecky-ir-field-guide.epub'));
  fs.copyFileSync(htmlPath, path.join(publicDocsDir, 'ecky-ir-field-guide.html'));

  // Prune stale generated hashed directories before writing current artifacts.
  fs.rmSync(path.join(publicDocsDir, 'examples'), { recursive: true, force: true });
  fs.rmSync(path.join(publicDocsDir, 'assets', 'craft'), { recursive: true, force: true });
  fs.rmSync(path.join(publicDocsDir, 'assets', 'diagrams'), { recursive: true, force: true });
  fs.rmSync(path.join(publicDocsDir, 'assets', 'worm-farm'), { recursive: true, force: true });

  for (const [relativePath, bytes] of [...exampleFiles, ...imageFiles]) {
    const outputPath = path.join(publicDocsDir, relativePath);
    fs.mkdirSync(path.dirname(outputPath), { recursive: true });
    fs.writeFileSync(outputPath, bytes);
  }
  void builtBook;
}

function copyHtmlAssets(builtBook: ReturnType<typeof buildEckyIrBook>) {
  for (const asset of builtBook.assets) {
    const source = path.join(root, asset.sourcePath);
    const target = path.join(outputDir, asset.outputPath);
    fs.mkdirSync(path.dirname(target), { recursive: true });
    fs.copyFileSync(source, target);
  }
}

function copyEpubAssets(builtBook: ReturnType<typeof buildEckyIrBook>, oebpsDir: string) {
  for (const asset of builtBook.assets) {
    const source = path.join(root, asset.sourcePath);
    const target = path.join(oebpsDir, asset.outputPath);
    fs.mkdirSync(path.dirname(target), { recursive: true });
    fs.copyFileSync(source, target);
  }
}

function escapeXml(value: string): string {
  return value
    .replaceAll('&', '&amp;')
    .replaceAll('<', '&lt;')
    .replaceAll('>', '&gt;')
    .replaceAll('"', '&quot;')
    .replaceAll("'", '&apos;');
}
