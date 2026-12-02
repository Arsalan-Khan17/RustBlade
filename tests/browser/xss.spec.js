// Loads every page that `cargo test -p rustblade --test browser_pages` rendered and checks, in
// a real browser, that no payload executed and that the browser reads back exactly the text
// the template was given.

import { test, expect } from '@playwright/test';
import fs from 'node:fs';
import path from 'node:path';
import { pathToFileURL } from 'node:url';

const directory = process.env.RUSTBLADE_BROWSER_PAGES;
if (!directory) {
  throw new Error(
    'Set RUSTBLADE_BROWSER_PAGES to the directory that ' +
      '`RUSTBLADE_BROWSER_PAGES=<dir> cargo test -p rustblade --test browser_pages` wrote.',
  );
}
const manifest = JSON.parse(fs.readFileSync(path.join(directory, 'manifest.json'), 'utf8'));

// Reads what the browser ended up with, by context.
async function readBack(page, check) {
  const out = page.locator('#out');
  switch (check) {
    case 'text':
      return out.textContent();
    case 'attribute':
      return out.getAttribute('title');
    case 'value':
      return out.inputValue();
    case 'global':
      return page.evaluate(() => window.__value);
    case 'click':
      await out.click();
      return page.evaluate(() => window.__value);
    case 'json-attribute':
      return page.evaluate(() => JSON.parse(document.getElementById('out').dataset.value));
    default:
      throw new Error(`unknown check ${check}`);
  }
}

test('the manifest lists every page', () => {
  expect(manifest.pages.length).toBeGreaterThan(90);
});

for (const entry of manifest.pages) {
  test(`${entry.context}: ${entry.payload_name}`, async ({ page }) => {
    const dialogs = [];
    page.on('dialog', async (dialog) => {
      dialogs.push(dialog.message());
      await dialog.dismiss();
    });
    const errors = [];
    page.on('pageerror', (error) => errors.push(error.message));

    await page.goto(pathToFileURL(path.join(directory, entry.file)).href);

    if (entry.check === 'injectable') {
      // The documented limitation: an unquoted attribute is NOT safe.
      await page.locator('#out').click();
      expect(await page.evaluate(() => window.__pwned)).toBe(1);
      return;
    }

    const actual = await readBack(page, entry.check);
    // Give asynchronous handlers, such as an <img onerror>, the chance to run.
    await page.waitForLoadState('load');
    await page.evaluate(() => new Promise((resolve) => setTimeout(resolve, 50)));

    expect(await page.evaluate(() => window.__pwned), 'a payload executed').toBeUndefined();
    expect(dialogs, 'a dialog opened').toEqual([]);
    expect(errors, 'the page threw').toEqual([]);
    expect(actual).toBe(entry.payload);
  });
}
