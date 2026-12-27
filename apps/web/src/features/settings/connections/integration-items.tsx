import { SlackImport } from '@app/features/slack-import/slack-import';
import { t } from '@app/lib/i18n';
import { toast } from '@core/component/Toast/Toast';
import { ConnectorIcon } from '@core/connectors/ConnectorIcon';
import { createConnectAction } from '@core/connectors/connect-action';
import { ENABLE_EMAIL } from '@core/constant/featureFlags';
import { fireAndForget } from '@core/util/fireAndForget';
import { openExternalUrl } from '@core/util/url';
import ClaudeIcon from '@icon/claude-color.svg';
import GmailIcon from '@icon/gmail-color.svg';
import OutlookIcon from '@icon/outlook-color.svg';
import DesktopIcon from '@icon/system/regular/desktop.svg';
import EnvelopeIcon from '@icon/system/regular/envelope.svg?component-solid';
import {
  useImapAvailable,
  useOutlookAvailable,
} from '@queries/auth/outlook-link';
import {
  GITHUB_CONNECTOR_KEY,
  useRemoveConnectorMutation,
} from '@queries/connectors';
import { useEmailLinksQuery } from '@queries/email/link';
import { queryReadyGate } from '@queries/gate';
import { useUserTeamsQuery } from '@queries/team/teams';
import type { Team as TeamSummary } from '@service-auth/generated/schemas/team';
import type { Link as EmailLink } from '@service-email/generated/schemas/link';
import { type Accessor, createSignal, Match, Show, Switch } from 'solid-js';
import { match } from 'ts-pattern';
import {
  GRANOLA_APP_SLUG,
  GRANOLA_ICON_URL,
} from '../../granola-connect/core/granola';
import { createGranolaConnection } from '../../granola-connect/primitives/create-granola-connection';
import { useConnectInbox } from '../Email';
import { GITHUB_APP_INSTALL_URL, useGithubAccountLink } from '../GitHub';
import { ConnectAction } from '../integration-ui';
import { useTeamViewer } from '../Team';
import { connectionFacts } from './connection-facts';
import { ConnectionRowActions } from './connection-more';
import {
  type DisconnectConfirm,
  DisconnectConfirmDialog,
} from './disconnect-confirm';
import {
  type EmailConnectionState,
  emailConnectionState,
} from './email-connection-state';
import { useFeaturedOffer } from './featured-offer';
import { ImportAction } from './import-action';
import {
  type IntegrationItem,
  type IntegrationKind,
  type IntegrationRowHandle,
  type IntegrationStatus,
  surfaceKinds,
} from './integrations-list';
import {
  type Capability,
  type CapabilityStatus,
  type ConnectionsModel,
  CURATED_AI,
  type CuratedAiProvider,
  capabilityFor,
} from './model';
import { providerIcon } from './provider-meta';
import { RowNotices } from './row-notices';
import { useConnectionsView } from './view-state';

export type IntegrationItemHosts = {
  onOpenEmailSettings: () => void;
  onOpenMacroMcp: () => void;
  /** Absent when the Runtimes page is unavailable. */
  onOpenLocalAgents?: () => void;
};

function integrationStatus(status: CapabilityStatus): IntegrationStatus {
  return match(status)
    .with('connected', () => 'connected' as const)
    .with('off', () => 'disconnected' as const)
    .with('action-required', () => 'attention' as const)
    .with('not-connected', () => 'available' as const)
    .exhaustive();
}

/** `known` is false when the connector records could not be read. */
function agentToolStatus(
  model: Accessor<ConnectionsModel>,
  provider: CuratedAiProvider,
  known: Accessor<boolean>
): IntegrationStatus {
  if (!known()) return 'unknown';
  return integrationStatus(
    capabilityFor(model(), provider)?.status ?? 'not-connected'
  );
}

type ExternalEmailProvider = Exclude<EmailLink['provider'], 'ROX'>;

