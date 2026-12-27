// SolidJS UI components for `rox.computer-control` (D24).

import type { ChatCardProps, ComponentProps } from '@rox-one/extension-sdk';
import {
  Badge,
  Button,
  Card,
  EmptyStatePanel,
  Input,
  Panel,
  Surface,
} from '@rox-one/extension-sdk/ui';
import {
  createEffect,
  createMemo,
  createSignal,
  For,
  type JSX,
  Show,
} from 'solid-js';
import {
  type AuditLogEntry,
  classifyOwnerProtection,
  countHardDeniedWindows,
  filterPickableWindows,
  loadAllowlist,
  loadAuditLog,
  parseExtraProtectedApps,
  revokeActiveLease,
  safeWindowSnapshotSrc,
  saveAllowlist,
  type WindowCandidate,
  type WindowCapturePreview,
} from './model';

export interface WindowRequestResult {
  readonly windows?: readonly WindowCandidate[];
  readonly selectedWindowId?: string;
  readonly errorCode?: string;
  readonly mode?: 'simulated' | 'real-runtime';
  readonly capture?: WindowCapturePreview;
  readonly auditLog?: readonly AuditLogEntry[];
  readonly allowlist?: readonly string[];
}

export interface WindowPickAnswer {
  readonly windowId: string;
  readonly leaseMinutes: number;
}

function HardDenyBadges(props: {
  t: (key: string, params?: Record<string, string | number>) => string;
  extraCount: number;
  excludedCount?: number;
}): JSX.Element {
  return (
    <div
      class="flex flex-col gap-1.5 rounded-md border border-edge-muted bg-panel p-2"
      data-testid="hard-deny-badges"
    >
      <div class="text-xs font-medium text-ink">
        {props.t('deny_section_title')}
      </div>
      <div class="flex flex-wrap gap-1.5">
        <Badge
          size="xs"
          variant="outline"
          class="border-failure/40 bg-failure-bg text-failure-ink"
          data-testid="deny-badge-passwords"
        >
          {props.t('deny_badge_password_managers')}
        </Badge>
        <Badge
          size="xs"
          variant="outline"
          class="border-failure/40 bg-failure-bg text-failure-ink"
          data-testid="deny-badge-login"
        >
          {props.t('deny_badge_login_keychain')}
        </Badge>
        <Badge
          size="xs"
          variant="outline"
          class="border-failure/40 bg-failure-bg text-failure-ink"
          data-testid="deny-badge-consent"
        >
          {props.t('deny_badge_consent_prompts')}
        </Badge>
        <Show when={props.extraCount > 0}>
          <Badge
            size="xs"
            variant="outline"
            class="border-warning/40 bg-warning-bg text-warning-ink"
            data-testid="deny-badge-extra"
          >
            {props.t('deny_badge_extra_blocked', { count: props.extraCount })}
          </Badge>
        </Show>
        <Show when={(props.excludedCount ?? 0) > 0}>
          <Badge
            size="xs"
            variant="secondary"
            data-testid="deny-excluded-count"
          >
            {props.t('deny_excluded_count', {
              count: props.excludedCount ?? 0,
            })}
          </Badge>
        </Show>
      </div>
    </div>
  );
}

