import { escapeHtml } from './eckyIrGuide';

export type DocsNavItem = {
  href: string;
  label: string;
  badge?: string;
  current?: boolean;
  slug?: string;
};

export type DocsShellOptions = {
  pageTitle: string;
  metaDescription: string;
  basePath: string;
  epubPath: string;
  rawMarkdownPath?: string;
  activeNav: 'chapters' | 'reference';
  headerTitle: string;
  headerTitleHref: string;
  tocHeading: string;
  tocAriaLabel: string;
  tocItems: DocsNavItem[];
  mainHtml: string;
  footerLabel: string;
  footerLinkHref: string;
  footerLinkText: string;
  includeAnalytics?: boolean;
};

export type DocsSearchEntry = {
  title: string;
  section: string;
  kind: 'chapter' | 'reference' | 'op';
  url: string;
  excerpt: string;
};

export function normalizeDocsBasePath(basePath: string): string {
  return `/${basePath.replace(/^\/+|\/+$/g, '')}`;
}

export function renderDocsDocumentShell(options: DocsShellOptions): string {
  const base = normalizeDocsBasePath(options.basePath);
  const tocLinks = options.tocItems
    .map((item) => {
      const currentAttr = item.current ? ' aria-current="page"' : '';
      const slugAttr = item.slug ? ` data-section-slug="${escapeHtml(item.slug)}"` : '';
      const badge = item.badge ? `<span class="docs-status">${escapeHtml(item.badge)}</span>` : '';
      return `<a class="docs-toc__link"${slugAttr} href="${escapeHtml(item.href)}"${currentAttr}>
        <span class="docs-toc__label">${escapeHtml(item.label)}</span>${badge}
      </a>`;
    })
    .join('');

  const rawLink = options.rawMarkdownPath
    ? `<a class="docs-action docs-action--raw" href="${escapeHtml(options.rawMarkdownPath)}" type="text/markdown">Raw .md</a>`
    : '';
  const analyticsTag = options.includeAnalytics
    ? '\n    <script defer src="/analytics-bootstrap.js"></script>'
    : '';

  return `<!doctype html>
<html lang="en">
  <head>
    <meta charset="utf-8" />
    <meta name="viewport" content="width=device-width, initial-scale=1" />
    <title>${escapeHtml(options.pageTitle)}</title>
    <meta name="description" content="${escapeHtml(options.metaDescription)}" />
    <meta name="robots" content="index, follow" />
    <link rel="icon" href="/favicon.svg" type="image/svg+xml" />
    <link rel="preconnect" href="https://fonts.googleapis.com" />
    <link rel="preconnect" href="https://fonts.gstatic.com" crossorigin />
    <link href="https://fonts.googleapis.com/css2?family=Fira+Code:wght@400;500;600&family=Inter:wght@400;500;600;700&family=Space+Grotesk:wght@500;600;700&display=swap" rel="stylesheet" />${analyticsTag}
    <style>${renderUnifiedDocsStylesheet()}</style>
    <script src="${escapeHtml(base)}/docs.js" defer></script>
  </head>
  <body data-docs-base="${escapeHtml(base)}">
    <header class="docs-header">
      <div class="docs-header__inner">
        <button class="docs-menu" type="button" aria-controls="docs-toc" aria-expanded="false">☰ Contents</button>
        <a class="docs-header__home" href="/">← Ecky CAD</a>
        <span class="docs-header__sep">/</span>
        <a class="docs-header__title" href="${escapeHtml(options.headerTitleHref)}">${escapeHtml(options.headerTitle)}</a>
        <div class="docs-search">
          <input class="docs-search__input" type="search" placeholder="Search chapters &amp; ops (/)" aria-label="Search documentation" autocomplete="off" />
          <div class="docs-search__results" role="listbox" hidden></div>
        </div>
        <nav class="docs-header__actions" aria-label="Documentation">
          <a class="docs-action${options.activeNav === 'chapters' ? ' docs-action--active' : ''}" href="${escapeHtml(base)}/chapters/">Book</a>
          <a class="docs-action${options.activeNav === 'reference' ? ' docs-action--active' : ''}" href="${escapeHtml(base)}/">Reference</a>
          ${rawLink}
          <a class="docs-action docs-action--primary" href="${escapeHtml(options.epubPath)}">EPUB ↓</a>
        </nav>
      </div>
    </header>

    <div class="docs-shell">
      <button class="docs-backdrop" type="button" aria-label="Close contents" tabindex="-1"></button>
      <div class="docs-layout">
        <nav class="docs-toc" id="docs-toc" aria-label="${escapeHtml(options.tocAriaLabel)}">
          <div class="docs-toc__head">
            <span>${escapeHtml(options.tocHeading)}</span>
            <button class="docs-toc__close" type="button" aria-label="Close contents">×</button>
          </div>
          <div class="docs-toc__list">${tocLinks}</div>
        </nav>

        <main class="docs-main">${options.mainHtml}</main>
      </div>
    </div>

    <footer class="docs-footer">
      <span>${escapeHtml(options.footerLabel)}</span>
      <a href="${escapeHtml(options.footerLinkHref)}">${escapeHtml(options.footerLinkText)}</a>
    </footer>
  </body>
</html>`;
}

