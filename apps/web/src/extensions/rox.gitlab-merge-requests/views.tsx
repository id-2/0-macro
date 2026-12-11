import type { ComponentProps } from '@macro-inc/extension-sdk';
import { For, Show } from 'solid-js';
import { formatMrHeader, type MergeRequestViewData } from './model';

export interface GitLabMrPanelProps extends ComponentProps {
  readonly mr?: MergeRequestViewData | null;
  readonly errorKey?: string | null;
}

export function GitLabMrPanel(props: GitLabMrPanelProps) {
  const hasNetwork = () => props.host.permissions.has('network.connect');
  const hasSecrets = () => props.host.permissions.has('secrets.use');

  return (
    <section aria-label={props.host.ui.t('panel_gitlab_mr')}>
      <header>
        <h3>{props.host.ui.t('panel_gitlab_mr')}</h3>
        <p>{props.host.ui.t('help_readonly')}</p>
      </header>
      <Show when={!hasNetwork()}>
        <p role="alert">{props.host.ui.t('perm_network_connect_reason')}</p>
      </Show>
      <Show when={!hasSecrets()}>
        <p role="status">{props.host.ui.t('action_connect_gitlab')}</p>
      </Show>
      <Show when={props.errorKey}>
        {(key) => <p role="alert">{props.host.ui.t(key())}</p>}
      </Show>
      <Show
        when={props.mr}
        fallback={<p>{props.host.ui.t('state_no_mr_linked')}</p>}
      >
        {(mr) => (
          <div>
            <h4>
              {formatMrHeader(
                mr().sourceBranch,
                mr().targetBranch,
                mr().ref.iid
              )}
            </h4>
            <p>{mr().title}</p>
            <ul aria-label={props.host.ui.t('label_ci_checks')}>
              <For each={mr().checks}>
                {(check) => (
                  <li>
                    <span>{check.name}</span>: <span>{check.state}</span>
                  </li>
                )}
              </For>
            </ul>
            <ul aria-label={props.host.ui.t('label_changed_files')}>
              <For each={mr().files}>{(file) => <li>{file.path}</li>}</For>
            </ul>
          </div>
        )}
      </Show>
    </section>
  );
}

export function GitLabSettingsPage(props: ComponentProps) {
  const hosts = () =>
    props.host.settings.get<string[]>('hosts') ?? ['gitlab.com'];
  return (
    <section aria-label={props.host.ui.t('panel_settings')}>
      <h3>{props.host.ui.t('panel_settings')}</h3>
      <p>{props.host.ui.t('setting_hosts_help')}</p>
      <dl>
        <dt>{props.host.ui.t('setting_hosts_label')}</dt>
        <dd>{hosts().join(', ')}</dd>
        <dt>{props.host.ui.t('setting_status-batch-size_label')}</dt>
        <dd>{String(props.host.settings.get<number>('status-batch-size'))}</dd>
      </dl>
    </section>
  );
}
