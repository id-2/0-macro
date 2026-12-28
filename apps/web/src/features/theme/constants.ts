import { DEFAULT_THEMES, ROX_EXTENDED_THEMES } from './themes';

type DefaultTheme = (typeof DEFAULT_THEMES)[number]['id'];

/** What a browser with no theme settings starts with. */
export const DEFAULT_LIGHT_THEME: DefaultTheme = 'Macro Light';
/** For browsers whose theme settings are older than the stored starting theme,
 *  and for the website's sign-in dialog. */
export const NEUTRAL_LIGHT_THEME: DefaultTheme = 'Macro Light';
export const DEFAULT_DARK_THEME: DefaultTheme = 'Macro Dark';

export { DEFAULT_THEMES, ROX_EXTENDED_THEMES };