function connectInboxLabel(provider: ExternalEmailProvider): string {
  return match(provider)
    .with('GMAIL', () => t('settingsIntegrations.connectGmailNamed'))
    .with('OUTLOOK', () => t('settingsIntegrations.connectOutlookNamed'))
    .with('IMAP', () => t('settingsIntegrations.connectImapNamed'))
    .exhaustive();
}

function emailStatus(state: EmailConnectionState): IntegrationStatus {
  return match(state)
    .with('checking', () => 'checking' as const)
    .with('unknown', () => 'unknown' as const)
    .with('not-connected', () => 'available' as const)
    .with(
      'reconnect',
      'mailbox-unavailable',
      'sync-error',
      () => 'attention' as const
    )
    .with('syncing', 'connected', () => 'connected' as const)
    .with('sync-off', 'removing', () => 'disconnected' as const)
    .exhaustive();
}

function emailStatusLabel(
  state: EmailConnectionState,
  count: number
): string | undefined {
  return match(state)
    .with('reconnect', () => t('settingsIntegrations.statusReconnectRequired'))
    .with('mailbox-unavailable', () =>
      t('settingsIntegrations.statusMailboxUnavailable')
    )
    .with('sync-error', () => t('settingsIntegrations.statusSyncError'))
    .with('syncing', () => t('settingsIntegrations.statusSyncing'))
    .with('sync-off', () => t('settingsIntegrations.statusSyncOff'))
    .with('removing', () => t('settingsIntegrations.statusRemoving'))
    .with('connected', () =>
      count > 1 ? t('settingsIntegrations.accountCount', { count }) : undefined
    )
    .with('checking', 'unknown', 'not-connected', () => undefined)
    .exhaustive();
}

function emailDetails(provider: ExternalEmailProvider) {
  return match(provider)
    .with('GMAIL', () => ({
      id: 'gmail' as const,
      name: 'Gmail',
      icon: () => <GmailIcon />,
      description: () => t('settingsIntegrations.gmailDescription'),
    }))
    .with('OUTLOOK', () => ({
      id: 'outlook' as const,
      name: 'Outlook',
      icon: () => <OutlookIcon />,
      description: () => t('settingsIntegrations.outlookDescription'),
    }))
    .with('IMAP', () => ({
      id: 'imap' as const,
      name: 'IMAP / SMTP',
      icon: () => <EnvelopeIcon />,
      description: () => t('settingsIntegrations.imapDescription'),
    }))
    .exhaustive();
}

function emailItem(options: {
  provider: ExternalEmailProvider;
  /** The provider's inboxes, those being removed included. */
  links: Accessor<EmailLink[]>;
  state: Accessor<EmailConnectionState>;
  /** Connects another inbox; absent while that isn't offered. */
  connect: Accessor<(() => void) | undefined>;
  Actions: IntegrationItem['Actions'];
}): IntegrationItem {
  const { provider, links, state } = options;
  const details = emailDetails(provider);
  const active = () => links().filter((link) => !link.removing);
  const addresses = (own: boolean) =>
    active()
      .filter((link) => link.is_own === own)
      .map((link) => link.email_address);
  return {
    id: details.id,
    name: details.name,
    // Macro syncs mail itself.
    source: 'macro',
    icon: details.icon,
    get accounts() {
      return (
        links()
          .map((link) => link.email_address)
          .join(', ') || undefined
      );
    },
    get description() {
      return details.description();
    },
    get categories() {
      const email = t('settingsIntegrations.categoryEmail');
      return provider === 'IMAP'
        ? [email]
        : [email, t('settingsIntegrations.categoryCalendar')];
    },
    get facts() {
      return connectionFacts({
        kind: details.id,
        own: addresses(true),
        shared: addresses(false),
      });
    },
    get status() {
      return emailStatus(state());
    },
    get statusLabel() {
      return emailStatusLabel(state(), active().length);
    },
    get onConnect() {
      return state() === 'not-connected' ? options.connect() : undefined;
    },
    Actions: options.Actions,
  };
}

