import { lexEcky, type EckyTokenKind } from '../eckyLexer';

const TOKEN_CLASSES: Record<EckyTokenKind, string> = {
  comment: 'ek-com',
  keyword: 'ek-kw',
  kind: 'ek-kind',
  op: 'ek-op',
  helper: 'ek-fn',
  name: 'ek-name',
  call: 'ek-call',
  string: 'ek-str',
  number: 'ek-num',
  atom: 'ek-atom',
  symbol: 'ek-sym',
  paren1: 'ek-p1',
  paren2: 'ek-p2',
  paren3: 'ek-p3',
};

function escapeHtml(text: string): string {
  return text
    .replaceAll('&', '&amp;')
    .replaceAll('<', '&lt;')
    .replaceAll('>', '&gt;')
    .replaceAll('"', '&quot;');
}

/**
 * Render `.ecky` / Scheme source as syntax-highlighted HTML spans using the
 * canonical pure-TS Ecky lexer. Safe for both HTML5 and EPUB XHTML.
 */
export function highlightEckyHtml(source: string): string {
  const tokens = lexEcky(source);
  const parts: string[] = [];
  for (const token of tokens) {
    const safe = escapeHtml(token.text);
    if (!token.kind) {
      parts.push(safe);
    } else {
      parts.push(`<span class="${TOKEN_CLASSES[token.kind]}">${safe}</span>`);
    }
  }
  return parts.join('');
}

export function isEckyLanguage(language: string | undefined): boolean {
  const normalized = (language ?? '').trim().toLowerCase();
  return normalized === 'scheme' || normalized === 'ecky' || normalized === 'lisp';
}