function AuditLogSection(props: {
  t: (key: string, params?: Record<string, string | number>) => string;
  entries: readonly AuditLogEntry[];
}): JSX.Element {
  return (
    <div class="flex flex-col gap-1.5" data-testid="cua-audit-log">
      <div class="text-xs font-medium text-ink">{props.t('audit_title')}</div>
      <Show
        when={props.entries.length > 0}
        fallback={
          <p class="text-xs text-ink-muted">{props.t('audit_empty')}</p>
        }
      >
        <div class="flex flex-col gap-1">
          <For each={props.entries}>
            {(entry) => (
              <div class="flex items-center justify-between gap-2 rounded-md border border-edge-muted bg-panel px-2 py-1 text-xs">
                <div class="flex min-w-0 items-center gap-2">
                  <span class="shrink-0 font-mono text-ink-muted">
                    {entry.operationId}
                  </span>
                  <span class="truncate text-ink">{entry.action}</span>
                </div>
                <div class="flex shrink-0 items-center gap-1.5">
                  <Badge
                    size="xs"
                    variant={
                      entry.outcome === 'denied' ? 'outline' : 'secondary'
                    }
                    class={
                      entry.outcome === 'denied'
                        ? 'border-failure/40 bg-failure-bg text-failure-ink'
                        : undefined
                    }
                  >
                    {entry.outcome}
                  </Badge>
                  <span class="text-ink-muted">{entry.detailCode}</span>
                </div>
              </div>
            )}
          </For>
        </div>
      </Show>
    </div>
  );
}

export function WindowRequestCard(
  props: ChatCardProps<WindowRequestResult, WindowPickAnswer>
): JSX.Element {
  const extraApps = createMemo(() =>
    parseExtraProtectedApps(
      props.host.settings.get<string>('extra-protected-apps') ?? ''
    )
  );
  const allCandidates = () => props.result?.windows ?? [];
  const pickable = createMemo(() =>
    filterPickableWindows(
      allCandidates(),
      extraApps(),
      props.result?.allowlist ?? []
    )
  );
  const excludedCount = createMemo(() =>
    countHardDeniedWindows(allCandidates(), extraApps())
  );
  const snapshotSrc = createMemo(() =>
    safeWindowSnapshotSrc(props.result?.capture)
  );

  const [selected, setSelected] = createSignal<string>(
    props.result?.selectedWindowId ?? ''
  );
  const [submitted, setSubmitted] = createSignal(false);

  const onConfirm = async () => {
    const windowId = selected();
    if (!windowId || submitted() || !props.submit) return;
    setSubmitted(true);
    const leaseMinutes = Number(
      props.host.settings.get<number>('lease-minutes') ?? 15
    );
    await props.submit({ windowId, leaseMinutes });
  };

  return (
    <Card
      variant="filled"
      class="w-full overflow-hidden border border-edge"
      data-testid="computer-control-card"
      aria-label={props.host.ui.t('picker_title')}
    >
      <Card.Header class="flex flex-row items-center justify-between gap-2 border-b border-edge-muted">
        <span class="text-sm font-medium text-ink">
          {props.host.ui.t('picker_title')}
        </span>
        <Show when={props.result?.mode}>
          {(mode) => (
            <Badge
              size="xs"
              variant={mode() === 'real-runtime' ? 'success' : 'secondary'}
              data-testid="cua-mode-badge"
            >
              {mode() === 'real-runtime'
                ? props.host.ui.t('badge_mode_real')
                : props.host.ui.t('badge_mode_simulated')}
            </Badge>
          )}
        </Show>
      </Card.Header>

      <Card.Media class="border-b border-edge-muted bg-panel p-2">
        <Show
          when={snapshotSrc()}
          fallback={
            <Surface
              class="flex min-h-20 items-center justify-center rounded-lg border border-dashed border-edge-muted bg-surface p-3 text-xs text-ink-muted"
              data-testid="cua-preview-placeholder"
            >
              {props.host.ui.t('preview_placeholder')}
            </Surface>
          }
        >
          {(src) => (
            <img
              src={src()}
              alt={props.host.ui.t('preview_alt')}
              class="max-h-60 w-full rounded object-contain"
              data-testid="cua-preview-img"
            />
          )}
        </Show>
      </Card.Media>

      <Card.Body class="flex flex-col gap-3">
        <Show when={props.result?.errorCode}>
          {(code) => (
            <p
              role="alert"
              class="rounded-md border border-failure/40 bg-failure-bg px-2.5 py-1.5 text-xs text-failure-ink"
              data-testid="cua-error-banner"
            >
              {props.host.ui.t(`error_${code().toLowerCase()}`)}
            </p>
          )}
        </Show>

        <HardDenyBadges
          t={props.host.ui.t}
          extraCount={extraApps().length}
          excludedCount={excludedCount()}
        />

        <div class="flex flex-col gap-1.5" data-testid="cua-window-list">
          <Show
            when={pickable().length > 0}
            fallback={
              <EmptyStatePanel
                centered
                title={props.host.ui.t('picker_empty')}
                class="py-3"
              />
            }
          >
            <For each={pickable()}>
              {(win) => (
                <Button
                  size="sm"
                  variant={selected() === win.id ? 'primary' : 'outline'}
                  disabled={submitted()}
                  aria-pressed={selected() === win.id}
                  class="w-full justify-between"
                  onClick={() => setSelected(win.id)}
                  data-testid={`cua-win-${win.id}`}
                >
                  <span class="truncate">{win.title}</span>
                  <Badge size="xs" variant="success">
                    {props.host.ui.t('badge_allowed')}
                  </Badge>
                </Button>
              )}
            </For>
          </Show>
        </div>

        <Show when={(props.result?.auditLog?.length ?? 0) > 0}>
          <AuditLogSection
            t={props.host.ui.t}
            entries={props.result?.auditLog ?? []}
          />
        </Show>
      </Card.Body>

      <Card.Footer class="flex flex-col items-stretch gap-2">
        <div class="flex items-center justify-between gap-2">
          <span class="text-xs text-ink-muted">
            {props.host.ui.t('help_undo')}
          </span>
          <Button
            size="sm"
            variant="primary"
            disabled={
              submitted() || selected() === '' || pickable().length === 0
            }
            onClick={async () => {
              await onConfirm();
            }}
            data-testid="btn-grant-window"
          >
            {props.host.ui.t('action_grant_window')}
          </Button>
        </div>
      </Card.Footer>
    </Card>
  );
}

