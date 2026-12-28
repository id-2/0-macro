import { DEFAULT_THEMES, ROX_EXTENDED_THEMES } from './themes';

type DefaultTheme = (typeof DEFAULT_THEMES)[number]['id'];

export const DEFAULT_LIGHT_THEME: DefaultTheme = 'Rox Sky';
/** The light default before Rox Sky: still used by browsers that already have
 *  theme settings, and by the website's sign-in dialog. */
export const NEUTRAL_LIGHT_THEME: DefaultTheme = 'Macro Light';
export const DEFAULT_DARK_THEME: DefaultTheme = 'Macro Dark';

export { DEFAULT_THEMES, ROX_EXTENDED_THEMES };
