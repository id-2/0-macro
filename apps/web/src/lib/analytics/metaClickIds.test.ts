import { afterEach, describe, expect, it } from 'vitest';
import {
  appendMetaClickIds,
  metaClickHeaders,
  metaClickIds,
  rememberMetaClick,
} from './metaClickIds';
import { isProductionMetaHost } from './metaHost';

afterEach(() => {
  document.cookie = '_fbp=; expires=Thu, 01 Jan 1970 00:00:00 GMT; path=/';
  document.cookie = '_fbc=; expires=Thu, 01 Jan 1970 00:00:00 GMT; path=/';
});

describe('meta click ids', () => {
  it('reads production pixel cookies and ignores other hosts', () => {
    document.cookie = '_fbp=fb.1.2.3';
    document.cookie = '_fbc=fb.1.4.Ab';
    expect(metaClickIds('dev.rox.one')).toEqual({});

    expect(metaClickIds('rox.one')).toEqual({
      fbp: 'fb.1.2.3',
      fbc: 'fb.1.4.Ab',
    });

    const url = new URL('https://gateway.rox.one/auth/login/sso');
    appendMetaClickIds(url, 'rox.one');
    expect(url.searchParams.get('fbp')).toBe('fb.1.2.3');
    expect(url.searchParams.get('fbc')).toBe('fb.1.4.Ab');
    expect(metaClickHeaders('rox.one')).toEqual({
      'X-Macro-Fbp': 'fb.1.2.3',
      'X-Macro-Fbc': 'fb.1.4.Ab',
    });
  });

  it('drops click ids that are not safe to forward', () => {
    document.cookie = '_fbp=fb.1.2.3%3Cscript%3E';
    expect(metaClickIds('www.rox.one').fbp).toBeUndefined();
  });

  it('keeps the ad click from a landing url the pixel never saw', () => {
    rememberMetaClick('?fbclid=IwAR0abc_-1', 'dev.rox.one');
    expect(metaClickIds('rox.one').fbc).toBeUndefined();

    rememberMetaClick('?fbclid=%3Cscript%3E', 'rox.one');
    expect(metaClickIds('rox.one').fbc).toBeUndefined();

    rememberMetaClick('?utm_source=meta&fbclid=IwAR0abc_-1', 'rox.one');
    const stored = metaClickIds('rox.one').fbc;
    expect(stored).toMatch(/^fb\.1\.\d+\.IwAR0abc_-1$/);

    document.cookie = '_fbc=fb.1.111.IwAR0abc_-1';
    rememberMetaClick('?fbclid=IwAR0abc_-1', 'rox.one');
    expect(metaClickIds('rox.one').fbc).toBe('fb.1.111.IwAR0abc_-1');

    rememberMetaClick('?fbclid=IwAR9new', 'rox.one');
    expect(metaClickIds('rox.one').fbc).toMatch(/^fb\.1\.\d+\.IwAR9new$/);
  });
});

describe('production Meta pixel host', () => {
  it('allows only the production site', () => {
    expect(isProductionMetaHost('rox.one')).toBe(true);
    expect(isProductionMetaHost('www.rox.one')).toBe(true);
    for (const host of [
      'dev.rox.one',
      'staging.rox.one',
      'branch-abc-preview.rox.one',
      'macro-dev.zeta.health',
      'localhost',
    ]) {
      expect(isProductionMetaHost(host)).toBe(false);
    }
  });
});