export function SettingsPage(props: ComponentProps): JSX.Element {
  const [revokedGen, setRevokedGen] = createSignal<number | null>(null);
  const [allowlist, setAllowlist] = createSignal<string[]>([]);
  const [draftApp, setDraftApp] = createSignal('');
  const [allowlistErrorKey, setAllowlistErrorKey] = createSignal<
    string | undefined
  >(undefined);
  const [auditEntries, setAuditEntries] = createSignal<AuditLogEntry[]>([]);

  const extraApps = createMemo(() =>
    parseExtraProtectedApps(
      props.host.settings.get<string>('extra-protected-apps') ?? ''
    )
  );
  const hasPermission = () => props.host.permissions.has('computer.control');

  createEffect(() => {
    loadAllowlist(props.host)
      .then((list) => {
        if (!props.host.context.signal.aborted) setAllowlist(list);
      })
      .catch(() => {});
    loadAuditLog(props.host)
      .then((entries) => {
        if (!props.host.context.signal.aborted) setAuditEntries(entries);
      })
      .catch(() => {});
  });

  const onRevoke = async () => {
    const gen = await revokeActiveLease(props.host);
    setRevokedGen(gen);
  };

  const onAddAllowlist = async () => {
    setAllowlistErrorKey(undefined);
    const trimmed = draftApp().trim();
    if (!trimmed) return;
    if (!classifyOwnerProtection(trimmed, extraApps()).allowed) {
      setAllowlistErrorKey('allowlist_denied_error');
      return;
    }
    const next = await saveAllowlist(props.host, [...allowlist(), trimmed]);
    setAllowlist(next);
    setDraftApp('');
  };

  const onRemoveAllowlist = async (entry: string) => {
    const next = await saveAllowlist(
      props.host,
      allowlist().filter((item) => item !== entry)
    );
    setAllowlist(next);
  };

  return (
    <Panel
      class="gap-3"
      data-testid="computer-control-settings"
      aria-label={props.host.ui.t('panel_settings')}
    >
      <Panel.Header class="justify-between gap-2">
        <span class="text-sm font-medium text-ink">
          {props.host.ui.t('card_name')}
        </span>
        <Badge
          size="xs"
          variant={hasPermission() ? 'success' : 'outline'}
          class={
            hasPermission()
              ? undefined
              : 'border-failure/40 bg-failure-bg text-failure-ink'
          }
          data-testid="permission-state"
        >
          {hasPermission()
            ? props.host.ui.t('status_ready')
            : props.host.ui.t('error_lease_revoked')}
        </Badge>
      </Panel.Header>

      <Panel.Body class="flex flex-col gap-3 p-3">
        <p class="text-xs text-ink-muted">
          {props.host.ui.t('card_description')}
        </p>

        <HardDenyBadges t={props.host.ui.t} extraCount={extraApps().length} />

        <Card variant="outlined">
          <Card.Body class="flex flex-col gap-2">
            <div class="text-xs font-medium text-ink">
              {props.host.ui.t('allowlist_title')}
            </div>
            <p class="text-xs text-ink-muted">
              {props.host.ui.t('allowlist_help')}
            </p>
            <div class="flex items-center gap-2">
              <Input
                size="sm"
                value={draftApp()}
                placeholder={props.host.ui.t('allowlist_placeholder')}
                aria-label={props.host.ui.t('allowlist_title')}
                onInput={(event: Event) =>
                  setDraftApp((event.currentTarget as HTMLInputElement).value)
                }
                data-testid="cua-allowlist-input"
              />
              <Button
                size="sm"
                variant="secondary"
                disabled={draftApp().trim().length === 0}
                onClick={async () => {
                  await onAddAllowlist();
                }}
                data-testid="btn-add-allowlist"
              >
                {props.host.ui.t('allowlist_add')}
              </Button>
            </div>
            <Show when={allowlistErrorKey()}>
              {(key) => (
                <p
                  role="alert"
                  class="text-xs text-failure-ink"
                  data-testid="cua-allowlist-error"
                >
                  {props.host.ui.t(key())}
                </p>
              )}
            </Show>
            <Show
              when={allowlist().length > 0}
              fallback={
                <p class="text-xs text-ink-muted">
                  {props.host.ui.t('allowlist_empty')}
                </p>
              }
            >
              <div
                class="flex flex-wrap gap-1.5"
                data-testid="cua-allowlist-items"
              >
                <For each={allowlist()}>
                  {(entry) => (
                    <div class="flex items-center gap-1">
                      <Badge size="xs" variant="secondary">
                        {entry}
                      </Badge>
                      <Button
                        size="xs"
                        variant="ghost"
                        onClick={async () => {
                          await onRemoveAllowlist(entry);
                        }}
                      >
                        {props.host.ui.t('allowlist_remove')}
                      </Button>
                    </div>
                  )}
                </For>
              </div>
            </Show>
          </Card.Body>
        </Card>

        <Card variant="outlined">
          <Card.Body>
            <AuditLogSection t={props.host.ui.t} entries={auditEntries()} />
          </Card.Body>
        </Card>

        <Show when={revokedGen() !== null}>
          <p
            role="alert"
            class="rounded-md border border-failure/40 bg-failure-bg px-2.5 py-1.5 text-xs text-failure-ink"
            data-testid="revoked-banner"
          >
            {props.host.ui.t('error_lease_revoked')}
          </p>
        </Show>

        <div class="flex items-center justify-between gap-2">
          <span class="text-xs text-ink-muted">
            {props.host.ui.t('help_undo')}
          </span>
          <Button
            size="sm"
            variant="danger"
            onClick={async () => {
              await onRevoke();
            }}
            data-testid="btn-settings-revoke"
          >
            {props.host.ui.t('action_revoke')}
          </Button>
        </div>
      </Panel.Body>
    </Panel>
  );
}
