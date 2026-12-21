import { t } from '@app/lib/i18n';
import { toast } from '@core/component/Toast/Toast';
import { fireAndForget } from '@core/util/fireAndForget';
import FolderSimpleIcon from '@icon/system/regular/folder-simple.svg';
import PlusIcon from '@icon/system/regular/plus.svg';
import TrashIcon from '@icon/system/regular/trash.svg';
import { Button } from '@ui';
import { For, onCleanup, onMount, Show } from 'solid-js';
import { useKb } from '../context/KbContext';
import { kbLocalFolderSync } from '../core/local-folder-sync';

/**
 * Desktop-only nav section: folders indexed in place by the desktop app. Mounting
 * it subscribes to the native watcher and reconciles edits made while it was closed.
 */
export function KbLocalFolders() {
  const kb = useKb();
  const sync = kbLocalFolderSync();

  onMount(() => {
    let stop: (() => void) | undefined;
    let disposed = false;
    onCleanup(() => {
      disposed = true;
      stop?.();
    });
    sync
      .start()
      .then((release) => {
        if (disposed) release();
        else stop = release;
      })
      .catch(() => toast.failure(t('kb.localFolderSyncError')));
  });

  const run = (task: () => Promise<unknown>) =>
    fireAndForget(
      task().catch(() => toast.failure(t('kb.localFolderSyncError'))),
      'kb'
    );

  return (
    <div class="flex flex-col gap-1" data-testid="kb-local-folders">
      <div class="flex items-center justify-between px-2">
        <span class="text-[11px] font-medium uppercase tracking-wider text-ink-extra-muted">
          {t('kb.navLocalFolders')}
        </span>
        <Button
          size="icon-xs"
          variant="ghost"
          aria-label={t('kb.navAddLocalFolder')}
          data-testid="kb-add-local-folder-btn"
          disabled={sync.syncing()}
          onClick={() =>
            run(() =>
              sync.addFolder({
                databaseId: kb.activeDatabaseId(),
                groupId: kb.activeGroupId(),
              })
            )
          }
        >
          <PlusIcon class="size-3.5" />
        </Button>
      </div>
      <Show when={sync.syncing()}>
        <p
          class="px-2 py-1 text-[11px] text-ink-extra-muted"
          aria-live="polite"
        >
          {t('kb.localFolderSyncing')}
        </p>
      </Show>
      <Show
        when={sync.folders().length > 0}
        fallback={
          <p class="px-2 py-1 text-[11px] text-ink-extra-muted">
            {t('kb.navLocalFoldersEmpty')}
          </p>
        }
      >
        <For each={sync.folders()}>
          {(folder) => (
            <div class="group flex items-center gap-1">
              <span
                class="flex min-w-0 flex-1 items-center justify-between gap-2 px-2 py-1 text-ink-muted"
                title={folder.rootPath}
                data-testid={`kb-local-folder-${folder.folderId}`}
              >
                <span class="flex min-w-0 items-center gap-1.5">
                  <FolderSimpleIcon class="size-3.5 shrink-0" />
                  <span class="truncate">{folder.folderName}</span>
                </span>
                <span class="shrink-0 text-[11px] tabular-nums text-ink-extra-muted">
                  {t('kb.localFolderFileCount', { count: folder.fileCount })}
                </span>
              </span>
              <Button
                size="icon-xs"
                variant="ghost"
                aria-label={t('kb.navRemoveLocalFolder', {
                  folder: folder.folderName,
                })}
                data-testid={`kb-remove-local-folder-${folder.folderId}`}
                disabled={sync.syncing()}
                onClick={() => run(() => sync.removeFolder(folder.folderId))}
              >
                <TrashIcon class="size-3" />
              </Button>
            </div>
          )}
        </For>
      </Show>
    </div>
  );
}
