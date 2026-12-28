import type { ThemeV3 } from '../types/themeTypes';
import { decepticonTheme } from './decepticon';
import { emberTheme } from './ember';
import { floraTheme } from './flora';
import { lapisTheme } from './lapis';
import { moonTheme } from './moon';
import { paperTheme } from './paper';
import { rainTheme } from './rain';
import { macroDarkTheme } from './rox-dark';
import { macroGruvboxTheme } from './rox-gruvbox';
import { macroLightTheme } from './rox-light';
import { roxSkyTheme } from './rox-sky';
import { satsumaTheme } from './satsuma';
import { spiritTheme } from './spirit';
import { voidTheme } from './void';

export type { RoxThemeCollectionMeta } from './rox-collections';
export { ROX_EXTENDED_THEMES, ROX_THEME_COLLECTIONS } from './rox-collections';

// Ordered for the theme picker: dark themes first (led by Rox Dark), then
// light themes (led by Rox Sky).
export const DEFAULT_THEMES = [
  macroDarkTheme,
  macroGruvboxTheme,
  voidTheme,
  emberTheme,
  spiritTheme,
  moonTheme,
  rainTheme,
  roxSkyTheme,
  macroLightTheme,
  satsumaTheme,
  lapisTheme,
  floraTheme,
  paperTheme,
  decepticonTheme,
] satisfies ThemeV3[];