/**
 * Gmail and Outlook, one row per provider; accounts are managed in Email
 * settings. Outlook shows when the server offers it to this user, or to manage
 * Outlook inboxes already connected.
 */
export function useEmailItems(
  hosts: IntegrationItemHosts
): Accessor<IntegrationItem[]> {
  // Inboxes being removed stay listed until their data is gone.
  const query = useEmailLinksQuery(undefined, { includeRemoving: true });
  const connectInbox = useConnectInbox();
  const outlookOffered = useOutlookAvailable();
  const imapOffered = useImapAvailable();
  const links = () => (queryReadyGate(query) ? query.data.links : []);
  const linksFor = (provider: ExternalEmailProvider) =>
    links().filter((link) => link.provider === provider);
  const offered = (provider: ExternalEmailProvider) =>
    match(provider)
      .with('GMAIL', () => true)
      .with('OUTLOOK', () => outlookOffered())
      .with('IMAP', () => imapOffered())
      .exhaustive();

  const itemFor = (provider: ExternalEmailProvider) => {
    const state = () =>
      emailConnectionState({
        pending: query.isPending,
        // Inboxes read before a failed refresh stay listed.
        failed: query.isError && !queryReadyGate(query),
        links: linksFor(provider),
      });
    const known = () => state() !== 'checking' && state() !== 'unknown';
    const connect = () =>
      offered(provider) ? () => connectInbox(provider) : undefined;
    return emailItem({
      provider,
      links: () => linksFor(provider),
      state,
      connect,
      Actions: (row) => (
        <Show
          when={known()}
          fallback={
            <Show when={state() === 'unknown'}>
              <ConnectAction
                label={t('common.retry')}
                ariaLabel={t('settingsIntegrations.retryNamed', {
                  name: emailDetails(provider).name,
                })}
                variant="neutral"
                onClick={() => fireAndForget(query.refetch(), 'email-links')}
              />
            </Show>
          }
        >
          <Show when={connect()}>
            {(start) => (
              <ConnectAction
                label={
                  linksFor(provider).length > 0
                    ? t('settingsIntegrations.addAccount')
                    : t('settingsIntegrations.connect')
                }
                ariaLabel={connectInboxLabel(provider)}
                onClick={() =>
                  state() === 'not-connected' ? row.openDetails() : start()()
                }
              />
            )}
          </Show>
          <Show when={linksFor(provider).length > 0}>
            <ConnectAction
              label={t('settingsIntegrations.manage')}
              ariaLabel={t('settingsIntegrations.manageNamed', {
                name: emailDetails(provider).name,
              })}
              variant="neutral"
              onClick={hosts.onOpenEmailSettings}
            />
          </Show>
        </Show>
      ),
    });
  };
  if (!ENABLE_EMAIL) return () => [];
  const gmail = itemFor('GMAIL');
  const outlook = itemFor('OUTLOOK');
  const imap = itemFor('IMAP');
  return () => {
    const items = [gmail];
    if (outlookOffered() || linksFor('OUTLOOK').length) items.push(outlook);
    if (imapOffered() || linksFor('IMAP').length) items.push(imap);
    return items;
  };
}

/**
 * One GitHub row for the account link (pull requests, reviews, repositories)
 * and the agent tools, which are managed from its menu. Whether GitHub is
 * connected is the connectors list's answer. The link supplies only the
 * username and the GitHub App setup.
 */
