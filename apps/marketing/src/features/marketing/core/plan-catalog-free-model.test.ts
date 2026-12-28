import { readFileSync } from 'node:fs';
import path from 'node:path';
import { describe, expect, it } from 'vitest';
import { catalogRow, PLAN_CATALOG } from './plan-catalog';

// Read, not imported: the website must not import from another package.
const cognition = JSON.parse(
  readFileSync(
    path.resolve(
      import.meta.dirname,
      '../../../../../../packages/sdk/specs/cognition.json'
    ),
    'utf8'
  )
);

/** Public names of the ids the backend may publish as its free model. */
const PUBLIC_NAMES: Record<string, string> = {
  'rox/rox-r1-max': 'Rox R1 Max',
};

describe('the Free plan model', () => {
  it('is the model the backend publishes as its free tier', () => {
    const published = cognition.components.schemas.FreeTierModel.enum;
    expect(published).toHaveLength(1);
    expect(catalogRow(PLAN_CATALOG, 'models').values.free).toBe(
      PUBLIC_NAMES[published[0]]
    );
  });
});
