// SolidJS views for `rox.agent-checklists` using @rox-one/extension-sdk/ui.

import type { ComponentProps, SlotProps } from '@rox-one/extension-sdk';
import {
  Badge,
  Button,
  Card,
  Checkbox,
  CountBadge,
  EmptyStatePanel,
  Input,
  Panel,
  ProgressPill,
  useHostTranslate,
} from '@rox-one/extension-sdk/ui';
import { createEffect, createMemo, createSignal, For, Show } from 'solid-js';
import {
  addChecklistItem,
  type ChecklistItem,
  computeChecklistStats,
  loadChecklist,
  removeChecklistItem,
  saveChecklist,
  toggleChecklistItem,
} from './model';

export function ChecklistsPanel(props: ComponentProps) {
  const t = useHostTranslate(props.host);
  const scopeId = () => props.target?.id ?? 'default';
  const [items, setItems] = createSignal<ChecklistItem[]>([]);
  const [draftLabel, setDraftLabel] = createSignal('');
  const [errorNote, setErrorNote] = createSignal('');

  let mutationEpoch = 0;

  const hydrate = async (targetScope: string) => {
    const epoch = mutationEpoch;
    const loaded = await loadChecklist(props.host, targetScope);
    if (
      !props.host.context.signal.aborted &&
      targetScope === scopeId() &&
      epoch === mutationEpoch
    ) {
      setItems(loaded);
    }
  };

  createEffect(() => {
    void hydrate(scopeId());
  });

  const persist = async (next: ChecklistItem[]) => {
    mutationEpoch += 1;
    setItems(next);
    await saveChecklist(props.host, scopeId(), next);
  };

  const stats = createMemo(() => computeChecklistStats(items()));

  const handleAdd = () => {
    const label = draftLabel().trim();
    if (!label) {
      setErrorNote(t('error_empty_label'));
      return;
    }
    setErrorNote('');
    setDraftLabel('');
    void persist(addChecklistItem(items(), label, Date.now()));
  };

  const handleToggle = (id: string) => {
    void persist(toggleChecklistItem(items(), id, Date.now()));
  };

  const handleRemove = (id: string) => {
    void persist(removeChecklistItem(items(), id));
  };

  return (
    <Panel
      class="flex h-full flex-col gap-3 p-3"
      data-testid="checklists-panel"
    >
      <Panel.Header class="flex flex-wrap items-center justify-between gap-2">
        <div class="flex items-center gap-2">
          <h3 class="text-sm font-semibold text-ink">
            {t('panel_checklists_title')}
          </h3>
          <CountBadge count={stats().total} variant="neutral" />
        </div>
        <ProgressPill
          value={stats().done}
          max={Math.max(1, stats().total)}
          label={t('badge_completion', {
            done: stats().done,
            total: stats().total,
          })}
          size="xs"
        />
      </Panel.Header>

      <Panel.Body class="flex min-h-0 flex-1 flex-col gap-3 overflow-auto">
        <div class="flex items-center gap-2">
          <div class="min-w-40 flex-1">
            <Input
              size="sm"
              aria-label={t('aria_new_item')}
              placeholder={t('placeholder_new_item')}
              value={draftLabel()}
              onInput={(
                event: InputEvent & { currentTarget: HTMLInputElement }
              ) => setDraftLabel(event.currentTarget.value)}
            />
          </div>
          <Button size="xs" variant="primary" onClick={handleAdd}>
            {t('action_add')}
          </Button>
        </div>

        <Show when={errorNote()}>
          <div class="text-xs text-ink-muted" role="status">
            {errorNote()}
          </div>
        </Show>

        <Show
          when={items().length > 0}
          fallback={
            <EmptyStatePanel centered title={t('empty_title')}>
              <p class="text-xs text-ink-muted">{t('empty_body')}</p>
            </EmptyStatePanel>
          }
        >
          <div class="flex flex-col gap-2" data-testid="checklist-items">
            <For each={items()}>
              {(item) => (
                <Card
                  variant="outlined"
                  class="border-edge-muted bg-panel"
                  data-testid={`checklist-item-${item.id}`}
                >
                  <Card.Body class="flex items-center justify-between gap-2 p-2.5">
                    <Checkbox
                      checked={item.done}
                      onChange={() => handleToggle(item.id)}
                    >
                      <span
                        class={
                          item.done
                            ? 'text-xs text-ink-muted line-through'
                            : 'text-xs text-ink'
                        }
                      >
                        {item.label}
                      </span>
                    </Checkbox>
                    <Button
                      size="xs"
                      variant="ghost"
                      onClick={() => handleRemove(item.id)}
                    >
                      {t('action_remove')}
                    </Button>
                  </Card.Body>
                </Card>
              )}
            </For>
          </div>
        </Show>
      </Panel.Body>
    </Panel>
  );
}

export function ChecklistFooterSlot(props: SlotProps<'chat-message-footer'>) {
  const t = useHostTranslate(props.host);
  const [items, setItems] = createSignal<ChecklistItem[]>([]);

  createEffect(() => {
    const id = props.props.sessionId;
    void loadChecklist(props.host, id).then((loaded) => {
      if (!props.host.context.signal.aborted) {
        setItems(loaded);
      }
    });
  });

  const stats = createMemo(() => computeChecklistStats(items()));

  return (
    <Show when={stats().total > 0}>
      <div
        class="flex items-center gap-2 text-xs text-ink-muted"
        data-testid="checklist-footer-slot"
      >
        <Badge variant="outline" size="xs">
          {t('badge_completion', {
            done: stats().done,
            total: stats().total,
          })}
        </Badge>
        <ProgressPill
          value={stats().done}
          max={stats().total}
          label={`${stats().percent}%`}
          size="xs"
        />
      </div>
    </Show>
  );
}
