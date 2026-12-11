import type { ChatCardProps, ComponentProps } from '@macro-inc/extension-sdk';
import { Show } from 'solid-js';
import type { WorktreeCardData } from './model';

export function WorktreeResultCard(props: ChatCardProps<WorktreeCardData>) {
  const data = () => props.result;
  return (
    <article aria-label={props.host.ui.t('card_worktree_result')}>
      <header>
        <strong>
          {data().created
            ? props.host.ui.t('badge_worktree_created')
            : props.host.ui.t('badge_worktree_entered')}
        </strong>
      </header>
      <dl>
        <dt>{props.host.ui.t('label_path')}</dt>
        <dd>{data().path}</dd>
        <Show when={data().branch}>
          {(branch) => (
            <>
              <dt>{props.host.ui.t('label_branch')}</dt>
              <dd>{branch()}</dd>
            </>
          )}
        </Show>
        <Show when={data().baseCommit}>
          {(commit) => (
            <>
              <dt>{props.host.ui.t('label_base_commit')}</dt>
              <dd>{commit()}</dd>
            </>
          )}
        </Show>
      </dl>
    </article>
  );
}

export function GitWorktreesSettingsPage(props: ComponentProps) {
  return (
    <section aria-label={props.host.ui.t('panel_settings')}>
      <h3>{props.host.ui.t('panel_settings')}</h3>
      <p>{props.host.ui.t('help_overview')}</p>
      <dl>
        <dt>{props.host.ui.t('setting_directory_label')}</dt>
        <dd>{props.host.settings.get<string>('directory')}</dd>
        <dt>{props.host.ui.t('setting_name-prefix_label')}</dt>
        <dd>{props.host.settings.get<string>('name-prefix')}</dd>
        <dt>{props.host.ui.t('setting_retain-on-archive_label')}</dt>
        <dd>{String(props.host.settings.get<boolean>('retain-on-archive'))}</dd>
      </dl>
    </section>
  );
}
