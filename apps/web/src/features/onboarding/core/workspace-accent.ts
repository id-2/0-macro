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

/** Leaves room for the accent's own tint behind selected rows. */
const ACCENT_CONTRAST = 5;

/**
 * The swatches are fills and too pale for the links and labels the accent also
 * colors on a light page. Keeps the hue and darkens it only as far as needed.
 */
export function readableAccent(color: string, page: string): string {
  const accent = getOklch(color);
  const contrast = () =>
    new Color(formatOklch(accent)).to('srgb').contrast(page, 'WCAG21');
  while (accent.l > 0 && contrast() < ACCENT_CONTRAST) accent.l -= 0.01;
  return formatOklch(accent);
}
