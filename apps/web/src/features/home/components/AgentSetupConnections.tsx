import { useConnectCalendar } from '@app/features/calendar/hooks/use-connect-calendar';
import { useConnectInbox } from '@app/features/settings/Email';
import { toast } from '@core/component/Toast/Toast';
import { connectFailureMessage } from '@core/connectors/connect-failure';
import {
  appConnectorKey,
  connectConnector,
  GITHUB_CONNECTOR_KEY,
} from '@queries/connectors';
import { Button } from '@ui';
import { createEffect, createSignal, For, onCleanup, Show } from 'solid-js';
import { createStore, reconcile } from 'solid-js/store';
import { pollAgentSetup, type SetupProvider } from '../agent-setup';
import { agentSetupApi } from '../agent-setup-api';
import { setupCopy } from '../agent-setup-copy';

export function AgentSetupConnections(props: {
  live: boolean;
  container: () => HTMLElement | undefined;
}) {
  const [providers, setProviders] = createStore<SetupProvider[]>([]);
  const [loaded, setLoaded] = createSignal(false);
  const [failed, setFailed] = createSignal(false);
  const [busy, setBusy] = createSignal<string>();
  const connectInbox = useConnectInbox();
  const connectCalendar = useConnectCalendar();
  createEffect(() => {
    const live = props.live;
    onCleanup(
      pollAgentSetup(
        agentSetupApi.connections,
        ({ providers }) => {
          setProviders(
            reconcile(
              providers.filter((provider) => provider.requested),
              { key: 'id' }
            )
          );
          setLoaded(true);
          setFailed(false);
          return live;
        },
        () => {
          setFailed(true);
          return live;
        }
      )
    );
  });

  async function connect(provider: SetupProvider) {
    if (!props.live || provider.connected || busy()) return;
    const key =
      provider.id === 'github'
        ? GITHUB_CONNECTOR_KEY
        : appConnectorKey(provider.id);
    setBusy(provider.id);
    try {
      switch (provider.id) {
        case 'gmail':
          return connectInbox('GMAIL');
        case 'outlook':
          return connectInbox('OUTLOOK');
        case 'google_calendar':
          await connectCalendar('GMAIL');
          break;
        case 'microsoft_calendar':
          await connectCalendar('OUTLOOK');
          break;
        case 'github':
        case 'notion':
        case 'linear':
        case 'slack':
          await connectConnector({ key, container: props.container() });
          break;
      }
    } catch (error) {
      toast.failure(
        connectFailureMessage(
          { error, key, name: provider.label },
          setupCopy().writeFailed
        )
      );
    } finally {
      setBusy(undefined);
    }
  }

  return (
    <section class="grid gap-2 border-t border-edge-muted pt-3">
      <h3 class="font-medium">{setupCopy().connections}</h3>
      <Show when={failed()}>
        <p role="status">{setupCopy().readFailed}</p>
      </Show>
      <Show
        when={loaded()}
        fallback={
          <Show when={!failed()}>
            <p role="status">{setupCopy().loading}</p>
          </Show>
        }
      >
        <Show
          when={providers.length > 0}
          fallback={<p class="text-ink-muted">{setupCopy().noProviders}</p>}
        >
          <ul class="divide-y divide-edge-muted rounded-md border border-edge-muted">
            <For each={providers}>
              {(provider) => (
                <li class="flex min-w-0 flex-wrap items-center justify-between gap-2 px-3 py-2">
                  <span class="wrap-break-word">{provider.label}</span>
                  <Show
                    when={provider.connected}
                    fallback={
                      <Show when={props.live}>
                        <Button
                          type="button"
                          variant="secondary"
                          size="sm"
                          aria-label={`${setupCopy().connectService} ${provider.label}`}
                          disabled={busy() !== undefined}
                          onClick={() => void connect(provider)}
                        >
                          {setupCopy().connectService}
                        </Button>
                      </Show>
                    }
                  >
                    <span role="status" class="text-success">
                      {setupCopy().connected}
                    </span>
                  </Show>
                </li>
              )}
            </For>
          </ul>
        </Show>
      </Show>
    </section>
  );
}
