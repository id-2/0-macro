import { t } from '@app/lib/i18n';
import { match } from 'ts-pattern';
import type { ExampleSection } from '../core/catalog';
import type { ExampleTaskStatus } from '../core/content/types';
import type { ExampleCategory } from '../core/route';

export function categoryLabel(category: ExampleCategory): string {
  return match(category)
    .with('team', () => t('examples.categoryTeam'))
    .with('projects', () => t('examples.categoryProjects'))
    .with('knowledge', () => t('examples.categoryKnowledge'))
    .with('ai', () => t('examples.categoryAi'))
    .with('communication', () => t('examples.categoryCommunication'))
    .exhaustive();
}

/** The section's name as the sidebar and the section itself show it. */
export function sectionLabel(section: ExampleSection): string {
  return match(section)
    .with('tasks', () => t('nav.tasks'))
    .with('projects', () => t('tasksView.projects'))
    .with('drive', () => t('nav.drive'))
    .with('kb', () => t('nav.kb'))
    .with('brief', () => t('dailyBrief.tab'))
    .with('mail', () => t('nav.email'))
    .with('agents', () => t('nav.agents'))
    .exhaustive();
}

export function taskStatusLabel(status: ExampleTaskStatus): string {
  return match(status)
    .with('done', () => t('entityActions.taskStatusCompleted'))
    .with('inProgress', () => t('entityActions.taskStatusInProgress'))
    .with('notStarted', () => t('entityActions.taskStatusNotStarted'))
    .exhaustive();
}
