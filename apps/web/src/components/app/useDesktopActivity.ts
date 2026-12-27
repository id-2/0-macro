import { formatLocale, interfaceLanguage, t } from '@app/lib/i18n';
import {
  connectDesktopActivity,
  createDesktopReporter,
  type Transfer,
} from '@app/lib/tauri/desktop-activity';
import { globalSplitManager } from '@app/signal/splitLayout';
import { toast } from '@core/component/Toast/Toast';
import { uploadProgress } from '@core/component/UploadProgress/uploadProgress';
import { isDesktopPlatform } from '@core/util/platform';
import { subscribeAgentSessionRows } from '@queries/agent-session/list-sync';
import { getCurrentWebviewWindow } from '@tauri-apps/api/webviewWindow';
import {
  type Accessor,
  createEffect,
  createSignal,
  on,
  onCleanup,
} from 'solid-js';

function transferSummary({ uploads, downloads, transfer }: Transfer) {
  if (transfer === 'error') return t('nav.transfersFailed');
  if (transfer === 'success') return t('nav.transfersComplete');
  if (!uploads && !downloads) return t('nav.transfersIdle');
  const counts = t('nav.transferCounts', { uploads, downloads });
  const fraction = uploadProgress()?.fraction;
  if (!uploads || fraction == null) return counts;
  const percent = new Intl.NumberFormat(formatLocale(), {
    style: 'percent',
  }).format(fraction);
  return [counts, t('nav.uploadProgress', { percent })].join(' · ');
}

// Scope the counters to the signed-in viewer. Replacing a split manager must
// not reset sessions whose next fold may only arrive when their work ends.
export function useDesktopActivity(viewer: Accessor<string | undefined>) {
  if (!isDesktopPlatform() || getCurrentWebviewWindow().label !== 'main')
    return;
  const report = createDesktopReporter();
  createEffect(
    on(viewer, (user) => {
      if (!user) return;
      const [pendingAgents, setPendingAgents] = createSignal(false);
      createEffect(() => {
        if (!pendingAgents()) return;
        const manager = globalSplitManager();
        if (!manager) return;
        setPendingAgents(false);
        manager.openWithSplit(
          { type: 'component', id: 'agents' },
          { resume: true, mergeHistory: false, referredFrom: 'sidebar' }
        );
      });
      let toastId: number | undefined;
      connectDesktopActivity({
        report,
        user,
        language: interfaceLanguage,
        subscribeRows: subscribeAgentSessionRows,
        open(destination, transfers) {
          if (destination === 'agents') {
            setPendingAgents(true);
            return;
          }
          toastId = toast.custom(
            {
              get title() {
                return t('nav.fileTransfers');
              },
              content: () => transferSummary(transfers()),
            },
            {
              replace: toastId,
              duration: 7000,
              onDismiss: () => {
                toastId = undefined;
              },
            }
          );
        },
      });
      onCleanup(() => {
        if (toastId !== undefined) toast.dismiss(toastId);
      });
    })
  );
}
