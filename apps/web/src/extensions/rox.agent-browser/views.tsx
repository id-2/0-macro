// SolidJS UI contributions for `rox.agent-browser` (B01).
import type {
  ChatCardProps,
  ComponentProps,
  SlotProps,
} from '@rox-one/extension-sdk';
import {
  Badge,
  Button,
  Card,
  EmptyStatePanel,
  Input,
  Panel,
  Surface,
  ToggleSwitch,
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
  type BrowserCardResult,
  type BrowserControlState,
  type BrowserSessionRecord,
  isAllowedBrowserUrl,
  listActiveBrowserSessions,
  markSessionControl,
  parseAllowedHosts,
  queueBrowserAction,
  revokeAllSessions,
  safePreviewSrc,
} from './model';

export function BrowserPreviewCard(
  props: ChatCardProps<BrowserCardResult>
): JSX.Element {
  const [control, setControl] = createSignal<BrowserControlState>(
    props.result?.control ?? 'agent'
  );
  const [selectedRef, setSelectedRef] = createSignal<string>(
    props.result?.refs?.[0]?.refId ?? ''
  );
  const [navigateUrl, setNavigateUrl] = createSignal<string>(
    props.result?.frame?.url ?? props.result?.url ?? ''
  );
  const [fillValue, setFillValue] = createSignal<string>('');
  const [actionErrorKey, setActionErrorKey] = createSignal<string | undefined>(
    props.result?.errorKey
  );
  const [statusNotice, setStatusNotice] = createSignal<string | undefined>(
    undefined
  );

  const frame = () => props.result?.frame;
  const src = () => safePreviewSrc(frame());
  const sessionId = () => props.result?.browserSessionId;
  const refs = () => props.result?.refs ?? [];
  const allowedHosts = createMemo(() =>
    parseAllowedHosts(String(props.host.settings.get('allowed-hosts') ?? ''))
  );
  const canAct = () =>
    control() === 'agent' &&
    props.result?.state !== 'closed' &&
    props.result?.state !== 'stopped';

  const badgeKey = () => {
    if (control() === 'revoked') return 'state_revoked';
    if (control() === 'user') return 'state_takeover';
    if (props.result?.state === 'closed' || props.result?.state === 'stopped') {
      return 'state_ended';
    }
    return src() ? 'state_live' : 'state_unavailable';
  };

  const badgeVariant = () => {
    if (control() === 'revoked') return 'outline';
    if (control() === 'user') return 'accent';
    if (src() && canAct()) return 'success';
    return 'secondary';
  };

  const handleRevoke = async () => {
    const id = sessionId();
    if (id) await markSessionControl(props.host, id, 'revoked');
    setControl('revoked');
    setActionErrorKey(undefined);
    setStatusNotice(undefined);
    props.host.ui.toast('ui_revoked_notice');
  };

  const handleTakeoverToggle = async (takenOver: boolean) => {
    if (control() === 'revoked') return;
    const next: BrowserControlState = takenOver ? 'user' : 'agent';
    const id = sessionId();
    if (id) await markSessionControl(props.host, id, next);
    setControl(next);
    setActionErrorKey(undefined);
    const toastKey = takenOver
      ? 'ui_takeover_notice'
      : 'ui_agent_resumed_notice';
    setStatusNotice(props.host.ui.t(toastKey));
    props.host.ui.toast(toastKey);
  };

  const runQueuedAction = async (
    action: 'navigate' | 'click' | 'fill',
    payload: { refId?: string; url?: string; value?: string }
  ) => {
    setActionErrorKey(undefined);
    setStatusNotice(undefined);
    if (!canAct()) {
      setActionErrorKey(
        control() === 'revoked'
          ? 'error_control_revoked'
          : 'error_action_blocked'
      );
      return;
    }
    if (action === 'navigate') {
      const checked = isAllowedBrowserUrl(payload.url ?? '', allowedHosts());
      if (!checked.ok) {
        setActionErrorKey(checked.reasonKey);
        return;
      }
    }
    const id = sessionId();
    if (!id) {
      setActionErrorKey('error_executor_unavailable');
      return;
    }
    const res = await queueBrowserAction(
      props.host,
      id,
      {
        action,
        refId: payload.refId,
        url: payload.url,
        value: payload.value,
        requestedAtSecs: Math.floor(Date.now() / 1000),
      },
      allowedHosts()
    );
    if (!res.ok) {
      setActionErrorKey(res.errorKey);
      return;
    }
    setStatusNotice(props.host.ui.t('ui_action_queued', { action }));
  };

  return (
    <Card
      variant="filled"
      class="w-full overflow-hidden border border-edge"
      data-testid="agent-browser-card"
    >
      <Card.Header class="flex flex-row items-center justify-between gap-2 border-b border-edge-muted">
        <div class="flex min-w-0 items-center gap-2">
          <Badge
            size="xs"
            variant={badgeVariant()}
            class={
              control() === 'revoked'
                ? 'border-failure/40 bg-failure-bg text-failure-ink'
                : undefined
            }
            data-testid="browser-state-badge"
          >
            {props.host.ui.t(badgeKey())}
          </Badge>
          <span
            class="truncate text-xs text-ink-muted"
            data-testid="browser-url"
          >
            {frame()?.url ?? props.result?.url ?? ''}
          </span>
        </div>
        <Show when={frame()}>
          {(f) => (
            <span class="shrink-0 text-xs text-ink-muted">
              {props.host.ui.t('ui_frame_sequence', { seq: f().sequence })}
            </span>
          )}
        </Show>
      </Card.Header>

      <Card.Media class="border-b border-edge-muted bg-panel p-2">
        <Show
          when={src()}
          fallback={
            <Surface class="flex min-h-24 items-center justify-center rounded-lg border border-dashed border-edge-muted bg-surface p-4 text-xs text-ink-muted">
              {props.host.ui.t('ui_no_frame')}
            </Surface>
          }
        >
          {(dataUrl) => (
            <img
              src={dataUrl()}
              alt={props.host.ui.t('tool_preview_title')}
              class="max-h-64 w-full rounded object-contain"
              data-testid="browser-preview-img"
            />
          )}
        </Show>
      </Card.Media>

      <Card.Body class="flex flex-col gap-3">
        <Show when={control() === 'revoked'}>
          <p
            role="alert"
            class="rounded-md border border-failure/40 bg-failure-bg px-2.5 py-1.5 text-xs text-failure-ink"
            data-testid="browser-revoked-banner"
          >
            {props.host.ui.t('ui_revoked_notice')}
          </p>
        </Show>

        <Show when={actionErrorKey()}>
          {(key) => (
            <p
              role="alert"
              class="rounded-md border border-failure/40 bg-failure-bg px-2.5 py-1.5 text-xs text-failure-ink"
              data-testid="browser-action-error"
            >
              {props.host.ui.t(key())}
            </p>
          )}
        </Show>

        <Show when={statusNotice()}>
          {(msg) => (
            <p
              role="status"
              class="text-xs text-ink-muted"
              data-testid="browser-status-notice"
            >
              {msg()}
            </p>
          )}
        </Show>

        <div class="flex items-center gap-2">
          <Input
            size="sm"
            value={navigateUrl()}
            disabled={!canAct()}
            placeholder={props.host.ui.t('ui_navigate_placeholder')}
            aria-label={props.host.ui.t('action_navigate')}
            onInput={(event: Event) =>
              setNavigateUrl((event.currentTarget as HTMLInputElement).value)
            }
            data-testid="browser-navigate-input"
          />
          <Button
            size="sm"
            variant="secondary"
            disabled={!canAct() || navigateUrl().trim().length === 0}
            onClick={async () => {
              await runQueuedAction('navigate', { url: navigateUrl() });
            }}
            data-testid="btn-browser-navigate"
          >
            {props.host.ui.t('action_navigate')}
          </Button>
        </div>

        <div class="flex flex-col gap-1.5" data-testid="browser-ref-tree">
          <div class="text-xs font-medium text-ink">
            {props.host.ui.t('ui_refs_heading')}
          </div>
          <Show
            when={refs().length > 0}
            fallback={
              <p class="text-xs text-ink-muted">
                {props.host.ui.t('ui_refs_empty')}
              </p>
            }
          >
            <div class="flex flex-col gap-1">
              <For each={refs()}>
                {(node) => (
                  <div class="flex items-center justify-between gap-2 rounded-md border border-edge-muted bg-panel px-2 py-1 text-xs">
                    <div class="flex min-w-0 items-center gap-2">
                      <Badge size="xs" variant="outline">
                        {node.refId}
                      </Badge>
                      <span class="shrink-0 text-ink-muted">{node.role}</span>
                      <span class="truncate text-ink">{node.name}</span>
                    </div>
                    <Button
                      size="xs"
                      variant={
                        selectedRef() === node.refId ? 'primary' : 'ghost'
                      }
                      disabled={!canAct() || Boolean(node.disabled)}
                      onClick={async () => {
                        setSelectedRef(node.refId);
                        await runQueuedAction('click', { refId: node.refId });
                      }}
                      data-testid={`btn-ref-click-${node.refId}`}
                    >
                      {props.host.ui.t('action_click_ref')}
                    </Button>
                  </div>
                )}
              </For>
            </div>
            <Show when={selectedRef()}>
              {(refId) => (
                <div class="flex items-center gap-2 pt-1">
                  <Input
                    size="sm"
                    value={fillValue()}
                    disabled={!canAct()}
                    placeholder={props.host.ui.t('ui_fill_placeholder', {
                      ref: refId(),
                    })}
                    aria-label={props.host.ui.t('action_fill_ref')}
                    onInput={(event: Event) =>
                      setFillValue(
                        (event.currentTarget as HTMLInputElement).value
                      )
                    }
                    data-testid="browser-fill-input"
                  />
                  <Button
                    size="sm"
                    variant="outline"
                    disabled={!canAct()}
                    onClick={async () => {
                      await runQueuedAction('fill', {
                        refId: refId(),
                        value: fillValue(),
                      });
                    }}
                    data-testid="btn-ref-fill"
                  >
                    {props.host.ui.t('action_fill_ref')}
                  </Button>
                </div>
              )}
            </Show>
          </Show>
        </div>
      </Card.Body>

      <Card.Footer class="flex items-center justify-between gap-2">
        <ToggleSwitch
          size="sm"
          checked={control() === 'user'}
          disabled={control() === 'revoked'}
          label={props.host.ui.t('ui_takeover_toggle')}
          aria-label={props.host.ui.t('ui_takeover_toggle')}
          onChange={(checked: boolean) => {
            void handleTakeoverToggle(checked);
          }}
          data-testid="btn-take-over"
        />
        <Button
          size="sm"
          variant="danger"
          disabled={control() === 'revoked'}
          onClick={async () => {
            await handleRevoke();
          }}
          data-testid="btn-revoke-control"
        >
          {props.host.ui.t('action_revoke')}
        </Button>
      </Card.Footer>
    </Card>
  );
}

