import { type Accessor, createMemo } from 'solid-js';
import type { Loadable } from '../context/extensions-context';
import type { ExtensionProfile, ProfileList } from '../core/types';

export type ProfileSelection = {
  profiles: Accessor<ExtensionProfile[]>;
  /** The profile this surface manages: the URL's, else the one sessions use. */
  selected: Accessor<ExtensionProfile | undefined>;
  /** The profile the person's sessions use now. */
  inUse: Accessor<ExtensionProfile | undefined>;
  select(profileId: string): void;
  loading: Accessor<boolean>;
};

/**
 * The managed profile lives in the URL (`?extensions.profile=`), so Back,
 * reload and a shared link keep it. An unknown id in the URL falls back to
 * the profile the person's sessions use.
 */
export function createProfileSelection(
  profiles: Loadable<ProfileList>,
  urlProfile: Accessor<string | undefined>,
  writeUrlProfile: (profileId: string) => void
): ProfileSelection {
  const selected = createMemo(() => {
    const list = profiles.data();
    if (!list) return undefined;
    const wanted = urlProfile();
    return (
      list.profiles.find((p) => p.id === wanted) ??
      list.profiles.find((p) => p.id === list.selectedId) ??
      list.profiles[0]
    );
  });
  return {
    profiles: () => profiles.data()?.profiles ?? [],
    selected,
    inUse: () => {
      const list = profiles.data();
      return list?.profiles.find((p) => p.id === list.selectedId);
    },
    select: writeUrlProfile,
    loading: profiles.loading,
  };
}
