import { t } from '@app/lib/i18n';
import { globalWorkspaceLayoutHost } from '@app/signal/tabLayout';
import { toast } from '@core/component/Toast/Toast';
import { isTouchDevice } from '@core/mobile/isTouchDevice';
import { Telemetry } from '@rox-one/observability';
import { openDialog } from '@ui';
import { ResultAsync } from 'neverthrow';

/** Whether this window has a layout to save: not on touch devices. */
export const canUseWorkspaceLayouts = () =>
  !isTouchDevice() && globalWorkspaceLayoutHost() !== undefined;

/** Shows the saved layouts. The dialog is not part of the startup bundle. */
export async function openWorkspaceLayouts(): Promise<void> {
  const host = globalWorkspaceLayoutHost();
  if (!host) return;

  await Telemetry.span('workspace_layout.open_dialog', async (span) => {
    const loaded = await ResultAsync.fromPromise(
      import('./views/workspace-layouts-dialog'),
      (error) => error
    );
    if (loaded.isErr()) {
      span.error(loaded.error);
      toast.failure(t('workspaceLayouts.showFailed'));
      return;
    }
    openDialog(
      loaded.value.WorkspaceLayoutsDialog,
      { host },
      { key: 'workspace-layouts' }
    );
  });
}
