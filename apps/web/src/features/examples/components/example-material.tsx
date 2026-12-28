import { t } from '@app/lib/i18n';
import {
  StaticMarkdown,
  StaticMarkdownContext,
} from '@core/component/LexicalMarkdown/component/core/StaticMarkdown';
import DoneIcon from '@icon/system/regular/check-circle.svg';
import NotStartedIcon from '@icon/system/regular/circle.svg';
import InProgressIcon from '@icon/system/regular/circle-half.svg';
import DocumentIcon from '@icon/system/regular/file-text.svg';
import TasksIcon from '@icon/system/regular/list-checks.svg';
import { Card, cn } from '@ui';
import { For, type ParentProps } from 'solid-js';
import { Dynamic } from 'solid-js/web';
import { match } from 'ts-pattern';
import type {
  ExampleMaterial,
  ExampleTask,
  ExampleTaskStatus,
} from '../core/content/types';
import { taskStatusLabel } from './labels';

/** One document or task list of an example, read-only. */
export function ExampleMaterialCard(props: { material: ExampleMaterial }) {
  return match(props.material)
    .with({ kind: 'document' }, (material) => (
      <MaterialFrame
        id={material.id}
        title={material.title}
        kind={t('examples.kindDocument')}
        icon={DocumentIcon}
      >
        <div class="max-w-[75ch] text-sm leading-relaxed text-ink">
          <StaticMarkdownContext lazy={false}>
            <StaticMarkdown
              markdown={material.markdown}
              target="external"
              promptBlocks={false}
            />
          </StaticMarkdownContext>
        </div>
      </MaterialFrame>
    ))
    .with({ kind: 'tasks' }, (material) => (
      <MaterialFrame
        id={material.id}
        title={material.title}
        kind={t('examples.kindTasks')}
        icon={TasksIcon}
      >
        <ul class="flex flex-col divide-y divide-edge-divider">
          <For each={material.tasks}>{(task) => <TaskRow task={task} />}</For>
        </ul>
      </MaterialFrame>
    ))
    .exhaustive();
}

function MaterialFrame(
  props: ParentProps<{
    id: string;
    title: string;
    kind: string;
    icon: typeof DocumentIcon;
  }>
) {
  const titleId = () => `example-material-${props.id}`;
  return (
    <section aria-labelledby={titleId()} data-material={props.id}>
      <Card variant="raised">
        <Card.Header class="flex-row items-center gap-2 px-5 pt-4 pb-1">
          <Dynamic
            component={props.icon}
            class="size-4 shrink-0 text-ink-muted"
            aria-hidden="true"
          />
          <h2
            id={titleId()}
            class="min-w-0 flex-1 text-sm font-semibold text-ink wrap-anywhere"
          >
            {props.title}
          </h2>
          <span class="shrink-0 text-xs text-ink-muted">{props.kind}</span>
        </Card.Header>
        <Card.Body class="px-5 pt-1 pb-4">{props.children}</Card.Body>
      </Card>
    </section>
  );
}

function taskStatusLook(status: ExampleTaskStatus) {
  return match(status)
    .with('done', () => ({ icon: DoneIcon, tint: 'text-green' }))
    .with('inProgress', () => ({ icon: InProgressIcon, tint: 'text-yellow' }))
    .with('notStarted', () => ({
      icon: NotStartedIcon,
      tint: 'text-ink-extra-muted',
    }))
    .exhaustive();
}

function TaskRow(props: { task: ExampleTask }) {
  const look = () => taskStatusLook(props.task.status);
  return (
    <li class="flex min-w-0 items-start gap-2.5 py-2.5">
      <Dynamic
        component={look().icon}
        class={cn('mt-0.5 size-4 shrink-0', look().tint)}
        aria-hidden="true"
      />
      <div class="min-w-0 flex-1">
        <p class="text-sm leading-5 text-ink wrap-anywhere">
          {props.task.title}
        </p>
        <p class="mt-0.5 flex flex-wrap gap-x-3 text-xs leading-5 text-ink-muted">
          <span>{taskStatusLabel(props.task.status)}</span>
          <span>{props.task.owner}</span>
          <span>{props.task.due}</span>
        </p>
      </div>
    </li>
  );
}
