// SolidJS UI contributions for `rox.agent-browser` (B01).
import type { ChatCardProps, ComponentProps } from '@macro-inc/extension-sdk';
import { createSignal, type JSX, Show } from 'solid-js';
import {
  type BrowserCardResult,
  type BrowserControlState,
  markSessionControl,
  parseAllowedHosts,
  safePreviewSrc,
} from './model';

export function BrowserPreviewCard(
  props: ChatCardProps<BrowserCardResult>
): JSX.Element {
  const [control, setControl] = createSignal<BrowserControlState>(
    props.result?.control ?? 'agent'
  );
  const frame = () => props.result?.frame;
  const src = () => safePreviewSrc(frame());
  const sessionId = () => props.result?.browserSessionId;

  const badgeKey = () => {
    if (control() === 'revoked') return 'state_revoked';
    if (props.result?.state === 'closed' || props.result?.state === 'stopped')
      return 'state_ended';
    return src() ? 'state_live' : 'state_unavailable';
  };

  const handleRevoke = async () => {
    const id = sessionId();
    if (id) await markSessionControl(props.host, id, 'revoked');
    setControl('revoked');
    props.host.ui.toast('ui_revoked_notice');
  };

  const handleTakeOver = async () => {
    const id = sessionId();
    if (id) await markSessionControl(props.host, id, 'user');
    setControl('user');
    props.host.ui.toast('ui_takeover_notice');
  };

  return (
    <div
      class="flex flex-col gap-2 rounded border border-edge p-3"
      data-testid="agent-browser-card"
    >
      <div class="flex items-center justify-between gap-2 text-xs">
        <span class="font-medium" data-testid="browser-state-badge">
          {props.host.ui.t(badgeKey())}
        </span>
        <span class="truncate text-ink-muted" data-testid="browser-url">
          {frame()?.url ?? props.result?.url ?? ''}
        </span>
        <Show when={frame()}>
          {(f) => (
            <span class="text-ink-muted">
              {props.host.ui.t('ui_frame_sequence', { seq: f().sequence })}
            </span>
          )}
        </Show>
      </div>
      <Show
        when={src()}
        fallback={
          <p class="text-xs text-ink-muted">{props.host.ui.t('ui_no_frame')}</p>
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
      <Show when={control() === 'revoked'}>
        <p class="text-xs text-danger" data-testid="browser-revoked-banner">
          {props.host.ui.t('ui_revoked_notice')}
        </p>
      </Show>
      <div class="flex items-center gap-2">
        <button
          type="button"
          class="rounded border border-edge px-2 py-1 text-xs"
          disabled={control() !== 'agent'}
          onClick={async () => {
            await handleTakeOver();
          }}
          data-testid="btn-take-over"
        >
          {props.host.ui.t('action_take_over')}
        </button>
        <button
          type="button"
          class="rounded border border-danger px-2 py-1 text-xs text-danger"
          disabled={control() === 'revoked'}
          onClick={async () => {
            await handleRevoke();
          }}
          data-testid="btn-revoke-control"
        >
          {props.host.ui.t('action_revoke')}
        </button>
      </div>
    </div>
  );
}

export function SettingsPage(props: ComponentProps): JSX.Element {
  const hosts = () =>
    parseAllowedHosts(String(props.host.settings.get('allowed-hosts') ?? ''));
  return (
    <div
      class="flex flex-col gap-2 text-sm"
      data-testid="agent-browser-settings"
    >
      <h3 class="font-medium">{props.host.ui.t('panel_settings')}</h3>
      <p class="text-xs text-ink-muted">
        {props.host.ui.t('setting_allowed_hosts_help')}
      </p>
      <div class="text-xs" data-testid="allowed-hosts-list">
        {hosts().join(', ')}
      </div>
    </div>
  );
}