export function renderEckyHighlightStyles(theme: 'dark' | 'light'): string {
  if (theme === 'light') {
    return `
      .ek-com { color: #6e675a; font-style: italic; }
      .ek-kw  { color: #8c4a12; font-weight: 600; }
      .ek-kind { color: #7a3e65; font-weight: 600; }
      .ek-op  { color: #1b5e54; font-weight: 600; }
      .ek-fn  { color: #2b5486; }
      .ek-name { color: #5b3b12; font-weight: 600; }
      .ek-call { color: #2b5486; }
      .ek-str { color: #3d6b2c; }
      .ek-num { color: #9c3d28; }
      .ek-atom { color: #6c468c; }
      .ek-sym { color: #231f1a; }
      .ek-p1  { color: #8b6a2b; }
      .ek-p2  { color: #4c6c8c; }
      .ek-p3  { color: #527a61; }
    `;
  }
  return `
    .ek-com { color: #6c7696; font-style: italic; }
    .ek-kw  { color: #e1b766; font-weight: 500; }
    .ek-kind { color: #d59ad6; }
    .ek-op  { color: #7ac9a8; font-weight: 500; }
    .ek-fn  { color: #8ab4e8; }
    .ek-name { color: #f4d99e; font-weight: 600; }
    .ek-call { color: #9fc4f0; }
    .ek-str { color: #a7d48c; }
    .ek-num { color: #e89674; }
    .ek-atom { color: #c7a6ea; }
    .ek-sym { color: #d7dce8; }
    .ek-p1  { color: #c8924f; }
    .ek-p2  { color: #7a9ec9; }
    .ek-p3  { color: #6da88d; }
  `;
}

