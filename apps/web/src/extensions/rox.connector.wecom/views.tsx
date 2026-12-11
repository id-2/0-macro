// Web state & SolidJS views for `rox.connector.wecom` (D27).

import type {
  ChatCardProps,
  ComponentProps,
  Host,
} from '@macro-inc/extension-sdk';
import { createResource, For, Show } from 'solid-js';

export const ACCOUNT_KEY = 'wecom/account';
export const REVOCATION_KEY = 'wecom/revoked';

export interface WecomAccountView {
  readonly state:
    | 'unchecked'
    | 'not-installed'
    | 'unauthorized'
    | 'authorized'
    | 'revoked';
}

export interface PublicContact {
  readonly name: string;
  readonly department: string;
  readonly title: string;
}

export interface WecomCardResult {
  readonly contacts?: readonly PublicContact[];
  readonly errorKey?: string;
}

export async function loadWecomAccount(host: Host): Promise<WecomAccountView> {
  const revoked =
    (await host.storage.get<boolean>(REVOCATION_KEY))?.value === true;
  if (revoked) return { state: 'revoked' };
  return (
    (await host.storage.get<WecomAccountView>(ACCOUNT_KEY))?.value ?? {
      state: 'unchecked',
    }
  );
}

export async function disconnectWecomAccount(host: Host): Promise<void> {
  await host.storage.set(REVOCATION_KEY, true);
  await host.storage.delete(ACCOUNT_KEY);
  host.ui.toast('error_revoked');
}

export async function clearWecomData(host: Host): Promise<void> {
  const keys = await host.storage.list({ prefix: 'wecom/' });
  for (const k of keys) await host.storage.delete(k);
}

export function ResultCard(props: ChatCardProps<WecomCardResult>) {
  return (
    <section
      data-testid="wecom-result-card"
      aria-label={props.host.ui.t('card_name')}
    >
      <Show when={props.result?.errorKey}>
        {(key) => <p role="alert">{props.host.ui.t(key())}</p>}
      </Show>
      <ul>
        <For each={props.result?.contacts ?? []}>
          {(c) => (
            <li>
              <strong>{c.name}</strong> — {c.department} ({c.title})
            </li>
          )}
        </For>
      </ul>
    </section>
  );
}

export function AccountSettingsPage(props: ComponentProps) {
  const [account, { refetch }] = createResource(() =>
    loadWecomAccount(props.host)
  );
  const onDisconnect = async () => {
    await disconnectWecomAccount(props.host);
    await refetch();
  };
  return (
    <section
      data-testid="wecom-account-settings"
      aria-label={props.host.ui.t('account_title')}
    >
      <h2>{props.host.ui.t('account_title')}</h2>
      <p data-testid="wecom-state">
        {account()?.state === 'authorized'
          ? props.host.ui.t('status_connected')
          : account()?.state === 'revoked'
            ? props.host.ui.t('error_revoked')
            : props.host.ui.t('status_disconnected')}
      </p>
      <button
        type="button"
        onClick={async () => {
          await onDisconnect();
        }}
      >
        {props.host.ui.t('action_disconnect')}
      </button>
      <p>{props.host.ui.t('help_no_revoke')}</p>
    </section>
  );
}
