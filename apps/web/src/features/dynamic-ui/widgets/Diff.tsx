import { t } from '@app/lib/i18n';
import { Badge, Card, cn } from '@ui';
import { createMemo, For, Show } from 'solid-js';
import type { WidgetOf } from '../view';
import { type DiffLine, parseUnifiedDiff } from './helpers';

export type DiffWidgetProps = Omit<WidgetOf<'diff'>, 'type'>;

function diffLineClass(kind: DiffLine['kind']): string {
  switch (kind) {
    case 'add':
      return 'bg-success-bg text-success-ink';
    case 'del':
      return 'bg-failure-bg text-failure-ink';
    case 'hunk':
      return 'bg-accent-bg text-accent';
    case 'meta':
      return 'text-ink-extra-muted';
    default:
      return 'text-ink';
  }
}

export function DiffWidget(props: DiffWidgetProps) {
  const lines = createMemo(() => parseUnifiedDiff(props.patch));

  return (
    <Card
      variant="outlined"
      class="overflow-hidden"
      data-testid="dynamic-ui-diff"
    >
      <div class="flex items-center justify-between gap-2 border-b border-edge-muted bg-control px-3 py-1.5">
        <Show
          when={props.path}
          fallback={
            <span class="text-ink-muted text-xs">
              {t('agentInteractions.diff')}
            </span>
          }
        >
          {(path) => (
            <span class="text-ink truncate font-mono text-xs font-medium">
              {path()}
            </span>
          )}
        </Show>
        <Badge size="xs" variant="outline">
          {props.style === 'split'
            ? t('agentInteractions.diffSplit')
            : t('agentInteractions.diffUnified')}
        </Badge>
      </div>
      <div class="overflow-x-auto bg-surface py-1 font-mono text-xs leading-5">
        <For each={lines()}>
          {(line) => (
            <div class={cn('px-3 whitespace-pre', diffLineClass(line.kind))}>
              {line.text}
            </div>
          )}
        </For>
      </div>
    </Card>
  );
}
