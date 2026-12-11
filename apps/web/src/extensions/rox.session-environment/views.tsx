// SolidJS UI contributions for `rox.session-environment` (D04).
import type { ComponentProps } from '@macro-inc/extension-sdk';
import { createResource, type JSX, Show } from 'solid-js';
import { loadEnvironment, parseHostAllowlist } from './model';

export function EnvironmentPanel(props: ComponentProps): JSX.Element {
  const sessionId = () =>
    props.target?.type === 'agent-session' ? props.target.id : undefined;
  const [selection] = createResource(sessionId, (id) =>
    loadEnvironment(props.host, id)
  );

  const statusKey = () => {
    const st = selection()?.status;
    if (st === 'disconnected') return 'ui_status_disconnected';
    if (st === 'revoked') return 'ui_status_revoked';
    return 'ui_status_connected';
  };

  return (
    <div class="flex flex-col gap-1 text-xs" data-testid="session-env-panel">
      <Show
        when={selection()}
        fallback={
          <span data-testid="env-local-fallback">
            {props.host.ui.t('label_local_machine')}
          </span>
        }
      >
        {(sel) => (
          <>
            <div data-testid="env-host">
              {props.host.ui.t('ui_host', { host: sel().hostAlias })}
            </div>
            <div data-testid="env-cwd">
              {props.host.ui.t('ui_cwd', { cwd: sel().remoteCwd })}
            </div>
            <div data-testid="env-status">{props.host.ui.t(statusKey())}</div>
            <Show when={sel().status === 'disconnected'}>
              <p class="text-danger" data-testid="env-disconnect-banner">
                {props.host.ui.t('error_unreachable', {
                  host: sel().hostAlias,
                })}
              </p>
            </Show>
          </>
        )}
      </Show>
    </div>
  );
}

export function HostsSettingsPage(props: ComponentProps): JSX.Element {
  const hosts = () =>
    parseHostAllowlist(String(props.host.settings.get('allowed-hosts') ?? ''));
  return (
    <div class="flex flex-col gap-2 text-sm" data-testid="session-env-settings">
      <h3 class="font-medium">{props.host.ui.t('panel_settings')}</h3>
      <p class="text-xs text-ink-muted">
        {props.host.ui.t('setting_hosts_help')}
      </p>
      <div class="text-xs" data-testid="ssh-hosts-list">
        {hosts().length > 0
          ? hosts().join(', ')
          : props.host.ui.t('diag_no_hosts')}
      </div>
    </div>
  );
}
