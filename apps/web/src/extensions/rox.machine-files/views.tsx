import type { ComponentProps } from '@macro-inc/extension-sdk';
import { createSignal, For, Show } from 'solid-js';
import {
  formatBytes,
  type MachineFileRow,
  normalizeRelativePath,
} from './model';

export function MachineFilesPanel(props: ComponentProps) {
  const [currentDir, setCurrentDir] = createSignal('');
  const [entries] = createSignal<readonly MachineFileRow[]>([]);
  const [errorKey, setErrorKey] = createSignal<string | null>(null);

  const canRead = () => props.host.permissions.has('files.read');
  const canWrite = () => props.host.permissions.has('files.write');
  const showHidden = () => props.host.settings.get<boolean>('show-hidden');

  const navigateTo = (nextDir: string) => {
    const normalized = normalizeRelativePath(nextDir);
    if (normalized === null) {
      setErrorKey('error_path_escape');
      return;
    }
    setErrorKey(null);
    setCurrentDir(normalized);
  };

  return (
    <section aria-label={props.host.ui.t('panel_machine_files')}>
      <header>
        <h3>{props.host.ui.t('panel_machine_files')}</h3>
        <p>{props.host.ui.t('help_grant')}</p>
      </header>
      <Show
        when={canRead()}
        fallback={
          <p role="status">{props.host.ui.t('perm_files_read_reason')}</p>
        }
      >
        <div>
          <span data-testid="current-dir">{currentDir() || '/'}</span>
          <button
            type="button"
            disabled={!canWrite()}
            onClick={() => navigateTo(currentDir())}
          >
            {props.host.ui.t('action_upload')}
          </button>
        </div>
        <Show when={errorKey()}>
          {(key) => <p role="alert">{props.host.ui.t(key())}</p>}
        </Show>
        <ul>
          <For
            each={entries().filter(
              (row) => showHidden() || !row.name.startsWith('.')
            )}
            fallback={<li>{props.host.ui.t('state_empty_directory')}</li>}
          >
            {(row) => (
              <li>
                <span>{row.name}</span>
                <span>{row.isDir ? '' : formatBytes(row.size)}</span>
              </li>
            )}
          </For>
        </ul>
      </Show>
    </section>
  );
}

export function SessionFilesPanel(props: ComponentProps) {
  const startInWorkspace = () =>
    props.host.settings.get<boolean>('start-in-session-workspace');
  return (
    <section aria-label={props.host.ui.t('panel_session_files')}>
      <h4>{props.host.ui.t('panel_session_files')}</h4>
      <p>
        {startInWorkspace()
          ? props.host.ui.t('setting_start-in-session-workspace_label')
          : props.host.ui.t('help_grant')}
      </p>
      <MachineFilesPanel host={props.host} target={props.target} />
    </section>
  );
}

export function MachineFilesSettingsPage(props: ComponentProps) {
  const chunkSize = () => props.host.settings.get<number>('chunk-size-bytes');
  const showHidden = () => props.host.settings.get<boolean>('show-hidden');
  return (
    <section aria-label={props.host.ui.t('panel_settings')}>
      <h3>{props.host.ui.t('panel_settings')}</h3>
      <dl>
        <dt>{props.host.ui.t('setting_show-hidden_label')}</dt>
        <dd>{String(showHidden())}</dd>
        <dt>{props.host.ui.t('setting_chunk-size-bytes_label')}</dt>
        <dd>{formatBytes(chunkSize())}</dd>
      </dl>
    </section>
  );
}
