import { ViewSidebar } from '@app/components/view-shell';
import { t } from '@app/lib/i18n';
import { pressHandlers, Tooltip } from '@ui';
import { For, Show } from 'solid-js';
import { ConversationRowContext, type ConversationRowProps } from './context';

export function ConversationRowRoot(props: ConversationRowProps) {
  const description = () => {
    const labels = [props.statusLabel, ...(props.facts ?? [])];
    if (props.unread) labels.push(t('agentWork.rowUnread'));
    return labels.filter(Boolean).join(', ');
  };

  return (
    <ConversationRowContext.Provider value={{ row: props }}>
      <ViewSidebar.Item
        as="div"
        ref={(element: HTMLElement) => props.ref?.(element)}
        active={props.active}
        class="group/conversation relative h-auto py-1.5 touch:h-auto touch:min-h-11 text-ink bg-(--conversation-row-overlay) [--conversation-row-overlay:transparent] not-aria-[current=page]:hover:[--conversation-row-overlay:var(--color-hover)] not-aria-[current=page]:focus-within:[--conversation-row-overlay:var(--color-hover)] group-data-[state=open]/cm-trigger:not-aria-[current=page]:[--conversation-row-overlay:var(--color-hover)] aria-[current=page]:[--conversation-row-overlay:var(--color-active)]"
        data-agent-session-row={props.id}
        data-kind={props.kind}
        data-session-state={props.state}
      >
        <Tooltip.Root placement="right">
          <Tooltip.Trigger
            as="button"
            type="button"
            class="absolute inset-0 rounded-lg outline-none focus-visible:outline-2 focus-visible:outline-accent"
            aria-label={props.title}
            aria-description={description()}
            aria-current={props.active ? 'page' : undefined}
            {...pressHandlers((event) => props.onOpen?.(event))}
          />
          <Tooltip.Portal>
            <Tooltip.Content>
              <span class="flex max-w-72 flex-col gap-0.5">
                <span class="font-medium">{props.title}</span>
                <Show when={props.statusLabel}>
                  <span>{props.statusLabel}</span>
                </Show>
                <For each={props.facts}>{(fact) => <span>{fact}</span>}</For>
              </span>
            </Tooltip.Content>
          </Tooltip.Portal>
        </Tooltip.Root>
        {props.children}
      </ViewSidebar.Item>
    </ConversationRowContext.Provider>
  );
}
