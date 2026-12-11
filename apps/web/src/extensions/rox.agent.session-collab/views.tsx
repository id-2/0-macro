// SolidJS views for `rox.agent.session-collab` (D14):
// - CollabPanel: share management (view/write tier, allowFork switch, revoke, audit list)
// - SettingsPage: default tier, allow-fork default, TTL, max shares, and permission health

import type { ComponentProps } from '@macro-inc/extension-sdk';
import {
  createResource,
  createSignal,
  For,
  type JSX,
  onCleanup,
  Show,
} from 'solid-js';
import {
  type AccessTier,
  grantShare,
  listAudit,
  listShares,
  revokeShare,
} from './model';
import { subscribeRefresh } from './refresh';

export interface CollabPanelProps extends ComponentProps {
  readonly currentUserId?: string;
}

export function CollabPanel(props: CollabPanelProps): JSX.Element {
  const sessionId = () =>
    props.target?.type === 'agent-session' ? props.target.id : undefined;
  const ownerId = () => props.currentUserId ?? 'owner';
  const [grantee, setGrantee] = createSignal('');
  const [tier, setTier] = createSignal<AccessTier>(
    (props.host.settings.get<string>('default-tier') as
      | AccessTier
      | undefined) ?? 'view'
  );
  const [allowFork, setAllowFork] = createSignal<boolean>(
    props.host.settings.get<boolean>('allow-fork-by-default') ?? false
  );

  const [shares, { refetch: refetchShares }] = createResource(sessionId, (id) =>
    listShares(props.host, id)
  );
  const [audit, { refetch: refetchAudit }] = createResource(sessionId, (id) =>
    listAudit(props.host, id)
  );

  onCleanup(
    subscribeRefresh(async (id) => {
      if (id === sessionId()) {
        await Promise.all([refetchShares(), refetchAudit()]);
      }
    })
  );

  async function handleGrant(): Promise<void> {
    const id = sessionId();
    const user = grantee().trim();
    if (!id || user.length === 0) return;
    await grantShare(props.host, {
      sessionId: id,
      ownerUserId: ownerId(),
      granteeUserId: user,
      tier: tier(),
      allowFork: allowFork(),
    });
    setGrantee('');
    await Promise.all([refetchShares(), refetchAudit()]);
  }

  async function handleRevoke(user: string): Promise<void> {
    const id = sessionId();
    if (!id) return;
    await revokeShare(props.host, id, ownerId(), user);
    await Promise.all([refetchShares(), refetchAudit()]);
  }

  return (
    <div
      class="flex flex-col gap-3 p-3 text-sm"
      data-testid="session-collab-panel"
    >
      <Show
        when={sessionId()}
        fallback={
          <p class="text-xs">{props.host.ui.t('ui_open_session_first')}</p>
        }
      >
        <div class="flex flex-col gap-2 rounded border border-edge p-2">
          <input
            type="text"
            class="rounded border border-edge px-2 py-1"
            aria-label={props.host.ui.t('ui_user_aria')}
            placeholder={props.host.ui.t('ui_user_placeholder')}
            value={grantee()}
            onInput={(e) => setGrantee(e.currentTarget.value)}
          />
          <div class="flex items-center gap-2">
            <select
              class="rounded border border-edge px-2 py-1 text-xs"
              aria-label={props.host.ui.t('setting_default-tier_label')}
              value={tier()}
              onChange={(e) => setTier(e.currentTarget.value as AccessTier)}
            >
              <option value="view">{props.host.ui.t('tier_view')}</option>
              <option value="write">{props.host.ui.t('tier_write')}</option>
            </select>
            <label class="flex items-center gap-1 text-xs">
              <input
                type="checkbox"
                checked={allowFork()}
                onChange={(e) => setAllowFork(e.currentTarget.checked)}
              />
              {props.host.ui.t('switch_fork')}
            </label>
          </div>
          <button
            type="button"
            class="self-start rounded bg-accent px-3 py-1 text-xs text-accent-contrast"
            onClick={async () => {
              await handleGrant();
            }}
          >
            {props.host.ui.t('action_grant')}
          </button>
        </div>

        <section
          class="flex flex-col gap-1"
          data-testid="session-collab-shares"
        >
          <h4 class="text-xs font-medium">
            {props.host.ui.t('ui_shares_heading')}
          </h4>
          <Show
            when={
              (shares() ?? []).filter((s) => s.revokedAt === undefined).length >
              0
            }
            fallback={
              <p class="text-xs text-ink-muted">
                {props.host.ui.t('ui_no_shares')}
              </p>
            }
          >
            <ul class="flex flex-col gap-1">
              <For
                each={(shares() ?? []).filter((s) => s.revokedAt === undefined)}
              >
                {(share) => (
                  <li class="flex items-center justify-between gap-2 rounded border border-edge px-2 py-1 text-xs">
                    <span>
                      {share.granteeUserId} ·{' '}
                      {props.host.ui.t(
                        share.tier === 'write' ? 'tier_write' : 'tier_view'
                      )}{' '}
                      ·{' '}
                      {props.host.ui.t(
                        share.allowFork
                          ? 'ui_fork_allowed_badge'
                          : 'ui_fork_blocked_badge'
                      )}
                    </span>
                    <button
                      type="button"
                      class="underline"
                      onClick={async () => {
                        await handleRevoke(share.granteeUserId);
                      }}
                    >
                      {props.host.ui.t('action_revoke')}
                    </button>
                  </li>
                )}
              </For>
            </ul>
          </Show>
        </section>

        <section class="flex flex-col gap-1" data-testid="session-collab-audit">
          <h4 class="text-xs font-medium">
            {props.host.ui.t('ui_audit_heading')}
          </h4>
          <Show
            when={(audit() ?? []).length > 0}
            fallback={
              <p class="text-xs text-ink-muted">
                {props.host.ui.t('ui_no_audit')}
              </p>
            }
          >
            <ul class="flex flex-col gap-0.5 text-xs text-ink-muted">
              <For each={audit()}>
                {(row) => (
                  <li>
                    #{row.seq} {row.action} ({row.actorUserId} →{' '}
                    {row.targetUserId})
                  </li>
                )}
              </For>
            </ul>
          </Show>
        </section>
      </Show>
    </div>
  );
}

export function SettingsPage(props: ComponentProps): JSX.Element {
  const defaultTier = () =>
    props.host.settings.get<string>('default-tier') ?? 'view';
  const ttl = () => props.host.settings.get<number>('share-ttl-hours') ?? 0;
  const maxShares = () =>
    props.host.settings.get<number>('max-active-shares') ?? 20;
  const ok = () =>
    props.host.permissions.has('sessions.read') &&
    props.host.permissions.has('sessions.write') &&
    props.host.permissions.has('sessions.start');

  return (
    <div
      class="flex flex-col gap-2 text-sm"
      data-testid="session-collab-settings"
    >
      <span>
        {props.host.ui.t('setting_default-tier_label')}: {defaultTier()}
      </span>
      <span class="text-xs text-ink-muted">
        {props.host.ui.t('setting_share-ttl-hours_label')}: {ttl()}
      </span>
      <span class="text-xs text-ink-muted">
        {props.host.ui.t('setting_max-active-shares_label')}: {maxShares()}
      </span>
      <Show
        when={ok()}
        fallback={
          <span role="alert" class="text-xs">
            {props.host.ui.t('error_permission_denied')}
          </span>
        }
      >
        <span class="text-xs text-ink-muted">
          {props.host.ui.t('ui_diag_ok')}
        </span>
      </Show>
    </div>
  );
}
