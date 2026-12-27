import { t } from '@app/lib/i18n';
import { toast } from '@core/component/Toast/Toast';
import { createConnectAction } from '@core/connectors/connect-action';
import { fireAndForget } from '@core/util/fireAndForget';
import {
  appConnectorKey,
  useRemoveConnectorMutation,
  useUpdateConnectorMutation,
} from '@queries/connectors';
import { Skeleton } from '@ui/components/Skeleton';
import { createSignal, Show, Suspense } from 'solid-js';
import { match } from 'ts-pattern';
import { type ConnectionState, StatusDot } from '../integration-ui';
import {
  IntegrationRow,
  SettingsCard,
  SettingsPage,
  SettingsSection,
} from '../primitives';
import { AiGrantActions } from './ai-grant-actions';
import { connectionFacts } from './connection-facts';
import {
  type DisconnectConfirm,
  DisconnectConfirmDialog,
} from './disconnect-confirm';
import { ConnectionFactList } from './integration-details';
import {
  type CapabilityStatus,
  type ConnectionsModel,
  CURATED_AI,
  type CuratedAiProvider,
  capabilityFor,
} from './model';
import { providerIcon } from './provider-meta';
import { SlackChannelImportCard } from './slack-channel-import/SlackChannelImportCard';
import { useConnectionsView } from './view-state';

function statusIndicator(status: CapabilityStatus): {
  state: ConnectionState;
  label: string;
} {
  return match(status)
    .with('connected', () => ({
      state: 'connected' as const,
      label: t('settingsIntegrations.statusConnected'),
    }))
    .with('off', () => ({
      state: 'disconnected' as const,
      label: t('settingsIntegrations.statusDisabled'),
    }))
    .with('action-required', () => ({
      state: 'attention' as const,
      label: t('settingsIntegrations.statusNeedsReconnecting'),
    }))
    .with('not-connected', () => ({
      state: 'disconnected' as const,
      label: t('settingsIntegrations.statusNotConnected'),
    }))
    .exhaustive();
}

/** One featured app's agent tools: its status and what can be done with it. */
export function AiProviderPage(props: {
  model: ConnectionsModel;
  provider: CuratedAiProvider;
}) {
  const view = useConnectionsView();
  const copy = CURATED_AI[props.provider];
  const key = appConnectorKey(props.provider);
  const row = () => capabilityFor(props.model, props.provider);
  const status = () => row()?.status ?? 'not-connected';
  const indicator = () => statusIndicator(status());
  // The connection's own name, when it says more than the app's.
  const facts = () => {
    const account = row()?.account;
    return account && account !== copy.title ? account : undefined;
  };
  const update = useUpdateConnectorMutation();
  const remove = useRemoveConnectorMutation();
  const { connect, busy } = createConnectAction({
    key: () => key,
    name: () => copy.title,
    onConnected: () =>
      toast.success(
        t('settingsIntegrations.connectedToast', { name: copy.title })
      ),
  });

  const [disconnect, setDisconnect] = createSignal<DisconnectConfirm | null>(
    null
  );

  const setEnabled = (enabled: boolean) =>
    update.mutate(
      { key, enabled },
      {
        onError: () =>
          toast.failure(t('settingsIntegrations.updateConnectorFailed')),
      }
    );

  const askDisconnect = () =>
    setDisconnect({
      title: t('settingsIntegrations.disconnectTitle'),
      // GitHub's connection is the account link, which other features use.
      body:
        props.provider === 'github'
          ? t('settingsIntegrations.disconnectGithubBody')
          : [
              t('settingsIntegrations.disconnectBody', { app: copy.title }),
              t('settingsIntegrations.appDisconnect', { name: copy.title }),
            ].join(' '),
      onConfirm: () =>
        remove.mutate(
          { key },
          {
            onError: () =>
              toast.failure(t('settingsIntegrations.disconnectFailed')),
          }
        ),
    });

  const startConnect = () => fireAndForget(connect(), 'connections-settings');

  return (
    <SettingsPage
      title={copy.title}
      icon={providerIcon(props.provider)}
      description={copy.outcome}
      onBack={view.closeProvider}
      backLabel={t('settingsIntegrations.title')}
    >
      <SettingsSection title={t('settingsIntegrations.roxAi')}>
        <SettingsCard>
          <IntegrationRow
            icon={providerIcon(props.provider)}
            title={copy.title}
            status={
              <StatusDot state={indicator().state} label={indicator().label} />
            }
            description={indicator().label}
            facts={facts()}
            muted={status() === 'off'}
          >
            <AiGrantActions
              status={status()}
              held={row() !== undefined}
              needsMoreAccess={row()?.needsMoreAccess ?? false}
              onConnect={startConnect}
              onReconnect={startConnect}
              onEnable={() => setEnabled(true)}
              onDisable={() => setEnabled(false)}
              onDisconnect={askDisconnect}
              connectBusy={busy()}
              updatePending={update.isPending}
              removePending={remove.isPending}
            />
          </IntegrationRow>
        </SettingsCard>
      </SettingsSection>
      <SettingsSection title={t('settingsIntegrations.aboutConnection')}>
        <SettingsCard>
          <div class="p-5 touch:p-4">
            <ConnectionFactList
              facts={connectionFacts({ kind: 'app', name: copy.title })}
            />
          </div>
        </SettingsCard>
      </SettingsSection>
      <Show
        when={
          props.provider === 'slack' &&
          row()?.status === 'connected' &&
          row()?.importAvailable
        }
      >
        <Suspense
          fallback={
            <Skeleton.Root
              label={t('settingsIntegrations.slackLoadingChannels')}
            >
              <Skeleton.Box radius="xl" class="h-40 w-full" />
            </Skeleton.Root>
          }
        >
          <SlackChannelImportCard />
        </Suspense>
      </Show>
      <DisconnectConfirmDialog
        request={disconnect()}
        onClose={() => setDisconnect(null)}
      />
    </SettingsPage>
  );
}