export function renderUnifiedDocsStylesheet(): string {
  return `
  :root {
    --bg: #111524;
    --bg-100: #161c30;
    --bg-200: #0c0f1b;
    --bg-300: #252d47;
    --text: #e4e7f0;
    --text-dim: #9aa3be;
    --primary: #c8924f;
    --secondary: #e1b766;
    --border: #252d47;
    --border-bright: #3a4569;
    --header-h: 58px;
    --font-body: 'Inter', system-ui, -apple-system, sans-serif;
    --font-mono: 'Fira Code', 'SF Mono', 'Cascadia Code', ui-monospace, monospace;
    --font-display: 'Space Grotesk', system-ui, sans-serif;
  }

  * { box-sizing: border-box; border-radius: 0; margin: 0; }
  html { scroll-behavior: smooth; scroll-padding-top: 84px; }
  body {
    min-height: 100vh;
    overflow-x: hidden;
    background: var(--bg);
    color: var(--text);
    font: 16.5px/1.72 var(--font-body);
    background-image:
      linear-gradient(rgba(200, 146, 79, 0.028) 1px, transparent 1px),
      linear-gradient(90deg, rgba(200, 146, 79, 0.028) 1px, transparent 1px);
    background-size: 28px 28px;
    -webkit-font-smoothing: antialiased;
  }
  a { color: var(--primary); text-decoration: none; }
  a:hover { color: var(--secondary); text-decoration: underline; text-underline-offset: 3px; }
  code {
    padding: 0.1em 0.34em;
    background: rgba(200, 146, 79, 0.11);
    color: var(--secondary);
    font-family: var(--font-mono);
    font-size: 0.86em;
  }

  .docs-header {
    position: sticky;
    top: 0;
    z-index: 50;
    height: var(--header-h);
    border-bottom: 1px solid var(--border);
    background: rgba(17, 21, 36, 0.96);
    backdrop-filter: blur(12px);
  }
  .docs-header__inner {
    width: min(1280px, 100%);
    height: 100%;
    margin: 0 auto;
    padding: 0 1.25rem;
    display: flex;
    align-items: center;
    gap: 0.65rem;
    font-size: 0.82rem;
  }
  .docs-header__home { color: var(--text-dim); white-space: nowrap; }
  .docs-header__sep { color: var(--border-bright); }
  .docs-header__title {
    overflow: hidden;
    color: var(--text);
    font-family: var(--font-display);
    font-weight: 600;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .docs-search {
    position: relative;
    margin-left: auto;
    width: min(260px, 28vw);
  }
  .docs-search__input {
    width: 100%;
    padding: 0.34rem 0.65rem;
    border: 1px solid var(--border-bright);
    background: var(--bg-200);
    color: var(--text);
    font: 0.78rem var(--font-mono);
    outline: none;
  }
  .docs-search__input:focus { border-color: var(--primary); }
  .docs-search__input::placeholder { color: var(--text-dim); }
  .docs-search__results {
    position: absolute;
    top: calc(100% + 4px);
    left: 0;
    right: 0;
    max-height: 360px;
    overflow-y: auto;
    border: 1px solid var(--primary);
    background: var(--bg-100);
    box-shadow: 0 14px 32px rgba(0, 0, 0, 0.55);
    z-index: 90;
  }
  .docs-search__item {
    display: block;
    padding: 0.55rem 0.75rem;
    border-bottom: 1px solid var(--border);
    color: var(--text);
    text-decoration: none;
  }
  .docs-search__item:hover, .docs-search__item:focus {
    background: rgba(200, 146, 79, 0.14);
    text-decoration: none;
  }
  .docs-search__item-meta {
    display: flex;
    justify-content: space-between;
    gap: 0.5rem;
    font: 0.64rem var(--font-mono);
    color: var(--secondary);
    text-transform: uppercase;
    letter-spacing: 0.06em;
  }
  .docs-search__item-title {
    display: block;
    font: 600 0.84rem var(--font-display);
    color: var(--text);
    margin-top: 0.12rem;
  }
  .docs-search__item-excerpt {
    display: block;
    font-size: 0.75rem;
    color: var(--text-dim);
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .docs-search__empty {
    padding: 0.75rem;
    font-size: 0.78rem;
    color: var(--text-dim);
  }

  .docs-header__actions { display: flex; gap: 0.45rem; }
  .docs-action {
    padding: 0.3rem 0.6rem;
    border: 1px solid var(--border-bright);
    color: var(--text);
    font: 500 0.68rem var(--font-mono);
    letter-spacing: 0.05em;
    text-transform: uppercase;
    white-space: nowrap;
  }
  .docs-action--active { border-color: var(--secondary); color: var(--secondary); background: rgba(225, 183, 102, 0.08); }
  .docs-action--primary { border-color: var(--primary); color: var(--primary); }
  .docs-menu {
    display: none;
    border: 1px solid var(--border-bright);
    background: var(--bg-100);
    color: var(--text);
    padding: 0.35rem 0.55rem;
    font: 600 0.72rem var(--font-mono);
    text-transform: uppercase;
    cursor: pointer;
  }

  .docs-shell, .docs-layout { overflow: hidden; }
  .docs-layout {
    width: min(1200px, 100%);
    min-height: calc(100vh - var(--header-h));
    margin: 0 auto;
    padding: 0 1.25rem 4rem;
    display: grid;
    grid-template-columns: 270px minmax(0, 780px);
    gap: 3rem;
  }
  .docs-toc {
    position: sticky;
    top: calc(var(--header-h) + 24px);
    align-self: start;
    max-height: calc(100vh - var(--header-h) - 48px);
    overflow-y: auto;
    padding: 1.2rem 0.5rem 1.4rem 0;
  }
  .docs-toc__head {
    padding: 0 0.6rem 0.7rem;
    border-bottom: 1px solid var(--border);
    color: var(--secondary);
    font: 600 0.7rem var(--font-display);
    letter-spacing: 0.09em;
    text-transform: uppercase;
  }
  .docs-toc__close { display: none; }
  .docs-toc__list { padding-top: 0.6rem; }
  .docs-toc__link {
    display: flex;
    align-items: baseline;
    justify-content: space-between;
    gap: 0.5rem;
    padding: 0.46rem 0.65rem;
    border-left: 2px solid transparent;
    color: var(--text-dim);
    font-size: 0.82rem;
    line-height: 1.35;
  }
  .docs-toc__link:hover { background: rgba(255, 255, 255, 0.03); color: var(--text); text-decoration: none; }
  .docs-toc__link[aria-current="page"] {
    border-left-color: var(--primary);
    background: rgba(200, 146, 79, 0.10);
    color: var(--secondary);
    font-weight: 500;
  }
  .docs-status {
    margin-left: 0.5rem;
    padding: 0.06rem 0.28rem;
    border: 1px solid #8a7215;
    color: var(--secondary);
    font: 500 0.58rem var(--font-mono);
    letter-spacing: 0.06em;
    text-transform: uppercase;
  }
  .docs-backdrop { display: none; }

  .docs-main {
    min-width: 0;
    max-width: 780px;
    overflow: hidden;
    padding: 2.75rem 0 1rem;
  }
  .docs-summary {
    margin-bottom: 2rem;
    padding: 1rem 1.15rem;
    overflow: hidden;
    border-left: 3px solid var(--primary);
    background: rgba(200, 146, 79, 0.07);
    color: var(--text-dim);
    font-size: 0.92rem;
  }
  .docs-summary p + p { margin-top: 0.55rem; }
  .docs-main__section { overflow: hidden; }
  .docs-main__eyebrow {
    margin-bottom: 0.55rem;
    color: var(--secondary);
    font: 500 0.7rem var(--font-mono);
    letter-spacing: 0.14em;
    text-transform: uppercase;
  }
  .docs-main__heading {
    margin-bottom: 1.65rem;
    padding-bottom: 0.85rem;
    border-bottom: 1px solid var(--border-bright);
    font: 700 clamp(1.75rem, 4.5vw, 2.45rem)/1.12 var(--font-display);
    letter-spacing: -0.025em;
  }

  .chapter-contents {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 0.45rem 0.75rem;
    margin: 0 0 2.1rem;
    padding: 0.9rem 1rem;
    border: 1px solid var(--border);
    background: var(--bg-100);
    font-size: 0.84rem;
  }
  .chapter-contents span {
    width: 100%;
    color: var(--text-dim);
    font: 600 0.66rem var(--font-mono);
    text-transform: uppercase;
    letter-spacing: 0.1em;
    margin-bottom: 0.15rem;
  }
  .chapter-contents a { color: var(--text); border-bottom: 1px solid transparent; }
  .chapter-contents a:hover { color: var(--secondary); border-bottom-color: var(--primary); text-decoration: none; }

  .docs-main__body p { margin-bottom: 1.05rem; color: var(--text); }
  .docs-main__body strong { color: #f5f7fc; font-weight: 600; }
  .docs-main__body em { color: #d5dbf0; }
  .docs-main__body ul, .docs-main__body ol { margin: 0 0 1.25rem; padding-left: 1.45rem; }
  .docs-main__body li { margin-bottom: 0.45rem; }
  .docs-main__body li > p { margin-bottom: 0.45rem; }
  .docs-main__body hr { border: 0; border-top: 1px solid var(--border-bright); margin: 2.25rem 0; }
  .docs-main__body h3, .docs-main__body h4 { scroll-margin-top: 84px; }
  .docs-main__body h3 {
    margin: 2.5rem 0 0.85rem;
    padding-bottom: 0.35rem;
    border-bottom: 1px solid var(--border);
    color: #f3f5fa;
    font: 600 1.32rem/1.25 var(--font-display);
  }
  .docs-main__body h4 {
    margin: 1.65rem 0 0.65rem;
    color: var(--secondary);
    font: 600 1.02rem var(--font-display);
  }
  .docs-main__body p code, .docs-main__body li code { overflow-wrap: anywhere; }
  .docs-main__body a { text-decoration: underline; text-underline-offset: 3px; }

  .docs-callout {
    margin: 1.35rem 0 1.5rem;
    padding: 0.95rem 1.15rem;
    border: 1px solid var(--border-bright);
    border-left: 3px solid var(--primary);
    background: rgba(200, 146, 79, 0.07);
  }
  .docs-callout p:last-child { margin-bottom: 0; }

  .docs-main__body pre, .docs-chapter-source pre {
    position: relative;
    max-width: 100%;
    overflow-x: auto;
    margin: 1.1rem 0 1.5rem;
    padding: 1.05rem 1.15rem;
    border: 1px solid var(--border-bright);
    background: var(--bg-200);
    color: #d7dce8;
    font: 0.83rem/1.58 var(--font-mono);
  }
  .docs-main__body pre code, .docs-chapter-source pre code {
    padding: 0;
    background: none;
    color: inherit;
    font-size: inherit;
  }
  .docs-copy-btn {
    position: absolute;
    top: 0.45rem;
    right: 0.45rem;
    padding: 0.2rem 0.5rem;
    border: 1px solid var(--border-bright);
    background: rgba(22, 28, 48, 0.92);
    color: var(--text-dim);
    font: 500 0.66rem var(--font-mono);
    text-transform: uppercase;
    letter-spacing: 0.05em;
    cursor: pointer;
  }
  .docs-copy-btn:hover { border-color: var(--primary); color: var(--secondary); }

  .docs-main__body table {
    display: block;
    width: 100%;
    overflow-x: auto;
    margin: 1.1rem 0 1.5rem;
    border-collapse: collapse;
    font-size: 0.86rem;
  }
  .docs-main__body th, .docs-main__body td {
    min-width: 110px;
    padding: 0.55rem 0.72rem;
    border: 1px solid var(--border);
    text-align: left;
    vertical-align: top;
  }
  .docs-main__body th {
    background: rgba(200, 146, 79, 0.10);
    color: var(--secondary);
    font-family: var(--font-display);
    font-weight: 600;
  }
  .docs-main__body tbody tr:hover { background: rgba(200, 146, 79, 0.04); }

  .docs-main__body figure, .docs-chapter-source figure {
    margin: 1.45rem 0 1.75rem;
    overflow: hidden;
  }
  .docs-main__body figure img, .docs-chapter-source figure img {
    display: block;
    width: 100%;
    height: auto;
    border: 1px solid var(--border-bright);
    background: var(--bg-200);
  }
  .docs-main__body figcaption, .docs-chapter-source figcaption {
    margin-top: 0.55rem;
    color: var(--text-dim);
    font-size: 0.82rem;
    line-height: 1.45;
  }

  .docs-chapter-sources { margin-top: 3rem; overflow: hidden; border-top: 1px solid var(--border); padding-top: 1.4rem; }
  .docs-chapter-sources > h2 { margin-bottom: 0.7rem; color: var(--primary); font: 600 1.2rem var(--font-display); }
  .docs-chapter-source { margin-bottom: 2.25rem; overflow: hidden; }
  .docs-chapter-source h3 { color: var(--secondary); font: 500 0.78rem var(--font-mono); overflow-wrap: anywhere; }

  .docs-pager {
    margin-top: 3rem;
    display: grid;
    grid-template-columns: minmax(0, 1fr) minmax(0, 1fr);
    gap: 0.85rem;
    overflow: hidden;
    border-top: 1px solid var(--border);
    padding-top: 1.15rem;
  }
  .docs-pager--chapters {
    margin-top: 1.8rem;
    grid-template-columns: repeat(2, minmax(0, 1fr));
  }
  .docs-pager__link {
    min-width: 0;
    padding: 0.9rem 1rem;
    overflow: hidden;
    border: 1px solid var(--border-bright);
    background: var(--bg-100);
    text-decoration: none !important;
  }
  .docs-pager__link:hover { border-color: var(--primary); background: rgba(200, 146, 79, 0.08); }
  .docs-pager__link span { display: block; color: var(--secondary); font: 500 0.66rem var(--font-mono); text-transform: uppercase; letter-spacing: 0.08em; }
  .docs-pager__link strong { display: block; margin-top: 0.22rem; color: var(--text); font: 600 0.95rem/1.35 var(--font-display); }
  .docs-pager__link--next { text-align: right; }

  .docs-footer {
    max-width: 1200px;
    margin: 0 auto;
    padding: 1.4rem 1.25rem;
    display: flex;
    justify-content: space-between;
    overflow: hidden;
    border-top: 1px solid var(--border);
    color: var(--text-dim);
    font-size: 0.76rem;
  }

  ${renderEckyHighlightStyles('dark')}

  @media (max-width: 860px) {
    html.docs-nav-open,
    html.docs-nav-open body { overflow: hidden; overscroll-behavior: none; }
    .docs-header__inner { padding: 0 0.7rem; gap: 0.45rem; }
    .docs-menu { display: inline-flex; }
    .docs-header__home, .docs-header__sep { display: none; }
    .docs-header__title { font-size: 0.78rem; }
    .docs-search { display: none; }
    .docs-header__actions { margin-left: auto; }
    .docs-action { padding: 0.28rem 0.44rem; font-size: 0.62rem; }
    .docs-action--primary, .docs-action--raw { display: none; }
    .docs-shell,
    .docs-layout,
    .docs-main,
    .docs-main__section { overflow: visible; }
    .docs-layout { display: block; min-height: 0; padding: 0 1rem 3rem; }
    .docs-main { max-width: none; padding-top: 1.8rem; }
    .docs-summary { margin-bottom: 1.4rem; }

    .docs-toc {
      display: none;
      position: fixed;
      z-index: 80;
      top: var(--header-h);
      bottom: 0;
      left: 0;
      width: min(330px, 88vw);
      height: calc(100vh - var(--header-h));
      height: calc(100dvh - var(--header-h));
      max-height: calc(100vh - var(--header-h));
      max-height: calc(100dvh - var(--header-h));
      padding: 0;
      overflow-y: auto;
      overscroll-behavior-y: contain;
      touch-action: pan-y;
      -webkit-overflow-scrolling: touch;
      border-right: 1px solid var(--border-bright);
      background: var(--bg-100);
    }
    .docs-shell--nav-open .docs-toc { display: block; }
    .docs-main__body table { display: block; overflow-x: auto; -webkit-overflow-scrolling: touch; }
    .docs-toc__head {
      position: sticky;
      top: 0;
      z-index: 2;
      padding: 0.8rem 0.9rem;
      display: flex;
      align-items: center;
      justify-content: space-between;
      background: var(--bg-100);
    }
    .docs-toc__close {
      display: block;
      border: 0;
      background: transparent;
      color: var(--text);
      font: 1.4rem/1 var(--font-mono);
      cursor: pointer;
    }
    .docs-toc__list { padding: 0.5rem 0.6rem 1.5rem; }
    .docs-toc__link { min-height: 44px; align-items: center; padding: 0.7rem 0.75rem; }
    .docs-backdrop {
      position: fixed;
      z-index: 70;
      inset: var(--header-h) 0 0;
      width: 100%;
      border: 0;
      background: rgba(8, 9, 18, 0.72);
    }
    .docs-shell--nav-open .docs-backdrop { display: block; }
    .docs-pager, .docs-pager--chapters { grid-template-columns: 1fr; }
  }
  `;
}