export function BrowserToolbarAction(
  props: SlotProps<'browser-toolbar-action'>
): JSX.Element {
  const [activeCount, setActiveCount] = createSignal(0);
  const allowedHosts = createMemo(() =>
    parseAllowedHosts(String(props.host.settings.get('allowed-hosts') ?? ''))
  );
  const urlAllowed = createMemo(() => {
    const target = props.props.targetUrl;
    if (!target) return undefined;
    return isAllowedBrowserUrl(target, allowedHosts()).ok;
  });

  createEffect(() => {
    listActiveBrowserSessions(props.host)
      .then((sessions) => {
        if (!props.host.context.signal.aborted) {
          setActiveCount(sessions.length);
        }
      })
      .catch(() => {});
  });

  return (
    <div class="flex items-center gap-1.5" data-testid="browser-toolbar-action">
      <Show when={urlAllowed() !== undefined}>
        <Badge
          size="xs"
          variant={urlAllowed() ? 'success' : 'outline'}
          class={
            urlAllowed()
              ? undefined
              : 'border-failure/40 bg-failure-bg text-failure-ink'
          }
          data-testid="browser-toolbar-url-badge"
        >
          {urlAllowed()
            ? props.host.ui.t('state_live')
            : props.host.ui.t('error_host_not_allowed')}
        </Badge>
      </Show>
      <Button
        size="xs"
        variant={activeCount() > 0 ? 'danger-ghost' : 'ghost'}
        disabled={activeCount() === 0}
        onClick={async () => {
          await revokeAllSessions(props.host);
          setActiveCount(0);
          props.host.ui.toast('ui_revoked_notice');
        }}
        data-testid="btn-toolbar-revoke-all"
      >
        {props.host.ui.t('action_revoke')}
      </Button>
    </div>
  );
}

