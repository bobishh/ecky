import fs from 'node:fs';
import path from 'node:path';
import { createHash } from 'node:crypto';
import { fileURLToPath } from 'node:url';

const AGENT_START = '<!-- ECKY_AGENT_REFERENCE_START -->';
const AGENT_END = '<!-- ECKY_AGENT_REFERENCE_END -->';

export const BOOK_CHAPTER_FILES = [
  ['craft-01', '01-first-part.md'],
  ['craft-02', '02-sketches-and-shells.md'],
  ['craft-03', '03-revolve-sweep-loft.md'],
  ['craft-04', '04-components-and-ports.md'],
  ['craft-05', '05-mechanisms-and-fit.md'],
  ['craft-06', '06-print-in-place.md'],
  ['craft-07', '07-procedural-surfaces.md'],
  ['craft-08', '08-verification-and-production.md'],
] as const;

export type EckyIrContentProjection = {
  reference: string;
  agentReference: string;
};

export function projectEckyIrContent(corpus: string): EckyIrContentProjection {
  const normalized = corpus.replace(/\r\n/g, '\n');
  const agentStart = normalized.indexOf(AGENT_START);
  const agentEnd = normalized.indexOf(AGENT_END);
  if (agentStart === -1 || agentEnd === -1 || agentEnd <= agentStart) {
    throw new Error('Ecky corpus must contain one bounded agent reference.');
  }

  const rawReference = normalized.slice(0, agentStart).trim();
  const reference = `${projectHumanReference(rawReference).trim()}\n`;
  const agentReference = `${normalized.slice(agentStart + AGENT_START.length, agentEnd).trim()}\n`;

  return { reference, agentReference };
}

