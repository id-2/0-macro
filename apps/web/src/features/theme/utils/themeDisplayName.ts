import { t } from '@app/lib/i18n';
import type { ThemeV3 } from '../types/themeTypes';

/**
 * Names of the built-in themes. Theme ids are stored in people's settings, so
 * they stay as they are; only the name on screen is translated. Someone's own
 * theme keeps the name they gave it.
 */
const BUILT_IN_NAMES: Record<string, () => string> = {
  dark: () => t('themeNames.roxDark'),
  light: () => t('themeNames.roxLight'),
  sky: () => t('themeNames.roxSky'),
  gruvbox: () => t('themeNames.gruvbox'),
  void: () => t('themeNames.void'),
  ember: () => t('themeNames.ember'),
  spirit: () => t('themeNames.spirit'),
  moon: () => t('themeNames.moon'),
  rain: () => t('themeNames.rain'),
  satsuma: () => t('themeNames.satsuma'),
  lapis: () => t('themeNames.lapis'),
  flora: () => t('themeNames.flora'),
  paper: () => t('themeNames.paper'),
  decepticon: () => t('themeNames.decepticon'),
};

const PALETTE_NAMES: Record<string, () => string> = {
  plum: () => t('themeNames.plum'),
  tangerine: () => t('themeNames.tangerine'),
  saffron: () => t('themeNames.saffron'),
  jade: () => t('themeNames.jade'),
  lagoon: () => t('themeNames.lagoon'),
  flamingo: () => t('themeNames.flamingo'),
  graphite: () => t('themeNames.graphite'),
  indigo: () => t('themeNames.indigo'),
  'contrast-blue-yellow': () => t('themeNames.contrastBlueYellow'),
  'contrast-blue-orange': () => t('themeNames.contrastBlueOrange'),
  'raspberry-velvet': () => t('themeNames.raspberryVelvet'),
  obsidian: () => t('themeNames.obsidian'),
  tropic: () => t('themeNames.tropic'),
  'mint-chocolate': () => t('themeNames.mintChocolate'),
  'berry-mix': () => t('themeNames.berryMix'),
  aurora: () => t('themeNames.aurora'),
  'pine-forest': () => t('themeNames.pineForest'),
  'coral-reef': () => t('themeNames.coralReef'),
  'sea-glass': () => t('themeNames.seaGlass'),
  lime: () => t('themeNames.lime'),
  'autumn-maple': () => t('themeNames.autumnMaple'),
  sunrise: () => t('themeNames.sunrise'),
  'cocoa-mint': () => t('themeNames.cocoaMint'),
  typography: () => t('themeNames.typography'),
  tweed: () => t('themeNames.tweed'),
  snow: () => t('themeNames.snow'),
  'deep-ocean': () => t('themeNames.deepOcean'),
  caramel: () => t('themeNames.caramel'),
};

type NamedTheme = Pick<ThemeV3, 'id' | 'name' | 'mode'>;

/** The palette of a theme from the paired collections: `rox-plum-dark` → `plum`. */
function paletteId(id: string): string | undefined {
  return /^rox-(.+)-(?:light|dark)$/.exec(id)?.[1];
}

/** The theme's name, for a list that already says whether it is light or dark. */
export function themeDisplayName(theme: NamedTheme): string {
  const palette = paletteId(theme.id);
  const paletteName = palette ? PALETTE_NAMES[palette] : undefined;
  if (paletteName) return paletteName();
  // 'Macro Dark', 'Macro-Gruvbox', 'Ember'
  const builtIn = theme.id.toLowerCase().replace(/^(?:rox|macro)[ -]/, '');
  return BUILT_IN_NAMES[builtIn]?.() ?? theme.name;
}

/** The name for a mixed list, where a palette's light and dark themes meet. */
export function themeFullName(theme: NamedTheme): string {
  const name = themeDisplayName(theme);
  if (!paletteId(theme.id)) return name;
  return theme.mode === 'light'
    ? t('themeNames.lightVariant', { name })
    : t('themeNames.darkVariant', { name });
}
