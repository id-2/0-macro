// SolidJS UI components for `rox.computer-control` (D24).

import type { ChatCardProps, ComponentProps } from '@macro-inc/extension-sdk';
import { createSignal, For, Show } from 'solid-js';
import {
  filterPickableWindows,
  parseExtraProtectedApps,
  revokeActiveLease,
  type WindowCandidate,
} from './model';

export interface WindowRequestResult {
  readonly windows?: readonly WindowCandidate[];
  readonly selectedWindowId?: string;
  readonly errorCode?: string;
  readonly mode?: 'simulated' | 'real-runtime';
}

export interface WindowPickAnswer {
  readonly windowId: string;
  readonly leaseMinutes: number;
}

export function WindowRequestCard(
  props: ChatCardProps<WindowRequestResult, WindowPickAnswer>
) {
  const extraRaw = () =>
    props.host.settings.get<string>('extra-protected-apps') ?? '';
  const pickable = () =>
    filterPickableWindows(
      props.result?.windows ?? [],
      parseExtraProtectedApps(extraRaw())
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
    <section
      data-testid="computer-control-card"
      aria-label={props.host.ui.t('picker_title')}
    >
      <h3>{props.host.ui.t('picker_title')}</h3>
      <Show when={props.result?.errorCode}>
        {(code) => (
          <p role="alert">{props.host.ui.t(`error_${code().toLowerCase()}`)}</p>
        )}
      </Show>
      <Show
        when={pickable().length > 0}
        fallback={<p>{props.host.ui.t('picker_empty')}</p>}
      >
        <ul>
          <For each={pickable()}>
            {(win) => (
              <li>
                <label>
                  <input
                    type="radio"
                    name={`cua-win-${props.callId}`}
                    value={win.id}
                    checked={selected() === win.id}
                    disabled={submitted()}
                    onChange={() => setSelected(win.id)}
                  />
                  <span>{win.title}</span>
                </label>
              </li>
            )}
          </For>
        </ul>
        <button
          type="button"
          disabled={submitted() || selected() === ''}
          onClick={async () => {
            await onConfirm();
          }}
        >
          {props.host.ui.t('action_grant_window')}
        </button>
      </Show>
      <p>{props.host.ui.t('help_undo')}</p>
    </section>
  );
}

export function SettingsPage(props: ComponentProps) {
  const [revokedGen, setRevokedGen] = createSignal<number | null>(null);
  const hasPermission = () => props.host.permissions.has('computer.control');

  const onRevoke = async () => {
    const gen = await revokeActiveLease(props.host);
    setRevokedGen(gen);
  };

  return (
    <section
      data-testid="computer-control-settings"
      aria-label={props.host.ui.t('panel_settings')}
    >
      <h2>{props.host.ui.t('card_name')}</h2>
      <p>{props.host.ui.t('card_description')}</p>
      <p data-testid="permission-state">
        {hasPermission()
          ? props.host.ui.t('status_ready')
          : props.host.ui.t('error_lease_revoked')}
      </p>
      <button
        type="button"
        onClick={async () => {
          await onRevoke();
        }}
      >
        {props.host.ui.t('action_revoke')}
      </button>
      <Show when={revokedGen() !== null}>
        <p data-testid="revoked-banner">
          {props.host.ui.t('error_lease_revoked')}
        </p>
      </Show>
      <p>{props.host.ui.t('help_undo')}</p>
    </section>
  );
}
