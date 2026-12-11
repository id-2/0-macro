import { afterEach, expect, test } from 'bun:test';
import { Macro } from '../src/macro';

const originalMacroEnv = process.env.ROX_ENV;

afterEach(() => {
  if (originalMacroEnv === undefined) {
    delete process.env.ROX_ENV;
  } else {
    process.env.ROX_ENV = originalMacroEnv;
  }
});

test('uses production services when no environment is configured', () => {
  delete process.env.ROX_ENV;

  const macro = new Macro({ token: 'test-token' });

  expect(macro._client.hosts.storage).toBe('https://gateway.macro.com/dss');
  expect(macro.webAppUrl).toBe('https://macro.com');
});
