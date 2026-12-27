import { z } from 'zod';
import { ACCESS_LEVELS, EXTENSION_PLATFORMS } from './types';

/** `extensions/:tab?/:packageId?` */
export const EXTENSIONS_TABS = [
  'browse',
  'bots',
  'installed',
  'updates',
  'profiles',
  'guide',
] as const;
export type ExtensionsTab = (typeof EXTENSIONS_TABS)[number];

export const DETAIL_SECTIONS = [
  'overview',
  'permissions',
  'versions',
  'diagnostics',
] as const;
export type DetailSection = (typeof DETAIL_SECTIONS)[number];

/**
 * The surface's search namespace. `profile` keeps the chosen profile in the
 * URL, so a reload, Back, or a shared link shows the same profile.
 */
export const extensionsSearch = {
  namespace: 'extensions',
  schema: z.object({
    q: z.string().optional(),
    profile: z.string().optional(),
    section: z.enum(DETAIL_SECTIONS).optional(),
    category: z.string().optional(),
    compat: z.enum(['compatible', 'all']).optional(),
    platform: z.enum(EXTENSION_PLATFORMS).optional(),
    access: z.enum(ACCESS_LEVELS).optional(),
  }),
  defaults: {
    q: undefined,
    profile: undefined,
    section: undefined,
    category: undefined,
    compat: undefined,
    platform: undefined,
    access: undefined,
  },
};

export type ExtensionsSearch = z.infer<typeof extensionsSearch.schema>;

/** Path of a tab or of a package card opened from it. */
export function extensionsPath(tab: ExtensionsTab, packageId?: string): string {
  return packageId
    ? `/extensions/${tab}/${encodeURIComponent(packageId)}`
    : `/extensions/${tab}`;
}
