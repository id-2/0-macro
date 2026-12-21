import { readFileSync } from 'node:fs';
import { dirname, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';
import { describe, expect, it } from 'vitest';
import { isProductionMetaHost } from './metaHost';

const siteRoot = resolve(dirname(fileURLToPath(import.meta.url)), '../../..');

describe('production Meta pixel host', () => {
  it('allows only the production Rox site', () => {
    expect(isProductionMetaHost('rox.one')).toBe(true);
    expect(isProductionMetaHost('www.rox.one')).toBe(true);
    for (const host of [
      'dev.rox.one',
      'staging.rox.one',
      'macro.com',
      'www.macro.com',
      'localhost',
      '127.0.0.1',
    ]) {
      expect(isProductionMetaHost(host)).toBe(false);
    }
  });

  it('does not embed third-party ad pixels directly in marketing HTML shells', () => {
    for (const file of ['index.html', 'start.html']) {
      const html = readFileSync(resolve(siteRoot, file), 'utf8');
      expect(html).not.toContain('connect.facebook.net/en_US/fbevents.js');
    }
  });
});
