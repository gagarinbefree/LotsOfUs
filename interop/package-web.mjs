// Assemble a static, content-addressed inventory after Flutter and wasm-bindgen.
import { createHash } from 'node:crypto';
import { copyFile, mkdir, readFile, readdir, writeFile } from 'node:fs/promises';
import { join, relative, sep } from 'node:path';
import { fileURLToPath } from 'node:url';
import { chromium } from 'playwright-core';

const worker = new URL('../tools/web/service-worker.js', import.meta.url);
const required = ['index.html', 'manifest.webmanifest', 'boot.mjs', 'flutter_bootstrap.js',
  'main.dart.js', 'assets/fonts/fallback/Roboto-Regular.ttf', 'engine/lots.js',
  'engine/lots_bg.wasm', 'canvaskit/canvaskit.wasm', 'icons/app-192.png',
  'icons/app-512.png', 'icons/maskable-512.png', 'icons/touch.png'];

/** Hash UTF-8 text or binary `content`, returning a deterministic SHA-256 hex string. */
function hash(content) {
  return createHash('sha256').update(content).digest('hex');
}

/** Render the original vector mark inside a disposable Chrome instance.
 * Write opaque launcher PNGs under `root` and close the browser even on failure. */
export async function icons(root) {
  const svg = await readFile(join(root, 'mark.svg'));
  const browser = await chromium.launch({channel: 'chrome', headless: true});
  try {
    const page = await browser.newPage();
    await mkdir(join(root, 'icons'), {recursive: true});
    for (const [file, size, inset] of [
      ['app-192', 192, 0], ['app-512', 512, 0], ['maskable-512', 512, 32], ['touch', 180, 0],
    ]) {
      // Decode the original drawing in memory and leave extra room for a maskable launcher.
      const png = await page.evaluate(async ({url, size, inset}) => {
        const image = new Image();
        image.src = url;
        await image.decode();
        const canvas = document.createElement('canvas');
        canvas.width = canvas.height = size;
        const ctx = canvas.getContext('2d');
        ctx.fillStyle = '#5146be';
        ctx.fillRect(0, 0, size, size);
        ctx.drawImage(image, inset, inset, size - 2 * inset, size - 2 * inset);
        return canvas.toDataURL('image/png').split(',')[1];
      }, {url: 'data:image/svg+xml;base64,' + svg.toString('base64'), size, inset});
      await writeFile(join(root, 'icons', file + '.png'), Buffer.from(png, 'base64'));
    }
  } finally {
    await browser.close();
  }
}

/** Accept only known Flutter outputs and owned static resources at relative `path`.
 * Reject user data, absolute paths and unexpected files before uploading any Pages artifact. */
function approved(path) {
  if (!/^[\w.\-/]+$/.test(path) || path.split('/').some(part => part === '..')) return false;
  if (required.includes(path)) return true;
  if (['flutter.js', 'flutter_service_worker.js', 'mark.svg', 'version.json', 'build.json',
    '.last_build_id', 'assets/NOTICES', 'assets/NativeAssetsManifest.json'].includes(path)) return true;
  return /^(assets|canvaskit)\/.+\.(bin|json|otf|ttf|woff2|frag|png|js|mjs|wasm|symbols|map)$/.test(path);
}

/** Copy only owned public resources from `root` into a fresh `target`.
 * Reject links and existing destinations. Keep compiler metadata and maps out of Pages. */
export async function stageShell(root, target) {
  await mkdir(target);
  for (const entry of await readdir(root, {recursive: true, withFileTypes: true})) {
    if (entry.isDirectory()) continue;
    if (!entry.isFile()) throw Error('Unsupported web entry');
    const source = join(entry.parentPath, entry.name);
    const path = relative(root, source).split(sep).join('/');
    if (!approved(path) || path.startsWith('.') || /\.(map|symbols)$/.test(path)
      || path === 'flutter_service_worker.js' || path.startsWith('canvaskit/skwasm')) continue;
    const dest = join(target, path);
    await mkdir(join(dest, '..'), {recursive:true});
    await copyFile(source, dest);
  }
}

/** Inventory clean build output at `root` with public `version` and `api` versions.
 * Write the project-scoped worker and return its cache revision. Fail on missing local resources. */
export async function packageShell(root, version, api) {
  if (![version, api].every(value => /^\d+\.\d+\.\d+$/.test(value))) throw Error('Invalid version');
  const html = await readFile(join(root, 'index.html'), 'utf8');
  if (!html.includes('<base href="/LotsOfUs/">')) throw Error('Incorrect Pages base');
  await writeFile(join(root, 'build.json'), JSON.stringify({version, api}) + '\n');
  const files = [];
  for (const entry of await readdir(root, {recursive: true, withFileTypes: true})) {
    if (entry.isDirectory()) continue;
    const path = relative(root, join(entry.parentPath, entry.name)).split(sep).join('/');
    if (!entry.isFile() || (path !== 'sw.js' && !approved(path))) throw Error('Unexpected web output');
    if (['sw.js', '.last_build_id', 'flutter_service_worker.js'].includes(path)) continue;
    if (/\.(map|symbols)$/.test(path) || path.startsWith('canvaskit/skwasm')) continue;
    files.push(path);
  }
  for (const item of required) {
    if (!files.includes(item)) throw Error('Missing local asset ' + item);
  }
  const assets = [];
  for (const path of files.sort()) assets.push([path, hash(await readFile(join(root, path)))]);
  const code = await readFile(worker, 'utf8');
  const revision = hash(JSON.stringify(assets) + code);
  const header = 'const revision = ' + JSON.stringify(revision) +
    ';\nconst assets = ' + JSON.stringify(assets) + ';\n';
  await writeFile(join(root, 'sw.js'), header + code);
  return revision;
}

/** Assemble the release tree from the two validated version arguments. */
if (import.meta.main) {
  const output = fileURLToPath(new URL('../client/build/web/', import.meta.url));
  await icons(output);
  const target = fileURLToPath(new URL('../client/build/pages/', import.meta.url));
  await stageShell(output, target);
  const revision = await packageShell(target, process.argv[2], process.argv[3]);
  console.log('Offline cache revision ' + revision);
}
