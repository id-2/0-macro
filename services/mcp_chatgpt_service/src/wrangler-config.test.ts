import { fileURLToPath } from 'node:url';
import { describe, expect, test } from 'vitest';
import { unstable_readConfig as readConfig } from 'wrangler';
import { parseConfig } from './config';

const WRANGLER = fileURLToPath(new URL('../wrangler.jsonc', import.meta.url));

/** An env's vars with the secrets a deploy checks for (scripts/check-deploy-secrets.mjs). */
function deployed(env: string) {
  const vars = readConfig({ config: WRANGLER, env }).vars as Record<string, string>;
  return parseConfig({
    ...vars,
    PERSON_TOKEN_KEY: btoa('k'.repeat(32)),
    ...(vars.EFFECT_POLICY_MODE === 'enforce'
      ? {
          EFFECT_POLICY_PROFILES: JSON.stringify([
            { bearerHash: btoa('h'.repeat(32)), operations: [] },
          ]),
        }
      : {}),
  });
}

describe('wrangler.jsonc', () => {
  test.each(['local', 'dev', 'prod'])('the %s vars parse for that env', (env) => {
    expect(deployed(env).ROX_ENV).toBe(env);
  });

  // Prod moves to enforce only with a recorded shadow report that meets the
  // gate in scripts/shadow-report.ts (docs/architecture/mcp-surfaces.md).
  test('prod is not in enforce mode', () => {
    expect(deployed('prod').EFFECT_POLICY_MODE).not.toBe('enforce');
  });
});
