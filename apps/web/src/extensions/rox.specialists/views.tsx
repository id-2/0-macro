// Clean-room SolidJS views for `rox.specialists`.
import type { ComponentProps } from '@macro-inc/extension-sdk';
import { For, Show } from 'solid-js';
import {
  listSpecialistProjects,
  listSpecialistSessions,
  type SpecialistsCatalogState,
} from './specialists';

export interface SpecialistsRailProps extends ComponentProps {
  readonly catalog?: SpecialistsCatalogState;
  readonly activeSpecialistId?: string;
}

export function SpecialistsRail(props: SpecialistsRailProps) {
  const catalog = () =>
    props.catalog ?? { specialists: [], projectLinks: [], sessionBindings: [] };

  return (
    <nav data-ext-panel="rox.specialists/specialists-rail">
      <h3>{props.host.ui.t('panel_specialists')}</h3>
      <Show
        when={catalog().specialists.length > 0}
        fallback={<p data-empty>{props.host.ui.t('ui_empty')}</p>}
      >
        <ul>
          <For each={catalog().specialists}>
            {(sp) => (
              <li
                data-specialist-id={sp.id}
                data-active={String(props.activeSpecialistId === sp.id)}
              >
                <strong>{sp.name}</strong>
                <span>{sp.role}</span>
                <span data-projects-count>
                  {props.host.ui.t('ui_projects')}:{' '}
                  {listSpecialistProjects(catalog(), sp.id).length}
                </span>
                <span data-sessions-count>
                  {props.host.ui.t('ui_conversations')}:{' '}
                  {listSpecialistSessions(catalog(), sp.id).length}
                </span>
              </li>
            )}
          </For>
        </ul>
      </Show>
    </nav>
  );
}

export function SettingsPage(props: ComponentProps) {
  return (
    <section data-ext-settings="rox.specialists">
      <h3>{props.host.ui.t('panel_settings')}</h3>
      <p>
        {props.host.ui.t('setting_auto-complete-days_label')}:{' '}
        {String(props.host.settings.get('auto-complete-days'))}
      </p>
      <p>
        {props.host.ui.t('setting_auto-archive-enabled_label')}:{' '}
        {String(props.host.settings.get('auto-archive-enabled'))}
      </p>
      <p>
        {props.host.ui.t('setting_auto-archive-days_label')}:{' '}
        {String(props.host.settings.get('auto-archive-days'))}
      </p>
    </section>
  );
}
