// Web state & SolidJS views for `rox.connector.dingtalk` (D28).

import type {
  ChatCardProps,
  ComponentProps,
  Host,
} from '@macro-inc/extension-sdk';
import { createResource, For, Show } from 'solid-js';

export const ACCOUNT_KEY = 'dingtalk/account';

export interface DingtalkAccountView {
  readonly state:
    | 'unchecked'
    | 'not-installed'
    | 'signed-out'
    | 'unverified'
    | 'connected';
  readonly userName?: string;
  readonly corpName?: string;
}

export interface ScheduleItem {
  readonly id: string;
  readonly summary: string;
  readonly start: string;
  readonly end: string;
}

export interface DingtalkCardResult {
  readonly date?: string;
  readonly events?: readonly ScheduleItem[];
  readonly errorKey?: string;
}

export async function loadDingtalkAccount(
  host: Host
): Promise<DingtalkAccountView> {
  return (
    (await host.storage.get<DingtalkAccountView>(ACCOUNT_KEY))?.value ?? {
      state: 'unchecked',
    }
  );
}

export async function clearDingtalkData(host: Host): Promise<void> {
  const keys = await host.storage.list({ prefix: 'dingtalk/' });
  for (const k of keys) await host.storage.delete(k);
}

export function ResultCard(props: ChatCardProps<DingtalkCardResult>) {
  return (
    <section
      data-testid="dingtalk-result-card"
      aria-label={props.host.ui.t('card_name')}
    >
      <Show when={props.result?.errorKey}>
        {(key) => <p role="alert">{props.host.ui.t(key())}</p>}
      </Show>
      <Show when={props.result?.date}>{(d) => <h3>{d()}</h3>}</Show>
      <ul>
        <For each={props.result?.events ?? []}>
          {(e) => (
            <li>
              <strong>{e.summary}</strong> ({e.start} — {e.end})
            </li>
          )}
        </For>
      </ul>
    </section>
  );
}

export function AccountSettingsPage(props: ComponentProps) {
  const [account] = createResource(() => loadDingtalkAccount(props.host));
  return (
    <section
      data-testid="dingtalk-account-settings"
      aria-label={props.host.ui.t('account_title')}
    >
      <h2>{props.host.ui.t('account_title')}</h2>
      <p data-testid="dingtalk-state">
        {account()?.state === 'connected'
          ? props.host.ui.t('status_connected')
          : account()?.state === 'not-installed'
            ? props.host.ui.t('error_cli_missing')
            : props.host.ui.t('status_disconnected')}
      </p>
      <p>{props.host.ui.t('help_admin')}</p>
      <p>{props.host.ui.t('help_shared')}</p>
    </section>
  );
}
