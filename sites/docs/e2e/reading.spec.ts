import { expect, test } from '@playwright/test';

const CHAPTER_SLUGS = [
  '01-first-part',
  '02-sketches-and-shells',
  '03-revolve-sweep-loft',
  '04-components-and-ports',
  '05-mechanisms-and-fit',
  '06-print-in-place',
  '07-procedural-surfaces',
  '08-verification-and-production',
];

test('Given a new reader When following chapter one Then studio render, SVG diagram, and complete source load cleanly', async ({ page, request }, info) => {
  await page.goto('/docs/chapters/');
  await expect(page.locator('nav[aria-label="Book chapters"]')).toBeVisible();
  await page.locator('nav[aria-label="Chapters"]').getByRole('link', { name: /Chapter 01/ }).click();
  const example = page.getByRole('link', { name: 'Download Weighted Desk Cable Comb' });
  await expect(example).toBeVisible();
  const source = await request.get((await example.getAttribute('href'))!);
  expect(source.ok()).toBe(true);
  expect(await source.text()).toContain('(tag single-connected-body)');
  await expect(page.locator('.docs-main pre').last()).toContainText('(model');
  await expect(page.locator('.docs-main pre code .ek-kw').first()).toBeVisible();
  await expect(page.locator('.docs-main .docs-callout').first()).toBeVisible();

  const imgs = page.locator('.docs-main figure img');
  await expect(imgs).toHaveCount(2);
  for (const img of await imgs.all()) {
    await expect(img).toBeVisible();
    expect(await img.evaluate((el: HTMLImageElement) => el.complete && el.naturalWidth > 0)).toBe(true);
  }
  await expect(page.locator('.docs-main')).not.toContainText('{#');
  await expect(page.getByRole('navigation', { name: 'On this page' })).toBeVisible();
  await page.screenshot({ path: info.outputPath('chapter-desktop.png'), fullPage: true });
  await page.setViewportSize({ width: 390, height: 844 });
  await page.screenshot({ path: info.outputPath('chapter-mobile.png'), fullPage: true });
  expect(await page.evaluate(() => document.documentElement.scrollWidth <= innerWidth)).toBe(true);
});

test('Given the reference When reading box Then coordinates and a highlighted example are explained', async ({ page }) => {
  await page.goto('/docs/primitive-solids-and-sketches/#box');
  await expect(page.locator('.docs-main')).toContainText('Centered on X and Y');
  await expect(page.locator('.docs-main pre').first()).toContainText('(model');
});

test('Given mobile contents When dismissed with Escape Then reading resumes on the same section', async ({ page }) => {
  await page.setViewportSize({ width: 390, height: 844 });
  await page.goto('/docs/primitive-solids-and-sketches/#box');
  await page.getByRole('button', { name: '☰ Contents', exact: true }).click();
  await expect(page.locator('#docs-toc')).toBeVisible();
  await page.keyboard.press('Escape');
  await expect(page.locator('#docs-toc')).toBeHidden();
  await expect(page.getByRole('heading', { name: 'box', exact: true })).toBeVisible();
});

test('Given the Parametric Craft book When the EPUB 3 is downloaded Then it contains per-chapter XHTML spine files and embedded assets', async ({ request }, info) => {
  const { writeFileSync } = await import('node:fs');
  const { execFileSync } = await import('node:child_process');
  const response = await request.get('/docs/ecky-ir-field-guide.epub');
  expect(response.ok()).toBe(true);
  const file = info.outputPath('guide.epub');
  writeFileSync(file, await response.body());
  const entries = execFileSync('unzip', ['-Z1', file], { encoding: 'utf8' });
  expect(entries).toContain('OEBPS/cover.xhtml');
  expect(entries).toContain('OEBPS/nav.xhtml');
  expect(entries).toContain('OEBPS/sec-01-chapter-1-solids-axes-and-overlap.xhtml');
  expect(entries).toContain('OEBPS/sec-08-chapter-8-verification-analysis-and-production-export.xhtml');
  expect(entries).toContain('OEBPS/assets/craft/01-cable-comb.png');
  expect(entries).toContain('OEBPS/assets/diagrams/axes-and-alignment.svg');
  const ch1 = execFileSync('unzip', ['-p', file, 'OEBPS/sec-01-chapter-1-solids-axes-and-overlap.xhtml'], { encoding: 'utf8' });
  expect(ch1).toContain('Weighted Desk Cable Comb');
  expect(ch1).toContain('https://ecky-cad.com/docs/examples/');
});

test('Given a missing model When requesting its download Then server returns a real 404', async ({ request }) => {
  const response = await request.get('/docs/examples/missing-model.ecky');
  expect(response.status()).toBe(404);
  expect(await response.text()).not.toContain('<html');
});

test('Given all eight chapters When following their assets Then every PNG, SVG, and .ecky download loads cleanly', async ({ page, request }) => {
  await page.goto('/docs/chapters/');
  const urls = await page.locator('nav[aria-label="Chapters"] a').evaluateAll((nodes) =>
    nodes.map((n) => n.getAttribute('href')!),
  );
  expect(urls.length).toBe(8);
  for (const url of urls) {
    await page.goto(url);
    const images = page.locator('.docs-main figure img');
    expect(await images.count()).toBeGreaterThan(0);
    for (const image of await images.all()) {
      const src = (await image.getAttribute('src'))!;
      const response = await request.get(src);
      expect(response.ok(), src).toBe(true);
      const ctype = response.headers()['content-type'] ?? '';
      expect(ctype.includes('image/png') || ctype.includes('image/svg+xml'), `${src} -> ${ctype}`).toBe(true);
    }
    for (const link of await page.locator('.docs-main a[href$=".ecky"]').all()) {
      const response = await request.get((await link.getAttribute('href'))!);
      expect(response.ok()).toBe(true);
      expect(await response.text()).toContain('(model');
    }
  }
});

for (const slug of CHAPTER_SLUGS) {
  test(`Given ${slug} contents When following links Then each reaches its own heading`, async ({ page }) => {
    await page.goto(`/docs/chapters/${slug}/`);
    const contents = page.getByRole('navigation', { name: 'On this page' });
    const hrefs = await contents.locator('a').evaluateAll((nodes) =>
      nodes.map((node) => node.getAttribute('href')!),
    );
    expect(new Set(hrefs).size).toBe(hrefs.length);
    for (const href of hrefs) {
      await contents.locator(`a[href="${href}"]`).click();
      await expect(page.locator(href)).toHaveCount(1);
      expect(new URL(page.url()).hash).toBe(href);
      await expect
        .poll(
          () =>
            page.locator(href).evaluate((node) => {
              const top = node.getBoundingClientRect().top;
              const atEnd = scrollY + innerHeight >= document.documentElement.scrollHeight - 2;
              return top >= 60 && (top < 240 || (atEnd && top < innerHeight));
            }),
          { message: `Heading should scroll into reading position: ${slug}${href}` },
        )
        .toBe(true);
    }
  });
}

test('Given operation index When opening different functions Then each opens its own signature', async ({ page }) => {
  for (const [name, route] of [
    ['box', 'primitive-solids-and-sketches'],
    ['translate', 'booleans-and-transforms'],
    ['place-component', 'components-and-ports'],
  ]) {
    await page.goto('/docs/');
    await page.locator(`.docs-main a[href="/docs/${route}/#${name}"]`).first().click();
    await expect(page).toHaveURL(new RegExp(`/docs/${route}/#${name}$`));
    await expect(page.locator(`h3#${name}`)).toBeVisible();
  }
});
