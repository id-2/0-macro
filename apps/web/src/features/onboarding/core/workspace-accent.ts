import { formatOklch, getOklch } from '@theme/utils/colorUtil';
import Color from 'colorjs.io';

export const WORKSPACE_ACCENTS = [
  { name: 'Pearl', color: '#e8e2db' },
  { name: 'Lilac', color: '#b8a1ed' },
  { name: 'Coral', color: '#f77d67' },
  { name: 'Amber', color: '#f4c65c' },
  { name: 'Mint', color: '#65d8ac' },
  { name: 'Sky', color: '#7abde5' },
] as const;

export type WorkspaceAccent = (typeof WORKSPACE_ACCENTS)[number];

const DEFAULT_WORKSPACE_ACCENT: WorkspaceAccent = WORKSPACE_ACCENTS[5];

export const workspaceAccentNamed = (name: string): WorkspaceAccent =>
  WORKSPACE_ACCENTS.find((accent) => accent.name === name) ??
  DEFAULT_WORKSPACE_ACCENT;

/** The strongest accent tint behind text: a highlighted selected row. */
const SELECTED_TINT = 0.12;
const TEXT_CONTRAST = 4.5;

/**
 * The swatches are fills and too pale for the links and labels the accent also
 * colors on a light page. Keeps the hue and darkens it only as far as needed to
 * read on the page and on a row tinted with the accent itself.
 */
export function readableAccent(color: string, page: string): string {
  const accent = getOklch(color);
  const under = new Color(page).to('srgb').coords;
  const isReadable = () => {
    const ink = new Color(formatOklch(accent))
      .toGamut({ space: 'srgb' })
      .to('srgb');
    const [r, g, b] = ink.coords.map(
      (channel, index) =>
        channel * SELECTED_TINT + under[index] * (1 - SELECTED_TINT)
    );
    const row = new Color('srgb', [r, g, b]);
    return ink.contrast(row, 'WCAG21') >= TEXT_CONTRAST;
  };
  while (accent.l > 0 && !isReadable()) accent.l -= 0.01;
  return formatOklch(accent);
}