export function useGithubItem(
  model: Accessor<ConnectionsModel>,
  known: Accessor<boolean>
): IntegrationItem {
  const link = useGithubAccountLink();
  const view = useConnectionsView();
  const remove = useRemoveConnectorMutation();
  const capability = () => capabilityFor(model(), 'github');
  const status = () => agentToolStatus(model, 'github', known);
  const offer = useFeaturedOffer('github');
  // Before connecting, the catalog decides whether GitHub can be connected.
  const notHeld = () => status() === 'available';
  const connectable = () => !notHeld() || offer().connectable;
  const { connect, busy } = createConnectAction({
    key: () => GITHUB_CONNECTOR_KEY,
    name: () => 'GitHub',
  });
  const startConnect = () => fireAndForget(connect(), 'github-settings');
  const disconnect = () =>
    remove.mutate(
      { key: GITHUB_CONNECTOR_KEY },
      {
        onError: () =>
          toast.failure(
            t('settingsIntegrations.disconnectNamedFailed', { name: 'GitHub' })
          ),
      }
    );

  function Actions(row: IntegrationRowHandle) {
    const [confirmDisconnect, setConfirmDisconnect] =
      createSignal<DisconnectConfirm | null>(null);
    const requestDisconnect = () =>
      setConfirmDisconnect({
        title: t('settingsIntegrations.disconnectNamed', { app: 'GitHub' }),
        body: t('settingsIntegrations.githubDisconnect'),
        onConfirm: disconnect,
      });
    return (
      <>
        <Switch
          fallback={
            <ConnectionRowActions
              primary={
                <Show when={status() === 'available' && connectable()}>
                  <ConnectAction
                    label={t('settingsIntegrations.connect')}
                    ariaLabel={t('settingsIntegrations.connectNamed', {
                      name: 'GitHub',
                    })}
                    onClick={row.openDetails}
                    loading={busy()}
                  />
                </Show>
              }
              items={[
                {
                  label: t('common.settings'),
                  icon: 'settings',
                  onSelect: () => view.openProvider('github'),
                },
              ]}
            />
          }
        >
          <Match
            when={
              capability()?.status === 'connected' ||
              capability()?.status === 'off'
            }
          >
            <ConnectionRowActions
              primary={
                <ConnectAction
                  label={t('settingsIntegrations.manage')}
                  variant="neutral"
                  ariaLabel={t('settingsIntegrations.manageNamed', {
                    name: 'GitHub',
                  })}
                  onClick={() => view.openProvider('github')}
                />
              }
              items={[
                ...(link.linked()
                  ? [
                      {
                        label: t('settingsIntegrations.configureGithubApp'),
                        icon: 'external' as const,
                        onSelect: () => openExternalUrl(GITHUB_APP_INSTALL_URL),
                      },
                    ]
                  : []),
                {
                  label: t('settingsIntegrations.disconnectConfirm'),
                  icon: 'disconnect',
                  danger: true,
                  disabled: remove.isPending,
                  onSelect: requestDisconnect,
                },
              ]}
            />
          </Match>
          <Match when={capability()?.status === 'action-required'}>
            {/* Disconnect stays here: reconnecting as a different GitHub
              account is refused until the dead link is removed. */}
            <ConnectionRowActions
              primary={
                <ConnectAction
                  label={t('settingsIntegrations.reconnect')}
                  ariaLabel={t('settingsIntegrations.reconnectNamed', {
                    app: 'GitHub',
                  })}
                  onClick={startConnect}
                  loading={busy()}
                />
              }
              items={[
                {
                  label: t('common.settings'),
                  icon: 'settings',
                  onSelect: () => view.openProvider('github'),
                },
                {
                  label: t('settingsIntegrations.disconnectConfirm'),
                  icon: 'disconnect',
                  danger: true,
                  disabled: remove.isPending,
                  onSelect: requestDisconnect,
                },
              ]}
            />
          </Match>
        </Switch>
        <DisconnectConfirmDialog
          request={confirmDisconnect()}
          onClose={() => setConfirmDisconnect(null)}
        />
      </>
    );
  }

  return {
    id: 'github',
    name: 'GitHub',
    // The held connection's source, else the catalog's; the account link
    // is Macro's own where the catalog has no word on it.
    get source() {
      return capability()?.source ?? offer().source ?? 'macro';
    },
    kind: 'native',
    icon: () => providerIcon('github'),
    get accounts() {
      const username = link.username();
      return username ? `@${username}` : undefined;
    },
    get description() {
      return t('settingsIntegrations.githubDescription');
    },
    get categories() {
      return [
        t('settingsIntegrations.categoryCode'),
        t('settingsIntegrations.categoryAgentTools'),
      ];
    },
    get facts() {
      return connectionFacts({ kind: 'github', username: link.username() });
    },
    get onConnect() {
      return notHeld() && connectable() ? startConnect : undefined;
    },
    get status() {
      return status();
    },
    get statusLabel() {
      if (notHeld()) return offer().statusLabel;
      return capability()?.status === 'action-required'
        ? t('settingsIntegrations.statusReconnectRequired')
        : undefined;
    },
    get muted() {
      return !connectable();
    },
    notices: (
      <RowNotices
        notices={notHeld() ? offer().notices : (capability()?.notices ?? [])}
        app="GitHub"
      />
    ),
    Actions,
  };
}

