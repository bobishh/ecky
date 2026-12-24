// Tiny static file server for the docs-site e2e suite.
//
// Stages a production-mirroring directory under target/www/ from the already-built
// artifacts, then serves it. Run from repo root after `build:docs-site` + `build:book`:
//
//   npm run build:docs-site && npm run build:book && node sites/docs/serve.mjs
//
// Serves /docs/ exactly as nginx does in production.

import { createServer } from 'node:http';
import { copyFileSync, cpSync, existsSync, mkdirSync, promises as fs } from 'node:fs';
import { extname, isAbsolute, join, relative, sep } from 'node:path';

const port = Number(process.env.DOCS_E2E_PORT ?? 4245);
const root = process.cwd();
const wwwRoot = join(root, 'target', 'www');
const docsRoot = join(wwwRoot, 'docs');

function stage() {
  mkdirSync(docsRoot, { recursive: true });

  const docsSite = join(root, 'target', 'book', 'dist', 'docs-site');
  const docsHtml = join(docsSite, 'index.html');
  const bookDir = join(root, 'target', 'book', 'dist', 'books');
  const mdSource = join(root, 'public', 'docs', 'ecky-ir.md');
  const favicon = join(root, 'sites', 'landing', 'public', 'favicon.svg');
  const analyticsBootstrap = join(root, 'sites', 'landing', 'public', 'analytics-bootstrap.js');

  if (!existsSync(docsHtml)) {
    throw new Error(`Build the docs site first: expected ${docsHtml} (run: npm run build:docs-site)`);
  }
  if (!existsSync(bookDir)) {
    throw new Error(`Build the EPUB first: expected ${bookDir}/ (run: npm run build:book)`);
  }

  cpSync(docsSite, docsRoot, { recursive: true });
  cpSync(join(bookDir, 'assets'), join(docsRoot, 'assets'), { recursive: true });
  copyFileSync(join(bookDir, 'ecky-ir-field-guide.epub'), join(docsRoot, 'ecky-ir-field-guide.epub'));
  copyFileSync(mdSource, join(docsRoot, 'ecky-ir.md'));
  if (existsSync(favicon)) copyFileSync(favicon, join(wwwRoot, 'favicon.svg'));
  if (existsSync(analyticsBootstrap)) copyFileSync(analyticsBootstrap, join(wwwRoot, 'analytics-bootstrap.js'));

  console.log(`[docs-serve] staged ${docsRoot}`);
}

stage();
const canonicalRoot = await fs.realpath(wwwRoot);

const MIME = {
  '.html': 'text/html; charset=utf-8',
  '.md': 'text/markdown; charset=utf-8',
  '.ecky': 'text/plain; charset=utf-8',
  '.epub': 'application/epub+zip',
  '.png': 'image/png',
  '.svg': 'image/svg+xml',
  '.jpg': 'image/jpeg',
  '.css': 'text/css',
  '.js': 'text/javascript',
  '.json': 'application/json; charset=utf-8',
};

function isOutsideDirectory(directory, filePath) {
  const subpath = relative(directory, filePath);
  return subpath === '..' || subpath.startsWith(`..${sep}`) || isAbsolute(subpath);
}

const server = createServer(async (req, res) => {
  let urlPath;
  try {
    urlPath = decodeURIComponent((req.url ?? '').split('?')[0]);
  } catch {
    res.writeHead(400).end('invalid path');
    return;
  }
  if (!urlPath.startsWith('/') || urlPath.includes('\0') || urlPath.includes('\\')) {
    res.writeHead(400).end('invalid path');
    return;
  }
  const filePath = join(wwwRoot, urlPath, urlPath.endsWith('/') ? 'index.html' : '');
  if (isOutsideDirectory(wwwRoot, filePath)) {
    res.writeHead(403).end('forbidden');
    return;
  }
  try {
    const canonicalFile = await fs.realpath(filePath);
    if (isOutsideDirectory(canonicalRoot, canonicalFile)) {
      res.writeHead(403).end('forbidden');
      return;
    }
    if (!(await fs.stat(canonicalFile)).isFile()) {
      res.writeHead(404).end('not found');
      return;
    }
    const body = await fs.readFile(canonicalFile);
    const mime = MIME[extname(filePath).toLowerCase()] ?? 'application/octet-stream';
    res.writeHead(200, { 'content-type': mime }).end(body);
  } catch (error) {
    if (error.code === 'ENOENT' || error.code === 'ENOTDIR') {
      res.writeHead(404).end('not found');
    } else {
      res.writeHead(500).end('could not read file');
    }
  }
});

server.listen(port, '127.0.0.1', () => {
  console.log(`[docs-serve] serving http://127.0.0.1:${server.address().port}/docs/`);
});
