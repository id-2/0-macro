import { t } from '@app/lib/i18n';
import { useUserId } from '@core/context/user';
import { useAgentPreview } from '@queries/agent-session/preview';
import { Button } from '@ui';
import { createSignal, Show } from 'solid-js';
import { useAgentSession } from '../context/AgentSessionContext';
import {
  type LocalPortEntry,
  LocalPortsPopover,
  type LocalPortsSource,
} from './LocalPortsPopover';

export type AgentPreviewBannerProps = {
  localPortsSource?: LocalPortsSource;
  onOpenPortUrl?: (url: string, entry: LocalPortEntry) => void;
  onCopyPortUrl?: (
    url: string,
    entry: LocalPortEntry
  ) => Promise<boolean | undefined> | boolean | undefined;
  onKillPort?: (entry: LocalPortEntry) => Promise<void> | void;
};

/** Persistent session preview state, independent of transcript/tool-call rendering. */
export function AgentPreviewBanner(props: AgentPreviewBannerProps = {}) {
  const { sessionId, session } = useAgentSession();
  const userId = useUserId();
  const preview = useAgentPreview(sessionId);
  const state = () =>
    preview.query.isSuccess ? preview.query.data.preview : undefined;
  const [busy, setBusy] = createSignal(false);
  const [error, setError] = createSignal<string>();

  const open = async () => {
    // Reserve the tab in the click gesture, before waiting for authorization.
    const tab = window.open('', '_blank');
    if (!tab) {
      setError(t('agentSession.allowPopups'));
      return;
    }
    tab.opener = null;
    tab.document.title = t('agentSession.openingPreview');
    tab.document.body.textContent = t('agentSession.openingPreview');
    setError(undefined);
    setBusy(true);
    try {
      const launch = await preview.open();
      if (tab.closed) return;
      if (
        launch.action !== `${state()?.url}/.macro-preview/auth` ||
        !launch.action.startsWith('https://')
      )
        throw new Error('Invalid preview destination');
      const policy = tab.document.createElement('meta');
      policy.name = 'referrer';
      policy.content = 'strict-origin';
      tab.document.head.append(policy);
      const form = tab.document.createElement('form');
      form.method = 'POST';
      form.action = launch.action;
      const input = tab.document.createElement('input');
      input.type = 'hidden';
      input.name = 'ticket';
      input.value = launch.ticket;
      form.append(input);
      tab.document.body.replaceChildren(form);
      form.submit();
    } catch {
      tab.close();
      setError(t('agentSession.previewFailed'));
    } finally {
      setBusy(false);
    }
  };
  const stop = async () => {
    setBusy(true);
    setError(undefined);
    try {
      await preview.stop();
    } catch {
      setError(t('agentSession.stopSharingFailed'));
    } finally {
      setBusy(false);
    }
  };
  const label = () => {
    switch (state()?.status) {
      case 'starting':
        return t('agentSession.previewConnecting');
      case 'ready':
        return t('agentSession.previewShared');
      case 'expired':
        return t('agentSession.previewExpired');
      case 'offline':
        return t('agentSession.previewOffline');
      case 'stopped':
        return t('agentSession.previewStopped');
      default:
        return '';
    }
  };
  return (
    <Show when={state()}>
      <div
        class="shrink-0 border-b border-edge bg-panel px-4 py-2 text-sm"
        aria-live="polite"
      >
        <div class="flex flex-wrap items-center gap-3">
          <span class="text-ink">{label()}</span>
          <Show when={state()?.status === 'ready'}>
            <Button
              type="button"
              variant="link"
              size="sm"
              disabled={busy()}
              onClick={open}
            >
              {t('agentSession.viewPreview')}
            </Button>
          </Show>
          <Show
            when={
              session()?.ownerId === userId() &&
              (state()?.status === 'ready' || state()?.status === 'starting')
            }
          >
            <Button
              type="button"
              variant="ghost"
              size="sm"
              disabled={busy()}
              onClick={stop}
            >
              {t('agentSession.stopSharing')}
            </Button>
          </Show>
          <div class="ml-auto">
            <LocalPortsPopover
              source={props.localPortsSource}
              onOpenUrl={props.onOpenPortUrl}
              onCopyUrl={props.onCopyPortUrl}
              onKill={props.onKillPort}
            />
          </div>
        </div>
        <Show when={error()}>
          <p role="alert" class="mt-1 text-ink-muted">
            {error()}
          </p>
        </Show>
      </div>
    </Show>
  );
}
