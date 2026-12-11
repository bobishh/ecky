import { expect, test } from '@playwright/test';

const releasesApi = 'https://api.github.com/repos/bobishh/ecky/releases?per_page=30';
const releasesPage = 'https://github.com/bobishh/ecky/releases';

test('Given a new release is still building When a visitor opens Download Then the previous Mac DMG remains available', async ({ page }) => {
  await page.route(releasesApi, (route) => route.fulfill({ json: [
    { tag_name: 'v0.4.0', draft: false, prerelease: false, assets: [] },
    { tag_name: 'v0.3.0-beta.1', draft: false, prerelease: true, assets: [
      { name: 'Ecky-CAD-v0.3.0-beta.1-darwin-arm64.dmg', state: 'uploaded', size: 10485760 },
    ] },
    { tag_name: 'v0.2.0', draft: false, prerelease: false, assets: [
      { name: 'Ecky-CAD-v0.2.0-darwin-arm64.dmg', state: 'uploaded', size: 10485760 },
    ] },
  ] }));

  await page.goto('/');
  await page.getByRole('link', { name: 'Download for Mac' }).click();
  await expect(page).toHaveURL(/\/download\/$/);
  await expect(page.getByRole('heading', { name: 'Ecky CAD for macOS' })).toBeVisible();
  await expect(page.getByRole('link', { name: 'Download DMG' })).toHaveAttribute('href', `${releasesPage}/download/v0.2.0/Ecky-CAD-v0.2.0-darwin-arm64.dmg`);
  await expect(page.getByText('v0.2.0 · 10.0 MiB')).toBeVisible();
  await expect(page.getByRole('link', { name: 'Release notes' })).toHaveAttribute('href', `${releasesPage}/tag/v0.2.0`);
});

test('Given no Mac build is published When a visitor opens Download Then the page offers the release archive and source', async ({ page }) => {
  await page.setViewportSize({ width: 390, height: 844 });
  await page.route(releasesApi, (route) => route.fulfill({ json: [] }));

  await page.goto('/download/');
  await expect(page.getByRole('status')).toHaveText('The Mac installer has not been published yet.');
  await expect(page.getByRole('link', { name: 'Download DMG' })).toHaveCount(0);
  await expect(page.getByRole('link', { name: 'All releases' })).toHaveAttribute('href', releasesPage);
  await expect(page.getByRole('link', { name: 'Build from source' })).toBeVisible();
  expect(await page.evaluate(() => document.documentElement.scrollWidth)).toBe(390);
});

test('Given GitHub is unavailable When a visitor opens Download Then the page keeps the release archive link usable', async ({ page }) => {
  await page.route(releasesApi, (route) => route.fulfill({ status: 503 }));

  await page.goto('/download/');
  await expect(page.getByRole('status')).toHaveText('Release information is unavailable. Check GitHub for the Mac installer.');
  await expect(page.getByRole('link', { name: 'All releases' })).toBeVisible();
});