export function buildUnifiedDocsClientScript(): string {
  return `(function () {
  var root = document.documentElement;
  var shell = document.querySelector('.docs-shell');
  var menu = document.querySelector('.docs-menu');
  var close = document.querySelector('.docs-toc__close');
  var backdrop = document.querySelector('.docs-backdrop');

  function setOpen(open) {
    if (!shell || !menu) return;
    shell.classList.toggle('docs-shell--nav-open', open);
    root.classList.toggle('docs-nav-open', open);
    menu.setAttribute('aria-expanded', open ? 'true' : 'false');
  }

  if (menu) {
    menu.addEventListener('click', function () {
      setOpen(menu.getAttribute('aria-expanded') !== 'true');
    });
  }
  if (close) close.addEventListener('click', function () { setOpen(false); });
  if (backdrop) backdrop.addEventListener('click', function () { setOpen(false); });
  document.addEventListener('keydown', function (event) {
    if (event.key === 'Escape') {
      setOpen(false);
      if (resultsBox) resultsBox.hidden = true;
    }
    if (event.key === '/' && searchInput && document.activeElement !== searchInput && !/INPUT|TEXTAREA/.test(document.activeElement.tagName)) {
      event.preventDefault();
      searchInput.focus();
    }
  });

  // Legacy hash redirect on /docs/
  if (window.location.pathname === '/docs/' && window.location.hash) {
    var slug = window.location.hash.slice(1);
    var legacyTarget = document.querySelector('[data-section-slug="' + slug + '"]');
    if (legacyTarget && legacyTarget.getAttribute('href')) {
      window.location.replace(legacyTarget.getAttribute('href'));
    }
  }

  // Copy buttons on fenced code blocks
  document.querySelectorAll('.docs-main__body pre').forEach(function (pre) {
    var code = pre.querySelector('code');
    if (!code) return;
    var btn = document.createElement('button');
    btn.type = 'button';
    btn.className = 'docs-copy-btn';
    btn.textContent = 'Copy';
    btn.addEventListener('click', function () {
      var text = code.textContent || '';
      if (navigator.clipboard && navigator.clipboard.writeText) {
        navigator.clipboard.writeText(text).then(function () {
          btn.textContent = 'Copied';
          setTimeout(function () { btn.textContent = 'Copy'; }, 1500);
        });
      }
    });
    pre.appendChild(btn);
  });

  // Client-side instant search
  var searchInput = document.querySelector('.docs-search__input');
  var resultsBox = document.querySelector('.docs-search__results');
  var docsBase = document.body.getAttribute('data-docs-base') || '/docs';
  var searchIndex = null;
  var loadingIndex = false;

  function loadIndex(cb) {
    if (searchIndex) { cb(searchIndex); return; }
    if (loadingIndex) return;
    loadingIndex = true;
    fetch(docsBase + '/search-index.json')
      .then(function (r) { return r.ok ? r.json() : []; })
      .then(function (data) { searchIndex = data; loadingIndex = false; cb(searchIndex); })
      .catch(function () { loadingIndex = false; });
  }

  function escapeHtml(text) {
    return String(text || '').replace(/&/g, '&amp;').replace(/</g, '&lt;').replace(/>/g, '&gt;').replace(/"/g, '&quot;');
  }

  function scoreItem(item, q) {
    var title = (item.title || '').toLowerCase();
    var section = (item.section || '').toLowerCase();
    var excerpt = (item.excerpt || '').toLowerCase();
    var isRef = item.kind === 'reference';
    if (title === q) return isRef ? 100 : 90;
    if (title.indexOf(q) === 0) return isRef ? 75 : 65;
    if (title.indexOf(q) !== -1) return isRef ? 55 : 45;
    if (section.indexOf(q) !== -1) return isRef ? 30 : 25;
    if (excerpt.indexOf(q) !== -1) return isRef ? 15 : 10;
    return 0;
  }

  function renderResults(query) {
    if (!resultsBox) return;
    var q = query.trim().toLowerCase();
    if (!q) { resultsBox.hidden = true; resultsBox.innerHTML = ''; return; }
    loadIndex(function (items) {
      var matches = items
        .map(function (item) { return { item: item, score: scoreItem(item, q) }; })
        .filter(function (entry) { return entry.score > 0; })
        .sort(function (a, b) { return b.score - a.score; })
        .slice(0, 12)
        .map(function (entry) { return entry.item; });
      if (!matches.length) {
        resultsBox.innerHTML = '<div class="docs-search__empty">No matches for "' + escapeHtml(q) + '"</div>';
      } else {
        resultsBox.innerHTML = matches.map(function (m) {
          return '<a class="docs-search__item" href="' + escapeHtml(m.url) + '">' +
            '<span class="docs-search__item-meta"><span>' + escapeHtml(m.kind) + '</span><span>' + escapeHtml(m.section) + '</span></span>' +
            '<span class="docs-search__item-title">' + escapeHtml(m.title) + '</span>' +
            '<span class="docs-search__item-excerpt">' + escapeHtml(m.excerpt) + '</span>' +
          '</a>';
        }).join('');
      }
      resultsBox.hidden = false;
    });
  }

  if (searchInput && resultsBox) {
    searchInput.addEventListener('input', function () { renderResults(searchInput.value); });
    searchInput.addEventListener('focus', function () { if (searchInput.value.trim()) renderResults(searchInput.value); });
    document.addEventListener('click', function (e) {
      if (!e.target.closest('.docs-search')) resultsBox.hidden = true;
    });
  }
})();`;
}