/**
 * Slack export import for team admins, else the agent-led channel import
 * when it is `offered`.
 */
function SlackImportAction(props: { offered: boolean }) {
  const teams = useUserTeamsQuery();
  const team = () => (teams.isSuccess ? teams.data[0] : undefined);
  return (
    <Show
      when={team()}
      keyed
      fallback={<OfferedSlackImport offered={props.offered} />}
    >
      {(found) => <TeamSlackImport team={found} offered={props.offered} />}
    </Show>
  );
}

function OfferedSlackImport(props: { offered: boolean }) {
  return (
    <Show when={props.offered}>
      <ImportAction appSlug="slack" name="Slack" />
    </Show>
  );
}

function TeamSlackImport(props: { team: TeamSummary; offered: boolean }) {
  const { isAdminOrOwner } = useTeamViewer(() => props.team);
  return (
    <Show
      when={isAdminOrOwner()}
      fallback={<OfferedSlackImport offered={props.offered} />}
    >
      <SlackImport
        teamId={props.team.id}
        isAdmin
        trigger={(onOpen) => (
          <ConnectAction
            label={t('settingsIntegrations.importAction')}
            variant="neutral"
            ariaLabel={t('settingsIntegrations.importNamed', {
              name: 'Slack',
            })}
            onClick={() => {
              const active = document.activeElement;
              if (active instanceof HTMLButtonElement) onOpen(active);
            }}
          />
        )}
      />
    </Show>
  );
}

function agentProviderCategories(
  provider: Exclude<CuratedAiProvider, 'github'>
): string[] {
  const subject = match(provider)
    .with('linear', () => t('settingsIntegrations.categoryTasks'))
    .with('notion', () => t('settingsIntegrations.categoryDocs'))
    .with('slack', () => t('settingsIntegrations.categoryChat'))
    .exhaustive();
  return [subject, t('settingsIntegrations.categoryAgentTools')];
}

/**
 * A featured app's row name and badges. A held connection is that
 * provider's own: its name (a provider such as "Notion API" is not the
 * "Notion" Macro features) and what it offers. Otherwise Macro's featured
 * row.
 */
export function agentProviderDisplay(
  provider: Exclude<CuratedAiProvider, 'github'>,
  held: Capability | undefined
): { name: string; kind: IntegrationKind[] } {
  const featured: { name: string; kind: IntegrationKind[] } = {
    name: CURATED_AI[provider].title,
    kind: ['mcp'],
  };
  if (!held) return featured;
  return {
    name: held.account || featured.name,
    kind: surfaceKinds(held.surfaces),
  };
}

