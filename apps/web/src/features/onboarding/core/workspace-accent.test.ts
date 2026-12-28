import { getOklch } from '@theme/utils/colorUtil';
import Color from 'colorjs.io';
import { expect, it } from 'vitest';
import { readableAccent, WORKSPACE_ACCENTS } from './workspace-accent';

const PAGE = '#eaf5fe';

it.each(WORKSPACE_ACCENTS)(
  'makes $name readable on a selected row of a light page and keeps its hue',
  ({ color }) => {
    const accent = readableAccent(color, PAGE);
    const ink = new Color(accent).toGamut({ space: 'srgb' }).to('srgb');
    const under = new Color(PAGE).to('srgb').coords;
    const [r, g, b] = ink.coords.map(
      (channel, index) => channel * 0.12 + under[index] * 0.88
    );
    const row = new Color('srgb', [r, g, b]);
    expect(ink.contrast(row, 'WCAG21')).toBeGreaterThanOrEqual(4.5);
    expect(getOklch(accent).h).toBeCloseTo(getOklch(color).h);
  }
);

it('leaves an accent that is already readable as it is', () => {
  const accent = readableAccent('#0a3d62', PAGE);
  expect(getOklch(accent).l).toBeCloseTo(getOklch('#0a3d62').l);
});
