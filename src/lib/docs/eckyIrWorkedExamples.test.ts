import assert from 'node:assert/strict';
import fs from 'node:fs';
import path from 'node:path';
import test from 'node:test';

type WorkedExampleStage = {
  id: string;
  title: string;
  source: string;
  focus: string[];
};

type WorkedExampleManifest = {
  project: string;
  stages: WorkedExampleStage[];
};

const root = process.cwd();

test('worked example manifest names an ordered, runnable toothbrush-holder progression', () => {
  const manifestPath = path.join(
    root,
    'docs',
    'books',
    'ecky-ir',
    'examples',
    'toothbrush-holder',
    'manifest.json',
  );
  const manifest = JSON.parse(fs.readFileSync(manifestPath, 'utf8')) as WorkedExampleManifest;

  assert.equal(manifest.project, 'Perforated toothbrush holder');
  assert.deepEqual(
    manifest.stages.map((stage) => stage.id),
    ['shell', 'drained-base', 'single-cutter', 'repeated-cutters'],
  );

  for (const stage of manifest.stages) {
    assert.ok(stage.title.length > 0);
    assert.ok(stage.focus.length > 0);
    const sourcePath = path.join(root, stage.source);
    assert.equal(path.extname(sourcePath), '.ecky');
    assert.ok(fs.existsSync(sourcePath), `${stage.id} source must exist`);
    assert.match(fs.readFileSync(sourcePath, 'utf8'), /^\s*(?:;;[^\n]*\n)*\(model\b/);
  }
});

test('Parametric Craft chapter 7 teaches one n-ary subtraction for Voronoi cell cutters', () => {
  const book = fs.readFileSync(path.join(root, 'public', 'tutorials', 'ecky-book.md'), 'utf8');

  assert.match(book, /^## Chapter 7: Procedural Geometry and Textured Walls$/m);
  assert.match(book, /one n-ary subtraction/i);
  assert.match(book, /\(voronoi-cell\b/);
});

test('reference uses the mirror signature accepted by the runtime', () => {
  const corpus = fs.readFileSync(
    path.join(root, 'docs', 'books', 'ecky-ir', 'ecky-ir-corpus.md'),
    'utf8',
  );

  assert.match(corpus, /\(mirror "x" 0 /);
  assert.doesNotMatch(corpus, /\(mirror :normal \(1 0 0\)/);
});
