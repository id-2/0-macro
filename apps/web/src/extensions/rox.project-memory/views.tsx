// SolidJS views for `rox.project-memory` (B05).

import type { ComponentProps } from '@macro-inc/extension-sdk';
import { createResource, For, type JSX, Show } from 'solid-js';
import { forgetProjectMemory, loadProjectMemories } from './model';

export function MemoryPanel(props: ComponentProps): JSX.Element {
  const projectId = () =>
    props.target?.type === 'project' ? props.target.id : undefined;
  const [records, { refetch }] = createResource(projectId, (pid) =>
    loadProjectMemories(props.host, pid)
  );

  return (
    <Show
      when={projectId()}
      fallback={<p>{props.host.ui.t('ui_open_project_first')}</p>}
    >
      {(pid) => (
        <div class="flex flex-col gap-2" data-testid="project-memory-panel">
          <Show
            when={(records()?.length ?? 0) > 0}
            fallback={<p>{props.host.ui.t('ui_empty')}</p>}
          >
            <ul data-testid="project-memory-list">
              <For each={records()}>
                {(rec) => (
                  <li>
                    <strong>{rec.name}</strong>: <span>{rec.summary}</span>{' '}
                    <span>
                      {props.host.ui.t('ui_source_label', {
                        source: rec.source.reference,
                      })}
                    </span>{' '}
                    <button
                      type="button"
                      onClick={() =>
                        void forgetProjectMemory(
                          props.host,
                          pid(),
                          rec.id
                        ).then(() => refetch())
                      }
                    >
                      {props.host.ui.t('ui_delete_record')}
                    </button>
                  </li>
                )}
              </For>
            </ul>
          </Show>
        </div>
      )}
    </Show>
  );
}

export function MemorySettingsPage(props: ComponentProps): JSX.Element {
  return (
    <div class="flex flex-col gap-2" data-testid="project-memory-settings">
      <h3>{props.host.ui.t('panel_settings')}</h3>
      <p>{props.host.ui.t('help_overview')}</p>
    </div>
  );
}
