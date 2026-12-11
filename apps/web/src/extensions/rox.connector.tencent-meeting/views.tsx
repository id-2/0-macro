// Web state & SolidJS views for `rox.connector.tencent-meeting` (D30).

import type {
  ChatCardProps,
  ComponentProps,
  Host,
} from '@macro-inc/extension-sdk';
import { createResource, For, Show } from 'solid-js';

export const ACCOUNT_KEY = 'tmeet/account';

export interface TmeetAccountView {
  readonly state:
    | 'unchecked'
    | 'not-installed'
    | 'signed-out'
    | 'unverified'
    | 'connected';
  readonly userName?: string;
}

export interface MeetingItem {
  readonly id: string;
  readonly subject: string;
  readonly localDate: string;
  readonly localTime: string;
  readonly timeZone: string;
}

export interface TmeetCardResult {
  readonly date?: string;
  readonly timeZone?: string;
  readonly meetings?: readonly MeetingItem[];
  readonly errorKey?: string;
}

export async function loadTmeetAccount(host: Host): Promise<TmeetAccountView> {
  return (
    (await host.storage.get<TmeetAccountView>(ACCOUNT_KEY))?.value ?? {
      state: 'unchecked',
    }
  );
}

export async function clearTmeetData(host: Host): Promise<void> {
  const keys = await host.storage.list({ prefix: 'tmeet/' });
  for (const k of keys) await host.storage.delete(k);
}

export function ResultCard(props: ChatCardProps<TmeetCardResult>) {
  return (
    <section
      data-testid="tmeet-result-card"
      aria-label={props.host.ui.t('card_name')}
    >
      <Show when={props.result?.errorKey}>
        {(key) => <p role="alert">{props.host.ui.t(key())}</p>}
      </Show>
      <Show when={props.result?.date}>
        {(d) => (
          <h3>
            {d()} ({props.result?.timeZone ?? 'UTC'})
          </h3>
        )}
      </Show>
      <ul>
        <For each={props.result?.meetings ?? []}>
          {(m) => (
            <li>
              <strong>{m.localTime}</strong> {m.subject} ({m.localDate})
            </li>
          )}
        </For>
      </ul>
      <p>{props.host.ui.t('help_tz')}</p>
    </section>
  );
}

export function AccountSettingsPage(props: ComponentProps) {
  const [account] = createResource(() => loadTmeetAccount(props.host));
  return (
    <section
      data-testid="tmeet-account-settings"
      aria-label={props.host.ui.t('account_title')}
    >
      <h2>{props.host.ui.t('account_title')}</h2>
      <p data-testid="tmeet-state">
        {account()?.state === 'connected'
          ? props.host.ui.t('status_connected')
          : account()?.state === 'not-installed'
            ? props.host.ui.t('error_cli_missing')
            : props.host.ui.t('status_disconnected')}
      </p>
      <p>{props.host.ui.t('help_tz')}</p>
      <p>{props.host.ui.t('help_shared')}</p>
    </section>
  );
}