/** Slack, Linear and Notion: agent tools with Macro's importer beside them. */
export function useAgentProviderItem(
  model: Accessor<ConnectionsModel>,
  provider: Exclude<CuratedAiProvider, 'github'>,
  known: Accessor<boolean>
): IntegrationItem {
  const view = useConnectionsView();
  const display = () =>
    agentProviderDisplay(provider, capabilityFor(model(), provider));
  const name = () => display().name;
  const status = () => agentToolStatus(model, provider, known);
  const offer = useFeaturedOffer(provider);
  // Before connecting, the catalog decides whether the app can be connected.
  const notHeld = () => status() === 'available';
  const connectable = () => !notHeld() || offer().connectable;
  // Before connecting, Import connects first; after, the connection must
  // provide what the import reads.
  const importOffered = () =>
    status() === 'available' ||
    (capabilityFor(model(), provider)?.importAvailable ?? false);

  function Actions() {
    return (
      <Show when={known() && connectable()}>
        <Show
          when={provider === 'slack'}
          fallback={
            <Show when={importOffered()}>
              <ImportAction appSlug={provider} name={name()} />
            </Show>
          }
        >
          <SlackImportAction offered={importOffered()} />
        </Show>
        <ConnectAction
          label={
            status() === 'available'
              ? t('settingsIntegrations.connect')
              : t('settingsIntegrations.manage')
          }
          variant={status() === 'available' ? 'connect' : 'neutral'}
          ariaLabel={
            status() === 'available'
              ? t('settingsIntegrations.connectNamed', { name: name() })
              : t('settingsIntegrations.manageNamed', { name: name() })
          }
          onClick={() => view.openProvider(provider)}
        />
      </Show>
    );
  }

  return {
    id: provider,
    get name() {
      return name();
    },
    get kind() {
      return display().kind;
    },
    icon: () => providerIcon(provider),
    get description() {
      return CURATED_AI[provider].outcome;
    },
    get categories() {
      return agentProviderCategories(provider);
    },
    get facts() {
      return connectionFacts({ kind: 'app', name: name() });
    },
    get status() {
      return status();
    },
    get statusLabel() {
      return notHeld() ? offer().statusLabel : undefined;
    },
    get muted() {
      return !connectable();
    },
    notices: (
      <RowNotices
        notices={
          notHeld()
            ? offer().notices
            : (capabilityFor(model(), provider)?.notices ?? [])
        }
        app={name()}
      />
    ),
    // The held connection's source; before connecting, the catalog's word
    // on who connecting it would go through.
    get source() {
      return capabilityFor(model(), provider)?.source ?? offer().source;
    },
    Actions,
  };
}

