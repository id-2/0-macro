// Web state & SolidJS views for `rox.connector.feishu` (D26).

import type {
  ChatCardProps,
  ComponentProps,
  Host,
} from '@macro-inc/extension-sdk';
import { createResource, Show } from 'solid-js';

export const ACCOUNT_KEY = 'feishu/account';

export interface FeishuAccountView {
  readonly state:
    | 'unchecked'
    | 'not-installed'
    | 'unconfigured'
    | 'signed-out'
    | 'unverified'
    | 'connected';
  readonly userName?: string;
}

export interface FeishuCardResult {
  readonly title?: string;
  readonly content?: string;
  readonly errorKey?: string;
  readonly mode?: 'simulated' | 'real-runtime';
}

export async function loadFeishuAccount(
  host: Host
): Promise<FeishuAccountView> {
  return (
    (await host.storage.get<FeishuAccountView>(ACCOUNT_KEY))?.value ?? {
      state: 'unchecked',
    }
  );
}

export async function clearFeishuData(host: Host): Promise<void> {
  const keys = await host.storage.list({ prefix: 'feishu/' });
  for (const k of keys) await host.storage.delete(k);
}

export function ResultCard(props: ChatCardProps<FeishuCardResult>) {
  return (
    <section
      data-testid="feishu-result-card"
      aria-label={props.host.ui.t('card_name')}
    >
      <Show when={props.result?.errorKey}>
        {(key) => <p role="alert">{props.host.ui.t(key())}</p>}
      </Show>
      <Show when={props.result?.title}>{(title) => <h3>{title()}</h3>}</Show>
      <Show when={props.result?.content}>
        {(content) => <p>{content()}</p>}
      </Show>
    </section>
  );
}

export function AccountSettingsPage(props: ComponentProps) {
  const [account] = createResource(() => loadFeishuAccount(props.host));
  return (
    <section
      data-testid="feishu-account-settings"
      aria-label={props.host.ui.t('account_title')}
    >
      <h2>{props.host.ui.t('account_title')}</h2>
      <p data-testid="feishu-state">
        {account()?.state === 'connected'
          ? props.host.ui.t('status_connected')
          : account()?.state === 'not-installed'
            ? props.host.ui.t('error_cli_missing')
            : props.host.ui.t('status_disconnected')}
      </p>
      <p>{props.host.ui.t('help_shared')}</p>
      <p>{props.host.ui.t('help_disable')}</p>
    </section>
  );
}