function projectHumanReference(markdown: string): string {
  const documented = new Set(
    [...markdown.matchAll(/^#{3,4} `([^`]+)`/gm)].map((match) => match[1]),
  );
  return markdown.replace(
    /<!-- ECKY_GENERATED_SURFACE_REFERENCE_START -->([\s\S]*?)<!-- ECKY_GENERATED_SURFACE_REFERENCE_END -->/,
    (_, table: string) => {
      const undocumented = table
        .split('\n')
        .filter((line) => line.startsWith('| `'))
        .flatMap((line) => {
          const columns = line
            .slice(1, -1)
            .split(/(?<!\\)\|/)
            .map((cell) => cell.trim());
          const name = columns[0].replaceAll('`', '');
          if (documented.has(name)) return [];
          const signature = columns[2].replace(/^`|`$/g, '').replaceAll('\\|', '|');
          const description = columns[4].replaceAll('\\`', '`');
          const example = columns[5].replace(/^`|`$/g, '').replaceAll('\\|', '|');
          return [
            `### \`${name}\`\n\n\`${signature}\`\n\n${description}\n\n\`\`\`scheme\n${example}\n\`\`\``,
          ];
        });
      if (!undocumented.length) return '';
      return `## Additional Compiler Surface\n\n${undocumented.join('\n\n')}`;
    },
  );
}

export function syncEckyIrContent(root: string, check = false): void {
  const corpusPath = path.join(root, 'docs/books/ecky-ir/ecky-ir-corpus.md');
  const projection = projectEckyIrContent(fs.readFileSync(corpusPath, 'utf8'));
  const outputs = [
    [path.join(root, 'public/docs/ecky-ir.md'), projection.reference],
    [path.join(root, 'public/docs/ecky-agent-reference.md'), projection.agentReference],
  ] as const;
  const drift: string[] = [];

  for (const [outputPath, content] of outputs) {
    const current = fs.existsSync(outputPath) ? fs.readFileSync(outputPath, 'utf8') : null;
    if (current === content) continue;
    if (check) {
      drift.push(path.relative(root, outputPath));
      continue;
    }
    fs.mkdirSync(path.dirname(outputPath), { recursive: true });
    fs.writeFileSync(outputPath, content);
  }

  const { chapters } = readPublishedChapters(root);
  const bookPath = path.join(root, 'public/tutorials/ecky-book.md');
  const introPath = path.join(root, 'docs/books/ecky-ir/introduction.md');
  const learningBook = buildLearningMarkdown(chapters, fs.readFileSync(introPath, 'utf8'));
  if (!fs.existsSync(bookPath) || fs.readFileSync(bookPath, 'utf8') !== learningBook) {
    if (check) drift.push('public/tutorials/ecky-book.md');
    else {
      fs.mkdirSync(path.dirname(bookPath), { recursive: true });
      fs.writeFileSync(bookPath, learningBook);
    }
  }

  if (drift.length) {
    throw new Error(`Published Ecky content drifted: ${drift.join(', ')}`);
  }
}

export function readPublishedChapters(
  root: string,
  sourceBase = '/docs',
  imageBase = sourceBase,
) {
  const exampleFiles = new Map<string, Buffer>();
  const imageFiles = new Map<string, Buffer>();
  const chapters = BOOK_CHAPTER_FILES.map(([id, file]) => {
    const contentPath = path.join(root, 'docs', 'books', 'ecky-ir', 'chapters', file);
    const resolveSource = (relativePath: string) => {
      const sourcePath = path.resolve(path.dirname(contentPath), relativePath);
      if (!sourcePath.startsWith(`${root}${path.sep}`)) {
        throw new Error(`Chapter source outside repository: ${relativePath}`);
      }
      return sourcePath;
    };
    const markdown = fs
      .readFileSync(contentPath, 'utf8')
      .replace(/<!-- example: ([^\n]+\.ecky) -->/g, (_, relativePath: string) => {
        const code = fs.readFileSync(resolveSource(relativePath), 'utf8').trim();
        return `\`\`\`scheme\n${code}\n\`\`\``;
      })
      .replace(/!\[([^\]]*)\]\(([^)]+)\)/g, (_, label: string, relativePath: string) => {
        const sourcePath = resolveSource(relativePath);
        const assetRoot = path.join(root, 'docs/books/ecky-ir/assets');
        if (!sourcePath.startsWith(`${assetRoot}${path.sep}`)) {
          throw new Error(`Chapter image outside book assets: ${relativePath}`);
        }
        const localPath = `assets/${path.relative(assetRoot, sourcePath).split(path.sep).join('/')}`;
        const bytes = fs.readFileSync(sourcePath);
        const hash = createHash('sha256').update(bytes).digest('hex').slice(0, 12);
        const assetPath = `${path.posix.dirname(localPath)}/${hash}-${path.basename(sourcePath)}`;
        imageFiles.set(assetPath, bytes);
        // EPUB reads canonical local paths; web/app serve immutable content-hashed URLs.
        return `![${label}](${imageBase ? `${imageBase}/${assetPath}` : localPath})`;
      })
      .replace(/(?<!!)\[([^\]]+)\]\(([^)]+\.ecky)\)/g, (_, label: string, relativePath: string) => {
        const sourcePath = resolveSource(relativePath);
        const bytes = fs.readFileSync(sourcePath);
        const hash = createHash('sha256').update(bytes).digest('hex').slice(0, 12);
        const assetPath = `examples/${hash}-${path.basename(sourcePath)}`;
        exampleFiles.set(assetPath, bytes);
        return `[${label}](${sourceBase}/${assetPath})`;
      });
    const title = markdown.match(/^title:\s*(.+)$/m)?.[1]?.trim() ?? id;
    return {
      id,
      sectionSlug: file.replace(/\.md$/, ''),
      title,
      markdown,
      checkpoints: [],
    };
  });

  return { chapters, exampleFiles, imageFiles };
}

export function buildLearningMarkdown(
  chapters: Array<{ title: string; markdown: string }>,
  introduction: string,
): string {
  return (
    [
      introduction.trim(),
      '',
      ...chapters.map((chapter) => {
        const body = chapter.markdown
          .replace(/^---\s*\n[\s\S]*?\n---\s*\n/, '')
          .replace(/^# .+\n+/, '')
          .replace(/^### /gm, '#### ')
          .replace(/^## /gm, '### ');
        return `## ${chapter.title}\n\n${body.trim()}`;
      }),
      '',
    ]
      .join('\n')
      .trimEnd() + '\n'
  );
}

const invokedPath = process.argv[1] ? path.resolve(process.argv[1]) : '';
if (invokedPath === fileURLToPath(import.meta.url)) {
  const check = process.argv.includes('--check');
  syncEckyIrContent(process.cwd(), check);
  console.log(check ? 'Published Ecky content is current.' : 'Published Ecky content synchronized.');
}
