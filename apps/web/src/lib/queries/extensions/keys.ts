import { createQueryKeys } from '@lukemorales/query-key-factory';
import type { CatalogQuery } from './types';

/**
 * Every read is keyed by the profile it describes, so switching the profile
 * in the URL never shows another profile's state. The effective set is keyed
 * by the signed-in user; its identity (team, selected profile) comes from the
 * answer.
 */
export const extensionKeys = createQueryKeys('extensions', {
  profiles: null,
  catalog: (profileId: string, request: CatalogQuery) => [profileId, request],
  details: (profileId: string, packageId: string) => [profileId, packageId],
  effective: (userId: string) => [userId],
  testBundle: (packageId: string, version: string) => [packageId, version],
});
