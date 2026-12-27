import { usePreference } from '@app/preferences/use-preference';
import FolderIcon from '@icon/system/regular/folder.svg';
import PlusIcon from '@icon/system/regular/plus.svg';
import PushPinIcon from '@icon/system/regular/push-pin.svg';
import PushPinSlashIcon from '@icon/system/regular/push-pin-slash.svg';
import { createMemo, createSignal, For, Show } from 'solid-js';
import type { DriveFolder } from '../core/types';

export const DRIVE_PINNED_FOLDERS_STORAGE_KEY = 'macro:drive:pinned-folders:v1';

export type DrivePinnedFoldersBarProps = {
  folders: readonly DriveFolder[];
  /** Optional map of folderId -> item count shown as a badge. */
  fileCounts?: Readonly<Record<string, number>>;
  activeFolderId?: string | null;
  onSelectFolder?: (folderId: string) => void;
  class?: string;
};

/**
 * Shared preference-backed pinned folder IDs for Drive.
 */
export function usePinnedFolders() {
  const [pinnedIds, setPinnedIds] = usePreference<string[]>(
    DRIVE_PINNED_FOLDERS_STORAGE_KEY,
    { default: [] }
  );

  const isPinned = (folderId: string) => pinnedIds().includes(folderId);

  const pin = (folderId: string) => {
    setPinnedIds((prev) =>
      prev.includes(folderId) ? prev : [...prev, folderId]
    );
  };

  const unpin = (folderId: string) => {
    setPinnedIds((prev) => prev.filter((id) => id !== folderId));
  };

  const togglePin = (folderId: string) => {
    setPinnedIds((prev) =>
      prev.includes(folderId)
        ? prev.filter((id) => id !== folderId)
        : [...prev, folderId]
    );
  };

  return { pinnedIds, setPinnedIds, isPinned, pin, unpin, togglePin };
}

/**
 * Pinned folders strip rendered right above the Drive file list.
 * Horizontal scroll on mobile, 4-column grid on desktop.
 */
export function DrivePinnedFoldersBar(props: DrivePinnedFoldersBarProps) {
  const { pinnedIds, togglePin, unpin } = usePinnedFolders();
  const [pickerOpen, setPickerOpen] = createSignal(false);

  const foldersById = createMemo(() => {
    const map = new Map<string, DriveFolder>();
    for (const folder of props.folders) {
      map.set(folder.id, folder);
    }
    return map;
  });

  const pinnedFolders = createMemo(() =>
    pinnedIds()
      .map((id) => foldersById().get(id))
      .filter((folder): folder is DriveFolder => Boolean(folder))
  );

  const unpinnedFolders = createMemo(() =>
    props.folders.filter((folder) => !pinnedIds().includes(folder.id))
  );

  return (
    <Show when={props.folders.length > 0}>
      <section
        aria-label="Закреплённые папки"
        class={`flex flex-col gap-2 ${props.class ?? ''}`}
      >
        <div class="flex items-center justify-between gap-2">
          <div class="flex items-center gap-1.5 text-xs font-medium text-ink-muted">
            <PushPinIcon aria-hidden="true" class="size-3.5" />
            <span>Закреплённые папки</span>
            <Show when={pinnedFolders().length > 0}>
              <span class="rounded-full bg-hover px-1.5 py-0.5 text-[11px] leading-none text-ink-extra-muted">
                {pinnedFolders().length}
              </span>
            </Show>
          </div>
          <Show when={unpinnedFolders().length > 0 || pickerOpen()}>
            <button
              type="button"
              onClick={() => setPickerOpen((open) => !open)}
              class="inline-flex items-center gap-1 rounded-md px-2 py-1 text-xs font-medium text-ink-muted transition-colors hover:bg-hover hover:text-ink"
              aria-expanded={pickerOpen()}
            >
              <PlusIcon aria-hidden="true" class="size-3" />
              <span>{pickerOpen() ? 'Готово' : 'Закрепить'}</span>
            </button>
          </Show>
        </div>

        <Show when={pinnedFolders().length > 0}>
          <div
            data-testid="drive-pinned-folders-grid"
            class="flex gap-2 overflow-x-auto pb-1 lg:grid lg:grid-cols-4 lg:overflow-visible lg:pb-0"
          >
            <For each={pinnedFolders()}>
              {(folder) => {
                const count = () => props.fileCounts?.[folder.id];
                const active = () => props.activeFolderId === folder.id;
                return (
                  <div
                    class={`group flex min-w-[180px] shrink-0 items-center justify-between gap-2 rounded-xl border px-3 py-2 transition-colors lg:min-w-0 ${
                      active()
                        ? 'border-ink/25 bg-hover text-ink'
                        : 'border-edge-muted bg-transparent text-ink hover:bg-hover'
                    }`}
                  >
                    <button
                      type="button"
                      onClick={() => props.onSelectFolder?.(folder.id)}
                      class="flex min-w-0 flex-1 items-center gap-2 text-left"
                    >
                      <FolderIcon
                        aria-hidden="true"
                        class="size-4 shrink-0 text-ink-muted"
                      />
                      <span class="min-w-0 flex-1 truncate text-sm font-medium">
                        {folder.name}
                      </span>
                      <Show when={typeof count() === 'number'}>
                        <span
                          aria-label={`${count()} файлов`}
                          class="shrink-0 rounded-full bg-hover px-1.5 py-0.5 text-[11px] font-medium leading-none text-ink-muted"
                        >
                          {count()}
                        </span>
                      </Show>
                    </button>
                    <button
                      type="button"
                      onClick={(event) => {
                        event.stopPropagation();
                        unpin(folder.id);
                      }}
                      aria-label={`Открепить папку ${folder.name}`}
                      title="Открепить"
                      class="inline-flex size-6 shrink-0 items-center justify-center rounded-md text-ink-extra-muted opacity-70 transition-colors hover:bg-hover hover:text-ink hover:opacity-100"
                    >
                      <PushPinSlashIcon aria-hidden="true" class="size-3.5" />
                    </button>
                  </div>
                );
              }}
            </For>
          </div>
        </Show>

        <Show when={pickerOpen()}>
          <div class="flex flex-wrap gap-1.5 rounded-xl border border-edge-muted p-2">
            <For each={props.folders}>
              {(folder) => {
                const pinned = () => pinnedIds().includes(folder.id);
                return (
                  <button
                    type="button"
                    aria-pressed={pinned()}
                    onClick={() => togglePin(folder.id)}
                    class={`inline-flex items-center gap-1.5 rounded-full border px-2.5 py-1 text-xs font-medium transition-colors ${
                      pinned()
                        ? 'border-ink/25 bg-hover text-ink'
                        : 'border-edge-muted text-ink-muted hover:bg-hover hover:text-ink'
                    }`}
                  >
                    <FolderIcon aria-hidden="true" class="size-3" />
                    <span class="max-w-[160px] truncate">{folder.name}</span>
                  </button>
                );
              }}
            </For>
          </div>
        </Show>
      </section>
    </Show>
  );
}
