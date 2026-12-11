import type { ComponentProps } from '@macro-inc/extension-sdk';
import { createSignal, For, Show } from 'solid-js';
import {
  applyReload,
  applyWritten,
  type EditorTab,
  type RevisionConflict,
  type SaveResult,
  updateDraft,
} from './model';

export interface ConflictDialogProps {
  readonly host: ComponentProps['host'];
  readonly conflict: RevisionConflict;
  readonly onReload: () => void;
  readonly onOverwrite: () => void;
}

export function ConflictDialog(props: ConflictDialogProps) {
  return (
    <div role="alertdialog" aria-label={props.host.ui.t('conflict_title')}>
      <h4>{props.host.ui.t('conflict_title')}</h4>
      <p>{props.host.ui.t('conflict_body')}</p>
      <div>
        <button type="button" onClick={props.onReload}>
          {props.host.ui.t('conflict_reload')}
        </button>
        <button type="button" onClick={props.onOverwrite}>
          {props.host.ui.t('conflict_overwrite')}
        </button>
      </div>
    </div>
  );
}

export interface WorkspaceEditorProps extends ComponentProps {
  readonly initialTabs?: readonly EditorTab[];
  readonly onSave?: (
    path: string,
    content: string,
    expectedSha256: string | null
  ) => Promise<SaveResult>;
}

export function WorkspaceFilesPanel(props: WorkspaceEditorProps) {
  const [tabs, setTabs] = createSignal<EditorTab[]>([
    ...(props.initialTabs ?? []),
  ]);
  const [activePath, setActivePath] = createSignal<string | null>(
    props.initialTabs?.[0]?.path ?? null
  );
  const [conflict, setConflict] = createSignal<RevisionConflict | null>(null);

  const activeTab = () =>
    tabs().find((tab) => tab.path === activePath()) ?? null;

  const saveActive = async (forceOverwrite: boolean) => {
    const tab = activeTab();
    if (!tab || tab.readOnly || !props.onSave) return;
    const res = await props.onSave(
      tab.path,
      tab.draftContent,
      forceOverwrite ? null : tab.sha256
    );
    if (res.status === 'conflict') {
      setConflict({
        path: tab.path,
        expectedSha256: tab.sha256,
        currentSha256: res.currentSha256,
        currentContent: res.currentContent,
      });
      return;
    }
    setConflict(null);
    setTabs((prev) =>
      applyWritten(prev, tab.path, res.sha256, tab.draftContent)
    );
  };

  const handleReload = () => {
    const current = conflict();
    if (!current) return;
    setTabs((prev) => applyReload(prev, current));
    setConflict(null);
  };

  const handleOverwrite = async () => {
    await saveActive(true);
  };

  return (
    <section aria-label={props.host.ui.t('panel_workspace_files')}>
      <header>
        <h3>{props.host.ui.t('panel_workspace_files')}</h3>
        <p>{props.host.ui.t('help_revision')}</p>
      </header>
      <div role="tablist" aria-label={props.host.ui.t('panel_workspace_files')}>
        <For each={tabs()}>
          {(tab) => (
            <button
              type="button"
              role="tab"
              aria-selected={tab.path === activePath()}
              onClick={() => setActivePath(tab.path)}
            >
              {tab.path}
            </button>
          )}
        </For>
      </div>
      <Show when={conflict()}>
        {(current) => (
          <ConflictDialog
            host={props.host}
            conflict={current()}
            onReload={handleReload}
            onOverwrite={async () => {
              await handleOverwrite();
            }}
          />
        )}
      </Show>
      <Show
        when={activeTab()}
        fallback={<p>{props.host.ui.t('state_no_open_file')}</p>}
      >
        {(tab) => (
          <div>
            <textarea
              aria-label={props.host.ui.t('label_editor_buffer')}
              readOnly={tab().readOnly}
              value={tab().draftContent}
              onInput={(e) =>
                setTabs((prev) =>
                  updateDraft(prev, tab().path, e.currentTarget.value)
                )
              }
            />
            <button
              type="button"
              disabled={
                tab().readOnly || !props.host.permissions.has('files.write')
              }
              onClick={async () => {
                await saveActive(false);
              }}
            >
              {props.host.ui.t('action_save')}
            </button>
          </div>
        )}
      </Show>
    </section>
  );
}

export function WorkspaceBrowserPanel(props: ComponentProps) {
  return (
    <section aria-label={props.host.ui.t('panel_workspace_browser')}>
      <h3>{props.host.ui.t('panel_workspace_browser')}</h3>
      <WorkspaceFilesPanel host={props.host} target={props.target} />
    </section>
  );
}

export function WorkspaceEditorSettingsPage(props: ComponentProps) {
  const excluded = () =>
    props.host.settings.get<string[]>('excluded-directories') ?? [];
  const showHidden = () => props.host.settings.get<boolean>('show-hidden');
  return (
    <section aria-label={props.host.ui.t('panel_settings')}>
      <h3>{props.host.ui.t('panel_settings')}</h3>
      <dl>
        <dt>{props.host.ui.t('setting_excluded-directories_label')}</dt>
        <dd>{excluded().join(', ')}</dd>
        <dt>{props.host.ui.t('setting_show-hidden_label')}</dt>
        <dd>{String(showHidden())}</dd>
      </dl>
    </section>
  );
}
