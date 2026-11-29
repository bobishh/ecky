#!/usr/bin/env node
/**
 * render_ecky_preview_png.mjs
 *
 * Deterministic studio PNG renderer for canonical Ecky CAD models.
 *
 *   canonical .ecky  --(native ecky / direct-occt)-->  manifest.json + part STLs
 *   part STLs        --(Three.js WebGL, headless Chromium, Z-up studio)-->  PNG
 *
 * Every published illustration comes directly from the native Direct OCCT mesh
 * and carries a sidecar `.manifest.json` binding the PNG to the source SHA-256
 * and rendered contentHash.
 *
 * Usage:
 *   node scripts/render_ecky_preview_png.mjs \
 *     --ecky docs/books/ecky-ir/examples/craft/01-cable-comb.ecky \
 *     --png  docs/books/ecky-ir/assets/craft/01-cable-comb.png \
 *     --width 1200 --height 760 --azimuth 38 --elevation 28 \
 *     [--param key=value ...] [--no-grid]
 */
import { createHash } from 'node:crypto';
import { createServer } from 'node:http';
import { existsSync } from 'node:fs';
import { mkdir, mkdtemp, readFile, rm, writeFile } from 'node:fs/promises';
import { tmpdir } from 'node:os';
import { dirname, join, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';
import { execFile } from 'node:child_process';
import { chromium } from '@playwright/test';

const here = dirname(fileURLToPath(import.meta.url));
const root = resolve(here, '..');

function parseArgs(argv) {
  const out = {
    ecky: null,
    png: null,
    width: 1200,
    height: 760,
    azimuth: 38,
    elevation: 28,
    fill: 0.74,
    grid: true,
    params: [],
  };
  for (let i = 2; i < argv.length; i += 1) {
    const a = argv[i];
    if (a === '--ecky') out.ecky = argv[++i];
    else if (a === '--png') out.png = argv[++i];
    else if (a === '--size') {
      const s = Number(argv[++i]);
      out.width = s;
      out.height = s;
    } else if (a === '--width') out.width = Number(argv[++i]);
    else if (a === '--height') out.height = Number(argv[++i]);
    else if (a === '--azimuth') out.azimuth = Number(argv[++i]);
    else if (a === '--elevation') out.elevation = Number(argv[++i]);
    else if (a === '--fill') out.fill = Number(argv[++i]);
    else if (a === '--no-grid') out.grid = false;
    else if (a === '--param') out.params.push(argv[++i]);
    else throw new Error(`Unknown argument: ${a}`);
  }
  if (!out.ecky || !out.png) {
    throw new Error('Usage: render_ecky_preview_png.mjs --ecky <path> --png <path>');
  }
  return out;
}

async function nativeRender(eckyAbs, stlAbs, params) {
  const eckyBin = resolve(root, 'src-tauri/target/debug/ecky');
  const cliArgs = ['render', '--backend', 'direct-occt', eckyAbs, '--stl', stlAbs, '--json'];
  for (const param of params) {
    cliArgs.push('--param', param);
  }
  return new Promise((resolveP, rejectP) => {
    execFile(eckyBin, cliArgs, { cwd: root, maxBuffer: 1 << 26 }, (err, stdout, stderr) => {
      if (err) {
        rejectP(new Error(`ecky render failed: ${err.message}\n${stderr}`));
        return;
      }
      const lines = stdout.trim().split('\n').filter(Boolean);
      const parsed = JSON.parse(lines[lines.length - 1]);
      resolveP({
        contentHash: parsed.contentHash,
        manifestPath: parsed.manifestPath,
        modelStlPath: parsed.modelStlPath,
      });
    });
  });
}

async function collectPartMeshes(manifestPath, fallbackStlPath) {
  const meshes = [];
  if (manifestPath && existsSync(manifestPath)) {
    const manifestDir = dirname(manifestPath);
    const manifest = JSON.parse(await readFile(manifestPath, 'utf8'));
    const seenPaths = new Set();
    for (const part of manifest.parts ?? []) {
      const rel = part.viewerAssetPath;
      if (!rel || rel === 'model.stl') continue;
      const abs = resolve(manifestDir, rel);
      if (seenPaths.has(abs) || !existsSync(abs)) continue;
      seenPaths.add(abs);
      meshes.push({
        id: part.partId || `part-${meshes.length + 1}`,
        bytes: await readFile(abs),
      });
    }
  }
  if (!meshes.length) {
    meshes.push({
      id: 'model',
      bytes: await readFile(fallbackStlPath),
    });
  }
  return meshes;
}

const STUDIO_PALETTE = [
  { color: 0xc9934c, roughness: 0.36, metalness: 0.22 }, // warm anodized bronze
  { color: 0x6f8fb0, roughness: 0.40, metalness: 0.24 }, // brushed slate steel
  { color: 0x6da189, roughness: 0.42, metalness: 0.16 }, // oxidized sage alloy
  { color: 0xd6c8b2, roughness: 0.48, metalness: 0.10 }, // warm ceramic ivory
  { color: 0xc86f4c, roughness: 0.38, metalness: 0.20 }, // burnt copper
  { color: 0x8a82b5, roughness: 0.42, metalness: 0.18 }, // muted titanium violet
];

const HARNESS = (params, partCount) => `<!doctype html>
<html><head><meta charset="utf-8"><title>studio-render</title>
<style>html,body{margin:0;background:#0e1222;overflow:hidden;}canvas{display:block;}</style>
</head><body>
<script type="module">
import * as THREE from '/three/three.module.js';

const PALETTE = ${JSON.stringify(STUDIO_PALETTE)};

async function readStl(url) {
  const buf = await (await fetch(url)).arrayBuffer();
  const bytes = new Uint8Array(buf);
  const dv = new DataView(buf);
  const triCount = bytes.length >= 84 ? dv.getUint32(80, true) : 0;
  const expectedBinary = 84 + triCount * 50;
  const positions = [];
  if (expectedBinary === bytes.length && triCount > 0) {
    let off = 84;
    for (let i = 0; i < triCount; i += 1) {
      off += 12;
      for (let v = 0; v < 3; v += 1) {
        positions.push(
          dv.getFloat32(off, true),
          dv.getFloat32(off + 4, true),
          dv.getFloat32(off + 8, true),
        );
        off += 12;
      }
      off += 2;
    }
  } else {
    const text = new TextDecoder().decode(buf);
    const re = /vertex\\s+([-\\deE.+]+)\\s+([-\\deE.+]+)\\s+([-\\deE.+]+)/g;
    let m;
    while ((m = re.exec(text)) !== null) {
      positions.push(Number(m[1]), Number(m[2]), Number(m[3]));
    }
  }
  const geo = new THREE.BufferGeometry();
  geo.setAttribute('position', new THREE.Float32BufferAttribute(positions, 3));
  geo.computeVertexNormals();
  return geo;
}

function makeStudioBackdropTexture() {
  const c = document.createElement('canvas');
  c.width = 512;
  c.height = 512;
  const ctx = c.getContext('2d');
  const grad = ctx.createRadialGradient(256, 224, 30, 256, 256, 360);
  grad.addColorStop(0, '#1c233c');
  grad.addColorStop(0.55, '#121629');
  grad.addColorStop(1, '#0b0e1a');
  ctx.fillStyle = grad;
  ctx.fillRect(0, 0, 512, 512);
  const tex = new THREE.CanvasTexture(c);
  tex.colorSpace = THREE.SRGBColorSpace;
  return tex;
}

try {
  const WIDTH = ${params.width};
  const HEIGHT = ${params.height};
  const canvas = document.createElement('canvas');
  canvas.width = WIDTH;
  canvas.height = HEIGHT;
  document.body.appendChild(canvas);

  const renderer = new THREE.WebGLRenderer({
    canvas,
    antialias: true,
    preserveDrawingBuffer: true,
    alpha: false,
  });
  renderer.setPixelRatio(1);
  renderer.setSize(WIDTH, HEIGHT, false);
  renderer.outputColorSpace = THREE.SRGBColorSpace;
  renderer.toneMapping = THREE.ACESFilmicToneMapping;
  renderer.toneMappingExposure = 1.12;

  const scene = new THREE.Scene();
  scene.background = makeStudioBackdropTexture();

  const modelGroup = new THREE.Group();
  scene.add(modelGroup);

  const partCount = ${partCount};
  for (let i = 0; i < partCount; i += 1) {
    const geo = await readStl('/part-' + i + '.stl');
    const swatch = PALETTE[i % PALETTE.length];
    const mat = new THREE.MeshStandardMaterial({
      color: swatch.color,
      metalness: swatch.metalness,
      roughness: swatch.roughness,
      polygonOffset: true,
      polygonOffsetFactor: 1,
      polygonOffsetUnits: 1,
    });
    const mesh = new THREE.Mesh(geo, mat);
    modelGroup.add(mesh);

    const edges = new THREE.EdgesGeometry(geo, 32);
    const lineMat = new THREE.LineBasicMaterial({
      color: 0x0b0e1a,
      transparent: true,
      opacity: 0.36,
    });
    mesh.add(new THREE.LineSegments(edges, lineMat));
  }

  const box = new THREE.Box3().setFromObject(modelGroup);
  const center = box.getCenter(new THREE.Vector3());
  const dims = box.getSize(new THREE.Vector3());
  const maxDim = Math.max(dims.x, dims.y, dims.z, 1);

  // Studio bed grid on the lowest Z plane (print bed reference).
  if (${params.grid ? 'true' : 'false'}) {
    const span = Math.max(dims.x, dims.y, maxDim * 1.15);
    const step = span > 160 ? 20 : span > 70 ? 10 : 5;
    const gridSize = Math.ceil((span * 2.2) / step) * step;
    const divisions = Math.max(8, Math.round(gridSize / step));
    const grid = new THREE.GridHelper(gridSize, divisions, 0x4b587c, 0x262e49);
    grid.rotation.x = Math.PI / 2; // rotate XZ GridHelper onto XY (Z-up)
    grid.position.set(center.x, center.y, box.min.z - 0.04);
    const mats = Array.isArray(grid.material) ? grid.material : [grid.material];
    for (const m of mats) {
      m.transparent = true;
      m.opacity = 0.52;
    }
    scene.add(grid);

    const bedGeo = new THREE.PlaneGeometry(gridSize, gridSize);
    const bedMat = new THREE.MeshStandardMaterial({
      color: 0x101526,
      roughness: 0.92,
      metalness: 0.04,
      transparent: true,
      opacity: 0.45,
    });
    const bed = new THREE.Mesh(bedGeo, bedMat);
    bed.position.set(center.x, center.y, box.min.z - 0.08);
    scene.add(bed);
  }

  // True Z-up spherical orbit camera (zero unintended roll).
  const fov = 28;
  const aspect = WIDTH / HEIGHT;
  const camera = new THREE.PerspectiveCamera(fov, aspect, maxDim * 0.01, maxDim * 80);
  camera.up.set(0, 0, 1);

  const az = (${params.azimuth} * Math.PI) / 180;
  const el = (${params.elevation} * Math.PI) / 180;
  const viewDir = new THREE.Vector3(
    Math.cos(el) * Math.sin(az),
    -Math.cos(el) * Math.cos(az),
    Math.sin(el),
  ).normalize();

  // Camera basis vectors in world space.
  const worldUp = new THREE.Vector3(0, 0, 1);
  const camRight = new THREE.Vector3().crossVectors(worldUp, viewDir).normalize();
  const camUp = new THREE.Vector3().crossVectors(viewDir, camRight).normalize();

  // Compute tight projected half-extents of all 8 bounding-box corners.
  const corners = [
    new THREE.Vector3(box.min.x, box.min.y, box.min.z),
    new THREE.Vector3(box.min.x, box.min.y, box.max.z),
    new THREE.Vector3(box.min.x, box.max.y, box.min.z),
    new THREE.Vector3(box.min.x, box.max.y, box.max.z),
    new THREE.Vector3(box.max.x, box.min.y, box.min.z),
    new THREE.Vector3(box.max.x, box.min.y, box.max.z),
    new THREE.Vector3(box.max.x, box.max.y, box.min.z),
    new THREE.Vector3(box.max.x, box.max.y, box.max.z),
  ];

  const vFovRad = (fov * Math.PI) / 180;
  const tanHalfV = Math.tan(vFovRad / 2);
  const tanHalfH = tanHalfV * aspect;
  const fill = ${params.fill};
  let dist = maxDim * 2;
  for (const c of corners) {
    const rel = c.clone().sub(center);
    const rx = Math.abs(rel.dot(camRight));
    const ry = Math.abs(rel.dot(camUp));
    const rz = rel.dot(viewDir);
    const reqV = ry / (tanHalfV * fill) + rz;
    const reqH = rx / (tanHalfH * fill) + rz;
    dist = Math.max(dist, reqV, reqH);
  }

  camera.position.copy(center).addScaledVector(viewDir, dist);
  camera.lookAt(center);
  camera.updateMatrixWorld();

  // 3-point studio lighting anchored to camera orientation so every angle reads clearly.
  const hemi = new THREE.HemisphereLight(0xdce6ff, 0x26293d, 0.95);
  scene.add(hemi);

  const key = new THREE.DirectionalLight(0xfff4e0, 2.35);
  key.position.copy(center)
    .addScaledVector(viewDir, dist * 1.1)
    .addScaledVector(camRight, -dist * 0.9)
    .addScaledVector(camUp, dist * 1.0);
  scene.add(key);

  const fillLight = new THREE.DirectionalLight(0x9fb8e8, 0.95);
  fillLight.position.copy(center)
    .addScaledVector(viewDir, dist * 0.6)
    .addScaledVector(camRight, dist * 1.1)
    .addScaledVector(camUp, -dist * 0.2);
  scene.add(fillLight);

  const rim = new THREE.DirectionalLight(0xe4b872, 1.15);
  rim.position.copy(center)
    .addScaledVector(viewDir, -dist * 1.0)
    .addScaledVector(camRight, dist * 0.6)
    .addScaledVector(camUp, dist * 0.85);
  scene.add(rim);

  renderer.render(scene, camera);

  // Measure non-background pixel coverage.
  const gl = renderer.getContext();
  const fb = new Uint8Array(WIDTH * HEIGHT * 4);
  gl.readPixels(0, 0, WIDTH, HEIGHT, gl.RGBA, gl.UNSIGNED_BYTE, fb);
  let nonBg = 0;
  for (let i = 0; i < fb.length; i += 4) {
    // Model materials have noticeably higher brightness/saturation than the dark studio backdrop.
    const r = fb[i];
    const g = fb[i + 1];
    const b = fb[i + 2];
    if (r > 52 || g > 56 || Math.abs(r - b) > 28) nonBg += 1;
  }
  window.__coverage = nonBg / (WIDTH * HEIGHT);
  window.__renderPng = canvas.toDataURL('image/png');
  window.__renderDone = true;
} catch (e) {
  window.__renderError = (e && e.stack) ? e.stack : String(e);
  window.__renderDone = true;
}
</script>
</body></html>`;

function startServer({ threeBuildDir, meshes, params }) {
  return new Promise((resolveP) => {
    const threeCache = new Map();
    async function readThree(name) {
      if (!threeCache.has(name)) threeCache.set(name, await readFile(join(threeBuildDir, name)));
      return threeCache.get(name);
    }
    const html = HARNESS(params, meshes.length);
    const server = createServer(async (req, res) => {
      try {
        const url = req.url.split('?')[0];
        if (url === '/' || url === '/index.html') {
          res.writeHead(200, { 'content-type': 'text/html' });
          res.end(html);
        } else if (url.startsWith('/three/')) {
          const name = url.replace(/^\/three\//, '');
          if (/\.js$/i.test(name)) {
            res.writeHead(200, { 'content-type': 'text/javascript' });
            res.end(await readThree(name));
          } else {
            res.writeHead(404);
            res.end('not found');
          }
        } else {
          const match = url.match(/^\/part-(\d+)\.stl$/);
          if (match) {
            const idx = Number(match[1]);
            if (meshes[idx]) {
              res.writeHead(200, { 'content-type': 'model/stl' });
              res.end(meshes[idx].bytes);
              return;
            }
          }
          res.writeHead(404);
          res.end('not found');
        }
      } catch (e) {
        res.writeHead(500);
        res.end(String(e));
      }
    });
    server.listen(0, '127.0.0.1', () => resolveP(server));
  });
}

async function main() {
  const args = parseArgs(process.argv);
  const eckyAbs = resolve(root, args.ecky);
  const pngAbs = resolve(root, args.png);
  const sourceBytes = await readFile(eckyAbs);
  const sourceSha256 = createHash('sha256').update(sourceBytes).digest('hex');

  const workDir = await mkdtemp(join(tmpdir(), 'ecky-png-'));
  const stlPath = join(workDir, 'model.stl');
  try {
    const { contentHash, manifestPath } = await nativeRender(eckyAbs, stlPath, args.params);
    const stlBytes = (await readFile(stlPath)).length;
    const meshes = await collectPartMeshes(manifestPath, stlPath);

    const threeBuildDir = resolve(root, 'node_modules/three/build');
    const server = await startServer({ threeBuildDir, meshes, params: args });
    const port = server.address().port;
    const baseURL = `http://127.0.0.1:${port}/`;

    const browser = await chromium.launch({
      args: ['--use-gl=angle', '--use-angle=swiftshader-webgl', '--ignore-gpu-blocklist'],
    });
    try {
      const page = await browser.newPage({
        viewport: { width: args.width, height: args.height },
        deviceScaleFactor: 1,
      });
      const errors = [];
      page.on('response', (r) => { if (r.status() >= 400) errors.push(`HTTP ${r.status()} ${r.url()}`); });
      page.on('requestfailed', (req) => errors.push(`REQFAIL ${req.url()} ${req.failure()?.errorText || ''}`));
      page.on('console', (m) => { if (m.type() === 'error') errors.push(`console:${m.text()}`); });
      page.on('pageerror', (e) => errors.push(String(e)));

      await page.goto(baseURL, { waitUntil: 'networkidle' });
      await page.waitForFunction(() => window.__renderDone === true, { timeout: 30000 });
      const err = await page.evaluate(() => window.__renderError);
      if (err) throw new Error(`WebGL render failed: ${err}\nconsole: ${errors.join(' | ')}`);

      const dataUrl = await page.evaluate(() => window.__renderPng);
      const coverage = await page.evaluate(() => window.__coverage);
      const pngBuffer = Buffer.from(dataUrl.split(',')[1], 'base64');
      await mkdir(dirname(pngAbs), { recursive: true });
      await writeFile(pngAbs, pngBuffer);

      const manifest = {
        sourcePath: args.ecky,
        sourceSha256,
        eckyContentHash: contentHash,
        params: args.params,
        partCount: meshes.length,
        stlBytes,
        pngPath: args.png,
        pngWidth: args.width,
        pngHeight: args.height,
        azimuth: args.azimuth,
        elevation: args.elevation,
        nonBackgroundCoverage: coverage,
        renderer: 'three-webgl-swiftshader-zup-studio',
        backend: 'direct-occt',
        generatedBy: 'scripts/render_ecky_preview_png.mjs',
      };
      await writeFile(`${pngAbs}.manifest.json`, `${JSON.stringify(manifest, null, 2)}\n`);
      console.log(
        `rendered ${args.png} (${args.width}x${args.height}, ${meshes.length} part(s), coverage ${(coverage * 100).toFixed(1)}%) from ${args.ecky}`,
      );
    } finally {
      await browser.close();
      server.close();
    }
  } finally {
    await rm(workDir, { recursive: true, force: true });
  }
}

main().catch((e) => {
  console.error(e);
  process.exit(1);
});
