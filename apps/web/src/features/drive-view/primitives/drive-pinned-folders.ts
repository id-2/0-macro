import { fireAndForget } from '@core/util/fireAndForget';
import type { Favorite } from '@service-storage/generated/schemas/favorite';
import { type Accessor, createEffect, createMemo, on } from 'solid-js';
import type { DriveFolder } from '../core/types';

/** Folder ids this browser pinned before pins moved to the account. */
export const DRIVE_PINNED_FOLDERS_STORAGE_KEY = 'macro:drive:pinned-folders:v1';

export type DrivePinnedFolders = {
  ids: Accessor<readonly string[]>;
  isPinned: (folderId: string) => boolean;
  toggle: (folderId: string) => Promise<void>;
};

type PinWrite = { kind: string };

/**
 * Pinned folders are the account's favorites, the same set as Drive's Pinned
 * tab and the home widget. Folders pinned earlier in this browser move there
 * once: each leaves the browser's list only when its favorite is saved, and
 * shows as pinned until then.
 */
export function createDrivePinnedFolders(deps: {
  folders: Accessor<readonly DriveFolder[]>;
  favorites: Accessor<readonly Favorite[]>;
  browserPins: Accessor<readonly string[]>;
  setBrowserPins: (ids: string[]) => void;
  add: (folderId: string) => Promise<PinWrite>;
  remove: (folderId: string) => Promise<PinWrite>;
  onError: () => void;
}): DrivePinnedFolders {
  const accountPins = createMemo(() =>
    deps
      .favorites()
      .filter((favorite) => favorite.entityType === 'project')
      .map((favorite) => favorite.entityId)
  );
  const ids = createMemo(() => [
    ...new Set([...accountPins(), ...deps.browserPins()]),
  ]);
  const isPinned = (folderId: string) => ids().includes(folderId);

  const forgetBrowserPin = (folderId: string) => {
    if (!deps.browserPins().includes(folderId)) return;
    deps.setBrowserPins(deps.browserPins().filter((id) => id !== folderId));
  };

  const migrate = async () => {
    for (const folderId of deps.browserPins()) {
      // Unpinned while an earlier folder was being saved.
      if (!deps.browserPins().includes(folderId)) continue;
      if (accountPins().includes(folderId)) {
        forgetBrowserPin(folderId);
        continue;
      }
      // A folder that no longer lists can't be pinned; its id stays put.
      if (!deps.folders().some((folder) => folder.id === folderId)) continue;
      try {
        const saved = await deps.add(folderId);
        // A write waiting for the network isn't saved yet.
        if (saved.kind !== 'queued') forgetBrowserPin(folderId);
      } catch {
        // Kept in this browser; the next visit tries again.
      }
    }
  };

  let migrated = false;
  createEffect(
    on(
      () => deps.folders().length > 0 && deps.browserPins().length > 0,
      (ready) => {
        if (!ready || migrated) return;
        migrated = true;
        fireAndForget(migrate(), 'drive-pinned-folders');
      }
    )
  );

  const toggle = async (folderId: string) => {
    try {
      if (!isPinned(folderId)) {
        await deps.add(folderId);
        return;
      }
      const saved = accountPins().includes(folderId);
      forgetBrowserPin(folderId);
      if (saved) await deps.remove(folderId);
    } catch {
      deps.onError();
    }
  };

  return { ids, isPinned, toggle };
}
