import Color from 'colorjs.io';
import { describe, expect, it } from 'vitest';
import { roxSkyTheme } from './rox-sky';

const tokens = roxSkyTheme.colorTokens;
const TEXT = [
  'content-0',
  'content-1',
  'content-2',
  'content-3',
  'content-4',
  'accent',
] as const;
const HUES = [
  'red',
  'orange',
  'amber',
  'yellow',
  'lime',
  'green',
  'teal',
  'cyan',
  'blue',
  'violet',
  'purple',
  'pink',
] as const;

const srgb = (color: string) =>
  new Color(color).toGamut({ space: 'srgb' }).to('srgb');

/** `color` at `alpha` over an opaque background, as a tinted row paints it. */
function tinted(color: string, alpha: number, background: string): Color {
  const under = srgb(background).coords;
  const [r, g, b] = srgb(color).coords.map(
    (channel, index) => channel * alpha + under[index] * (1 - alpha)
  );
  return new Color('srgb', [r, g, b]);
}

// The resting surfaces and the darkest states on them: a pressed row and a
// highlighted selected row (12% accent in index.css).
const backgrounds: [string, Color][] = [
  ['page', srgb(tokens['surface-0'])],
  ['panel', srgb(tokens['surface-1'])],
  ['card', srgb(tokens['surface-2'])],
  ['pressed row', tinted(tokens['content-0'], 0.06, tokens['surface-0'])],
  ['selected row', tinted(tokens.accent, 0.12, tokens['surface-0'])],
];

describe.each(backgrounds)('Rox Sky on the %s', (_, background) => {
  it.each(TEXT)('keeps %s readable as text', (token) => {
    expect(
      srgb(tokens[token]).contrast(background, 'WCAG21')
    ).toBeGreaterThanOrEqual(4.5);
  });
  it.each(HUES)('keeps %s visible as an icon', (token) => {
    expect(
      srgb(tokens[token]).contrast(background, 'WCAG21')
    ).toBeGreaterThanOrEqual(3);
  });
});

// The darkest places on the backdrop: its top, and a banner tinted 8% there.
const backdrop: [string, Color][] = [
  ['backdrop', srgb(tokens['backdrop-top'])],
  ['banner on it', tinted(tokens.accent, 0.08, tokens['backdrop-top'])],
];

describe.each(backdrop)('Rox Sky on the %s', (_, background) => {
  it.each(['content-0', 'content-1'] as const)('keeps %s readable', (token) => {
    expect(
      srgb(tokens[token]).contrast(background, 'WCAG21')
    ).toBeGreaterThanOrEqual(4.5);
  });
});

it('keeps small secondary text readable on the backdrop', () => {
  expect(
    srgb(tokens['content-2']).contrast(srgb(tokens['backdrop-top']), 'WCAG21')
  ).toBeGreaterThanOrEqual(4.5);
});

it('keeps the primary button label readable', () => {
  expect(
    srgb(tokens['button-primary']).contrast(srgb('white'), 'WCAG21')
  ).toBeGreaterThanOrEqual(4.5);
});
