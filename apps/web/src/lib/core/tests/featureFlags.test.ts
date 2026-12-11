import { describe, expect, it } from 'vitest';

import {
  defineFlag,
  remoteReadKey,
  resolveFeatureFlag,
} from '../constant/featureFlags';

describe('defineFlag', () => {
  it('turns a product capability on by default', () => {
    expect(defineFlag({ env: 'TEST_PRODUCT_FLAG' })).toEqual({ enabled: true });
    expect(
      defineFlag({ key: 'test-product-flag', env: 'TEST_PRODUCT_FLAG' })
    ).toEqual({
      key: 'test-product-flag-v2',
      legacyKey: 'test-product-flag',
      override: undefined,
      fallback: true,
    });
  });

  // Flag semantics v2: the old key may hold a partial rollout that answers
  // false, so a product capability reads `<key>-v2`, which no project defines.
  it('reads <key>-v2 for a product capability and the key itself for a switch', () => {
    expect(remoteReadKey({ key: 'enable-gantt' })).toBe('enable-gantt-v2');
    expect(remoteReadKey({ key: 'enable-vault-v1' })).toBe(
      'enable-vault-v1-v2'
    );
    expect(remoteReadKey({ key: 'sync-via-gateway', kind: 'transport' })).toBe(
      'sync-via-gateway'
    );
  });

  it('keeps a switch off by default', () => {
    expect(defineFlag({ env: 'TEST_SWITCH', kind: 'variant' })).toEqual({
      enabled: false,
    });
    expect(
      defineFlag({ key: 'test-switch', env: 'TEST_SWITCH', kind: 'stop' })
    ).toEqual({
      key: 'test-switch',
      override: undefined,
      fallback: false,
    });
  });

  it('lets default turn a switch on', () => {
    expect(
      defineFlag({ env: 'TEST_SWITCH', default: true, kind: 'diagnostic' })
    ).toEqual({ enabled: true });
    expect(
      defineFlag({ key: 'test-switch', default: true, kind: 'transport' })
    ).toEqual({ key: 'test-switch', override: true, fallback: false });
  });

  it('lets the env override turn a product capability off', () => {
    import.meta.env.VITE_TEST_PRODUCT_FLAG_OFF = 'false';

    expect(defineFlag({ env: 'TEST_PRODUCT_FLAG_OFF' })).toEqual({
      enabled: false,
    });
    expect(
      defineFlag({ key: 'test-product-flag', env: 'TEST_PRODUCT_FLAG_OFF' })
    ).toEqual({
      key: 'test-product-flag-v2',
      legacyKey: 'test-product-flag',
      override: false,
      fallback: true,
    });

    delete import.meta.env.VITE_TEST_PRODUCT_FLAG_OFF;
  });

  it('lets the env override turn a switch on', () => {
    import.meta.env.VITE_TEST_SWITCH_ON = 'true';

    expect(
      defineFlag({ env: 'TEST_SWITCH_ON', default: false, kind: 'blocked' })
    ).toEqual({ enabled: true });

    delete import.meta.env.VITE_TEST_SWITCH_ON;
  });
});

describe('resolveFeatureFlag', () => {
  it('returns the default when no env override is present', () => {
    expect(resolveFeatureFlag('TEST_FLAG_WITHOUT_OVERRIDE', true)).toBe(true);
    expect(resolveFeatureFlag('TEST_FLAG_WITHOUT_OVERRIDE', false)).toBe(false);
  });

  it('enables a flag when the env override is true', () => {
    import.meta.env.VITE_TEST_FLAG_TRUE = 'true';

    expect(resolveFeatureFlag('TEST_FLAG_TRUE', false)).toBe(true);

    delete import.meta.env.VITE_TEST_FLAG_TRUE;
  });

  it('disables a flag when the env override is false', () => {
    import.meta.env.VITE_TEST_FLAG_FALSE = 'false';

    expect(resolveFeatureFlag('TEST_FLAG_FALSE', true)).toBe(false);

    delete import.meta.env.VITE_TEST_FLAG_FALSE;
  });

  it('ignores invalid env values', () => {
    import.meta.env.VITE_TEST_FLAG_INVALID = '1';

    expect(resolveFeatureFlag('TEST_FLAG_INVALID', true)).toBe(true);
    expect(resolveFeatureFlag('TEST_FLAG_INVALID', false)).toBe(false);

    delete import.meta.env.VITE_TEST_FLAG_INVALID;
  });
});
