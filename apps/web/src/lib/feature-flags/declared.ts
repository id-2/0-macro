import declared from '../../../../../feature-flags.json';

/**
 * A key declared in the repository's `feature-flags.json`, which lists every
 * PostHog flag. Every flag read takes one (`defineFlag`,
 * `FeatureFlagSource.read`), so reading any other string is a type error, not
 * a runtime check. The type alone bundles nothing.
 */
export type FlagKey = keyof typeof declared;

/**
 * A key a flag reads: a declared one, or the `<key>-v2` of a product
 * capability (`remoteReadKey`), which the file does not list.
 */
export type ReadKey = FlagKey | `${FlagKey}-v2`;

type Declaration = { description: string; local: boolean; dev?: boolean };

/**
 * The value a deployed development-mode build reads for `key` instead of
 * asking PostHog (the file's `dev`), or `undefined` when the flag has none, as
 * a `-v2` key never does.
 *
 * Only development-mode builds call this, so a production bundle has none of
 * the file. In app builds the `featureFlagDevValues` Vite plugin
 * (`vite.base.ts`) trims the file to the `dev` values (no descriptions or
 * local values), so a development bundle carries `{key: {dev}}` for the flags
 * that declare one.
 */
export function declaredDevValue(key: ReadKey): boolean | undefined {
  const declarations: Record<string, Declaration> = declared;
  return Object.hasOwn(declarations, key) ? declarations[key].dev : undefined;
}
