#!/usr/bin/env node
/**
 * render_book_assets.mjs
 *
 * Renders studio PNG illustrations for the Parametric Craft book from canonical
 * `.ecky` sources using native Direct OCCT + Three.js Z-up studio.
 *
 * Skips shots whose sidecar `.manifest.json` already matches sourceSha256 and
 * shot parameters unless `--force` is passed. Runs up to 3 renders in parallel.
 */
import { createHash } from 'node:crypto';
import { existsSync, readFileSync } from 'node:fs';
import { execFile } from 'node:child_process';

const force = process.argv.includes('--force');

const SHOTS = [
  {
    ecky: 'docs/books/ecky-ir/examples/craft/01-cable-comb.ecky',
    png: 'docs/books/ecky-ir/assets/craft/01-cable-comb.png',
    width: 1200,
    height: 760,
    azimuth: 34,
    elevation: 30,
  },
  {
    ecky: 'docs/books/ecky-ir/examples/craft/02-valet-tray.ecky',
    png: 'docs/books/ecky-ir/assets/craft/02-valet-tray-assembled.png',
    width: 1200,
    height: 760,
    azimuth: 36,
    elevation: 28,
    params: ['print_layout=false'],
  },
  {
    ecky: 'docs/books/ecky-ir/examples/craft/02-valet-tray.ecky',
    png: 'docs/books/ecky-ir/assets/craft/02-valet-tray-print.png',
    width: 1200,
    height: 720,
    azimuth: 28,
    elevation: 38,
    params: ['print_layout=true'],
  },
  {
    ecky: 'docs/books/ecky-ir/examples/craft/03-pour-over-funnel.ecky',
    png: 'docs/books/ecky-ir/assets/craft/03-pour-over-funnel.png',
    width: 1200,
    height: 780,
    azimuth: 42,
    elevation: 24,
  },
  {
    ecky: 'docs/books/ecky-ir/examples/craft/04-modular-caddy.ecky',
    png: 'docs/books/ecky-ir/assets/craft/04-modular-caddy.png',
    width: 1200,
    height: 760,
    azimuth: 14,
    elevation: 30,
  },
  {
    ecky: 'docs/books/ecky-ir/examples/craft/05-threaded-case.ecky',
    png: 'docs/books/ecky-ir/assets/craft/05-threaded-case-print.png',
    width: 1200,
    height: 740,
    azimuth: 34,
    elevation: 32,
    params: ['print_layout=true'],
  },
  {
    ecky: 'docs/books/ecky-ir/examples/craft/05-threaded-case.ecky',
    png: 'docs/books/ecky-ir/assets/craft/05-threaded-case-assembled.png',
    width: 1080,
    height: 760,
    azimuth: 38,
    elevation: 24,
    params: ['print_layout=false'],
  },
  {
    ecky: 'docs/books/ecky-ir/examples/craft/05-fit-coupon.ecky',
    png: 'docs/books/ecky-ir/assets/craft/05-fit-coupon.png',
    width: 1200,
    height: 680,
    azimuth: 30,
    elevation: 34,
  },
  {
    ecky: 'docs/books/ecky-ir/examples/craft/06-articulated-chain.ecky',
    png: 'docs/books/ecky-ir/assets/craft/06-articulated-chain.png',
    width: 1280,
    height: 640,
    azimuth: 26,
    elevation: 34,
  },
  {
    ecky: 'docs/books/ecky-ir/examples/craft/06-joint-coupon.ecky',
    png: 'docs/books/ecky-ir/assets/craft/06-joint-coupon.png',
    width: 1120,
    height: 700,
    azimuth: 34,
    elevation: 32,
  },
  {
    ecky: 'docs/books/ecky-ir/examples/craft/07-voronoi-lantern.ecky',
    png: 'docs/books/ecky-ir/assets/craft/07-voronoi-lantern.png',
    width: 1200,
    height: 760,
    azimuth: 34,
    elevation: 26,
  },
  {
    ecky: 'docs/books/ecky-ir/examples/craft/08-cantilever-bracket.ecky',
    png: 'docs/books/ecky-ir/assets/craft/08-cantilever-bracket.png',
    width: 1200,
    height: 780,
    azimuth: 40,
    elevation: 24,
  },
];

function isFresh(shot) {
  if (force) return false;
  const manifestPath = `${shot.png}.manifest.json`;
  if (!existsSync(shot.png) || !existsSync(manifestPath)) return false;
  try {
    const manifest = JSON.parse(readFileSync(manifestPath, 'utf8'));
    const sha = createHash('sha256').update(readFileSync(shot.ecky)).digest('hex');
    return (
      manifest.sourceSha256 === sha
      && manifest.pngWidth === shot.width
      && manifest.pngHeight === shot.height
      && manifest.azimuth === shot.azimuth
      && manifest.elevation === shot.elevation
      && JSON.stringify(manifest.params ?? []) === JSON.stringify(shot.params ?? [])
    );
  } catch {
    return false;
  }
}

function renderShot(shot) {
  const args = [
    'scripts/render_ecky_preview_png.mjs',
    '--ecky', shot.ecky,
    '--png', shot.png,
    '--width', String(shot.width),
    '--height', String(shot.height),
    '--azimuth', String(shot.azimuth),
    '--elevation', String(shot.elevation),
  ];
  for (const param of shot.params ?? []) {
    args.push('--param', param);
  }
  return new Promise((resolve, reject) => {
    execFile(process.execPath, args, { maxBuffer: 1 << 24 }, (err, stdout, stderr) => {
      if (stdout) process.stdout.write(stdout);
      if (stderr) process.stderr.write(stderr);
      if (err) reject(new Error(`Failed ${shot.png}: ${err.message}`));
      else resolve();
    });
  });
}

const pending = SHOTS.filter((shot) => {
  if (isFresh(shot)) {
    console.log(`fresh   ${shot.png}`);
    return false;
  }
  return true;
});

const concurrency = 3;
let cursor = 0;
const failures = [];

async function worker() {
  while (cursor < pending.length) {
    const shot = pending[cursor++];
    try {
      await renderShot(shot);
    } catch (error) {
      failures.push(error);
    }
  }
}

await Promise.all(Array.from({ length: Math.min(concurrency, pending.length) }, () => worker()));
if (failures.length) {
  for (const err of failures) console.error(err.message);
  process.exit(1);
}
