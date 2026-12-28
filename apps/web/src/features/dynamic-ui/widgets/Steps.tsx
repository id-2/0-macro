import { t } from '@app/lib/i18n';
import { Badge, Card, cn } from '@ui';
import { For, Show } from 'solid-js';
import type { StepStatus, WidgetOf } from '../view';

export type StepsProps = Omit<WidgetOf<'steps'>, 'type'>;

function stepDotClass(status: StepStatus): string {
  switch (status) {
    case 'done':
      return 'bg-success text-button-accent-ink';
    case 'current':
      return 'bg-accent text-button-accent-ink';
    case 'blocked':
      return 'bg-failure text-button-accent-ink';
    default:
      return 'bg-control text-ink-muted border border-edge-muted';
  }
}

function stepStatusLabel(status: StepStatus): string {
  switch (status) {
    case 'done':
      return t('agentInteractions.stepDone');
    case 'current':
      return t('agentInteractions.stepCurrent');
    case 'blocked':
      return t('agentInteractions.stepBlocked');
    default:
      return t('agentInteractions.stepPending');
  }
}

export function Steps(props: StepsProps) {
  return (
    <Card variant="outlined" class="p-3" data-testid="dynamic-ui-steps">
      <div class="flex flex-col gap-2.5">
        <Show when={props.title}>
          {(title) => <h3 class="text-ink text-sm font-semibold">{title()}</h3>}
        </Show>
        <ol class="flex flex-col gap-2">
          <For each={props.items}>
            {(item, index) => {
              const status = () => item.status ?? 'pending';
              return (
                <li class="flex items-start gap-2.5">
                  <span
                    class={cn(
                      'mt-0.5 inline-flex size-5 shrink-0 items-center justify-center rounded-full text-xxs font-semibold tabular-nums',
                      stepDotClass(status())
                    )}
                    aria-hidden="true"
                  >
                    {index() + 1}
                  </span>
                  <div class="flex min-w-0 flex-1 flex-col gap-0.5">
                    <div class="flex flex-wrap items-center gap-2">
                      <span class="text-ink text-sm font-medium">
                        {item.title}
                      </span>
                      <Badge
                        size="xs"
                        variant={
                          status() === 'done'
                            ? 'success'
                            : status() === 'current'
                              ? 'accent'
                              : status() === 'blocked'
                                ? 'outline'
                                : 'secondary'
                        }
                      >
                        {stepStatusLabel(status())}
                      </Badge>
                    </div>
                    <Show when={item.detail}>
                      {(detail) => (
                        <span class="text-ink-muted text-xs">{detail()}</span>
                      )}
                    </Show>
                  </div>
                </li>
              );
            }}
          </For>
        </ol>
      </div>
    </Card>
  );
}
