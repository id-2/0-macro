import { formatLocale, interfaceLanguage, t } from '@app/lib/i18n';
import {
  connectDesktopActivity,
  createDesktopReporter,
  type Transfer,
} from '@app/lib/tauri/desktop-activity';
import { globalSplitManager } from '@app/signal/splitLayout';
import { toast } from '@core/component/Toast/Toast';
import { uploadProgress } from '@core/component/UploadProgress/uploadProgress';
import { markMaterial, reflections } from '@core/identity/material';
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
      const [pendingAgents, setPendingAgents] = createSignal<{
        session?: Accessor<string | undefined>;
      }>();
      createEffect(() => {
        const pending = pendingAgents();
        if (!pending) return;
        const manager = globalSplitManager();
        if (!manager) return;
        setPendingAgents(undefined);
        // A waiting turn can resolve while the workspace is being restored.
        const id = pending.session?.();
        manager.openWithSplit(
          id ? { type: 'agent', id } : { type: 'component', id: 'agents' },
          // An expired action must not resume an unrelated conversation.
          {
            resume: !pending.session,
            mergeHistory: false,
            referredFrom: 'sidebar',
          }
        );
      });
      let toastId: number | undefined;
      connectDesktopActivity({
        report,
        user,
        language: interfaceLanguage,
        material: markMaterial,
        reflections,
        subscribeRows: subscribeAgentSessionRows,
        open(destination, transfers, session) {
          if (destination === 'agents') {
            setPendingAgents({ session });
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