export function SettingsPage(props: ComponentProps): JSX.Element {
  const [sessions, setSessions] = createSignal<BrowserSessionRecord[]>([]);
  const hosts = createMemo(() =>
    parseAllowedHosts(String(props.host.settings.get('allowed-hosts') ?? ''))
  );

  const refresh = () => {
    listActiveBrowserSessions(props.host)
      .then((list) => {
        if (!props.host.context.signal.aborted) {
          setSessions(list);
        }
      })
      .catch(() => {});
  };

  createEffect(() => {
    refresh();
  });

  return (
    <Panel class="gap-3" data-testid="agent-browser-settings">
      <Panel.Header class="justify-between gap-2">
        <span class="text-sm font-medium text-ink">
          {props.host.ui.t('panel_settings')}
        </span>
        <Badge
          size="xs"
          variant={
            props.host.permissions.has('computer.control')
              ? 'success'
              : 'outline'
          }
          class={
            props.host.permissions.has('computer.control')
              ? undefined
              : 'border-warning/40 bg-warning-bg text-warning-ink'
          }
        >
          {props.host.permissions.has('computer.control')
            ? props.host.ui.t('state_live')
            : props.host.ui.t('diag_missing_control')}
        </Badge>
      </Panel.Header>
      <Panel.Body class="flex flex-col gap-3 p-3">
        <Card variant="outlined">
          <Card.Body class="flex flex-col gap-2">
            <div class="text-xs font-medium text-ink">
              {props.host.ui.t('setting_allowed_hosts_label')}
            </div>
            <p class="text-xs text-ink-muted">
              {props.host.ui.t('setting_allowed_hosts_help')}
            </p>
            <div
              class="flex flex-wrap gap-1.5"
              data-testid="allowed-hosts-list"
            >
              <For each={hosts()}>
                {(hostName) => (
                  <Badge size="xs" variant="secondary">
                    {hostName}
                  </Badge>
                )}
              </For>
            </div>
            <p class="text-xs text-ink-muted">
              {props.host.ui.t('ui_blocked_schemes_hint')}
            </p>
          </Card.Body>
        </Card>

        <Card variant="outlined">
          <Card.Body class="flex flex-col gap-2">
            <div class="flex items-center justify-between gap-2">
              <span class="text-xs font-medium text-ink">
                {props.host.ui.t('ui_active_sessions', {
                  count: sessions().length,
                })}
              </span>
              <Button
                size="sm"
                variant="danger"
                disabled={sessions().length === 0}
                onClick={async () => {
                  await revokeAllSessions(props.host);
                  setSessions([]);
                  props.host.ui.toast('ui_revoked_notice');
                }}
                data-testid="btn-settings-revoke-all"
              >
                {props.host.ui.t('command_revoke_all')}
              </Button>
            </div>
            <Show
              when={sessions().length > 0}
              fallback={
                <EmptyStatePanel
                  centered
                  title={props.host.ui.t('ui_no_active_sessions')}
                  class="py-4"
                />
              }
            >
              <div class="flex flex-col gap-1">
                <For each={sessions()}>
                  {(sess) => (
                    <div class="flex items-center justify-between gap-2 rounded-md border border-edge-muted px-2 py-1 text-xs">
                      <span class="truncate text-ink">{sess.currentUrl}</span>
                      <Badge size="xs" variant="outline">
                        {sess.control}
                      </Badge>
                    </div>
                  )}
                </For>
              </div>
            </Show>
          </Card.Body>
        </Card>
      </Panel.Body>
    </Panel>
  );
}