export function useGranolaItem(): IntegrationItem {
  const granola = createGranolaConnection();
  const offer = useFeaturedOffer(GRANOLA_APP_SLUG);
  // Before connecting, the catalog decides whether Granola can be connected.
  const notHeld = () => granola.status() === 'available';
  const connectable = () => !notHeld() || offer().connectable;
  const startConnect = () =>
    fireAndForget(granola.connect(), 'granola-settings');

  function Actions(row: IntegrationRowHandle) {
    const [confirmDisconnect, setConfirmDisconnect] =
      createSignal<DisconnectConfirm | null>(null);
    return (
      <>
        <Switch>
          <Match when={granola.status() === 'connected'}>
            <ConnectAction
              label={t('settingsIntegrations.disconnectConfirm')}
              ariaLabel={t('settingsIntegrations.disconnectNamed', {
                app: 'Granola',
              })}
              variant="danger"
              onClick={() =>
                setConfirmDisconnect({
                  title: t('settingsIntegrations.disconnectNamed', {
                    app: 'Granola',
                  }),
                  body: t('settingsIntegrations.granolaDisconnect'),
                  onConfirm: () =>
                    fireAndForget(granola.disconnect(), 'granola-settings'),
                })
              }
              disabled={granola.disconnecting()}
            />
          </Match>
          <Match when={granola.status() === 'disabled'}>
            <ConnectAction
              label={t('settingsIntegrations.resume')}
              onClick={startConnect}
              loading={granola.connecting()}
            />
          </Match>
          <Match when={granola.status() === 'needs-reauth'}>
            <ConnectAction
              label={t('settingsIntegrations.reconnect')}
              ariaLabel={t('settingsIntegrations.reconnectNamed', {
                app: 'Granola',
              })}
              onClick={startConnect}
              loading={granola.connecting()}
            />
          </Match>
          <Match when={notHeld() && connectable()}>
            <ConnectAction
              label={t('settingsIntegrations.connect')}
              ariaLabel={t('settingsIntegrations.connectNamed', {
                name: 'Granola',
              })}
              onClick={row.openDetails}
              loading={granola.connecting()}
            />
          </Match>
        </Switch>
        <DisconnectConfirmDialog
          request={confirmDisconnect()}
          onClose={() => setConfirmDisconnect(null)}
        />
      </>
    );
  }

  return {
    id: 'granola',
    name: 'Granola',
    kind: 'native',
    icon: () => (
      <ConnectorIcon
        appSlug={GRANOLA_APP_SLUG}
        iconUrl={GRANOLA_ICON_URL}
        class="size-5"
      />
    ),
    get description() {
      return t('settingsIntegrations.granolaDescription');
    },
    get source() {
      return granola.source() ?? offer().source;
    },
    get categories() {
      return [t('settingsIntegrations.categoryMeetings')];
    },
    get facts() {
      return connectionFacts({ kind: 'granola' });
    },
    get onConnect() {
      return notHeld() && connectable() ? startConnect : undefined;
    },
    get status(): IntegrationStatus {
      return match(granola.status())
        .with('connected', () => 'connected' as const)
        .with('disabled', () => 'disconnected' as const)
        .with('needs-reauth', () => 'attention' as const)
        .with('available', () => 'available' as const)
        .with(undefined, () => 'unknown' as const)
        .exhaustive();
    },
    get muted() {
      return !connectable();
    },
    notices: (
      <RowNotices notices={notHeld() ? offer().notices : []} app="Granola" />
    ),
    get statusLabel() {
      return match(granola.status())
        .with('available', () => offer().statusLabel)
        .with('disabled', () => t('settingsIntegrations.statusPaused'))
        .with('needs-reauth', () =>
          t('settingsIntegrations.statusReconnectRequired')
        )
        .with('connected', () =>
          granola.syncs()
            ? undefined
            : t('settingsIntegrations.statusMeetingsDontSync')
        )
        .otherwise(() => undefined);
    },
    Actions,
  };
}

/** Macro MCP setup for AI apps, and local coding agents when available. */
export function aiAppItems(hosts: IntegrationItemHosts): IntegrationItem[] {
  const items: IntegrationItem[] = [
    {
      id: 'macro-mcp',
      get name() {
        return t('settingsIntegrations.macroMcpName');
      },
      // Macro's own MCP server.
      source: 'macro',
      target: 'Claude Code, Codex, and ChatGPT',
      kind: 'mcp',
      icon: () => <ClaudeIcon />,
      get description() {
        return t('settingsIntegrations.macroMcpDescription');
      },
      get categories() {
        return [t('settingsIntegrations.categoryAiApps')];
      },
      get facts() {
        return connectionFacts({ kind: 'rox-mcp' });
      },
      status: 'setup',
      Actions: () => (
        <ConnectAction
          label={t('settingsIntegrations.setUp')}
          variant="neutral"
          ariaLabel={t('settingsIntegrations.macroMcpSetUpNamed')}
          onClick={hosts.onOpenMacroMcp}
        />
      ),
    },
  ];
  const openLocal = hosts.onOpenLocalAgents;
  if (openLocal) {
    items.push({
      id: 'local-agents',
      get name() {
        return t('settingsIntegrations.localAgentsName');
      },
      // Paired with Macro itself.
      source: 'macro',
      target: 'Coding agents on your computer',
      kind: 'native',
      icon: () => <DesktopIcon />,
      get description() {
        return t('settingsIntegrations.localAgentsDescription');
      },
      get categories() {
        return [t('settingsIntegrations.categoryAiApps')];
      },
      get facts() {
        return connectionFacts({ kind: 'local-agents' });
      },
      status: 'setup',
      Actions: () => (
        <ConnectAction
          label={t('settingsIntegrations.setUp')}
          variant="neutral"
          ariaLabel={t('settingsIntegrations.localAgentsSetUpNamed')}
          onClick={openLocal}
        />
      ),
    });
  }
  return items;
}
