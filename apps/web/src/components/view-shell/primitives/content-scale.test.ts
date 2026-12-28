import { describe, expect, it } from 'vitest';
import { DEFAULT_CONTENT_SCALE, parseContentScale } from './content-scale';

describe('parseContentScale', () => {
  it('restores an offered size', () => {
    expect(parseContentScale('85')).toBe(85);
  });

  it.each([null, '', 'large', '70', '1e9'])('ignores %s', (saved) => {
    expect(parseContentScale(saved)).toBeUndefined();
  });

  it('starts two steps under the standard size', () => {
    expect(DEFAULT_CONTENT_SCALE).toBe(90);
  });
});
