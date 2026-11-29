import assert from 'node:assert/strict';
import fs from 'node:fs';
import path from 'node:path';
import test from 'node:test';

import { projectEckyIrContent } from '../../../scripts/ecky_ir_content';

const root = process.cwd();

test('canonical corpus starts cleanly as the organized Language Reference', () => {
  const corpus = fs.readFileSync(
    path.join(root, 'docs/books/ecky-ir/ecky-ir-corpus.md'),
    'utf8',
  );

  assert.match(corpus, /^# Ecky Language Reference\n/);
  assert.match(corpus, /^## Operation Index$/m);
  assert.doesNotMatch(corpus, /## First Solid:/);
  assert.doesNotMatch(corpus, /legacy-build123d/);
  assert.doesNotMatch(corpus, /\/docs\/chapters\/level-01-corner-bracket\//);
  assert.match(corpus, /\/docs\/chapters\/01-first-part\//);
});

test('canonical corpus projects human reference and agent reference cleanly with zero graveyard stubs', () => {
  const corpus = fs.readFileSync(
    path.join(root, 'docs/books/ecky-ir/ecky-ir-corpus.md'),
    'utf8',
  );
  const projected = projectEckyIrContent(corpus);
  const compactReference = projected.reference.replace(/\s+/g, ' ');
  const compactAgentReference = projected.agentReference.replace(/\s+/g, ' ');

  assert.match(projected.reference, /^# Ecky Language Reference$/m);
  assert.match(projected.reference, /^## Operation Index$/m);
  assert.match(projected.reference, /^## Primitive Solids and Sketches$/m);
  assert.match(projected.reference, /^## Threads, Meshes, and Procedural Ops$/m);
  assert.match(projected.reference, /\[`box`\]\(#box\)/);
  assert.match(projected.reference, /### `torus`/);
  assert.match(projected.reference, /### `place-component`/);
  assert.match(projected.reference, /### `analysis`/);
  assert.doesNotMatch(projected.reference, /Additional Compiler Surface|Complete Compiler Surface/);
  assert.doesNotMatch(projected.reference, /Available backends|legacy-build123d|ECKY_AGENT_REFERENCE/);
  assert.match(projected.reference, /^### Live package references$/m);
  assert.match(projected.reference, /\(import-component/);
  assert.match(compactReference, /application-global content-addressed store/);
  assert.match(compactReference, /never calls FreeCAD, converts through STL, invokes `solidify`/);

  assert.match(projected.agentReference, /^# Ecky language reference$/m);
  assert.match(projected.agentReference, /Return one complete `\(model \.\.\.\)` program/);
  assert.match(compactAgentReference, /`component_get` is vendor mode/);
  assert.match(compactAgentReference, /committed exact dependency lock/);
  assert.match(compactAgentReference, /STEP-backed live components/);
});

test('published references equal their canonical projections', () => {
  const corpus = fs.readFileSync(
    path.join(root, 'docs/books/ecky-ir/ecky-ir-corpus.md'),
    'utf8',
  );
  const projected = projectEckyIrContent(corpus);

  assert.equal(
    fs.readFileSync(path.join(root, 'public/docs/ecky-ir.md'), 'utf8'),
    projected.reference,
  );
  assert.equal(
    fs.readFileSync(path.join(root, 'public/docs/ecky-agent-reference.md'), 'utf8'),
    projected.agentReference,
  );
});
