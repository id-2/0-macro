import { PROJECTS_DOCS_URL } from '@app/constants/docs-links';
import { t } from '@app/lib/i18n';
import EmptyStateNoFilterMatchGraphic from '@design/empty-state-no-filter-match.svg';
import EmptyStateTasksGraphic from '@design/empty-state-tasks.svg';
import BookOpenIcon from '@icon/system/regular/book-open.svg';
import PlusIcon from '@icon/system/regular/plus.svg';
import { EmptyStatePanel } from '@ui';
import { Show } from 'solid-js';
import { match } from 'ts-pattern';
import type { ProjectScope } from '../core/project';

function noProjectsText(scope: ProjectScope) {
  return match(scope)
    .with('all', () => ({
      title: t('tasksView.noProjectsYet'),
      description: t('tasksView.noProjectsYetDescription'),
    }))
    .with('assigned-to-me', () => ({
      title: t('tasksProjects.noAssignedProjects'),
      description: t('tasksProjects.noAssignedProjectsDescription'),
    }))
    .with('created-by-me', () => ({
      title: t('tasksProjects.noCreatedProjects'),
      description: t('tasksProjects.noCreatedProjectsDescription'),
    }))
    .exhaustive();
}

export function ProjectsEmptyState(props: {
  scope: ProjectScope;
  /** Projects exist here, but the search or filters leave none. */
  noMatches: boolean;
  onCreate(): void;
  onClearFilters(): void;
}) {
  return (
    <Show
      when={props.noMatches}
      fallback={
        <EmptyStatePanel
          centered
          graphic={EmptyStateTasksGraphic}
          title={noProjectsText(props.scope).title}
          description={noProjectsText(props.scope).description}
          primaryAction={{
            get label() {
              return t('viewMenus.newProject');
            },
            icon: PlusIcon,
            onClick: props.onCreate,
          }}
          documentationUrl={PROJECTS_DOCS_URL}
          documentationLabel={t('common.documentation')}
          documentationIcon={BookOpenIcon}
        />
      }
    >
      <EmptyStatePanel
        centered
        graphic={EmptyStateNoFilterMatchGraphic}
        title={t('tasksProjects.noMatchingProjects')}
        description={t('tasksProjects.noMatchingProjectsDescription')}
        primaryAction={{
          get label() {
            return t('viewMenus.clearFilters');
          },
          onClick: props.onClearFilters,
        }}
      />
    </Show>
  );
}
