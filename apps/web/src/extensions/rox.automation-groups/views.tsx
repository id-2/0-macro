// SolidJS views for `rox.automation-groups` using @rox-one/extension-sdk/ui.

import type { ComponentProps } from '@rox-one/extension-sdk';
import {
  Badge,
  Button,
  Card,
  ConfirmDialog,
  CountBadge,
  EmptyStatePanel,
  Input,
  Panel,
  Select,
  toast,
  useHostTranslate,
} from '@rox-one/extension-sdk/ui';
import { createEffect, createMemo, createSignal, For, Show } from 'solid-js';
import {
  type AutomationGroup,
  createGroup,
  DEFAULT_AUTOMATION_GROUPS,
  loadAutomationGroups,
  markGroupRunAll,
  moveAutomationItem,
  renameGroup,
  saveAutomationGroups,
  setGroupState,
} from './model';

export function AutomationGroupsPanel(props: ComponentProps) {
  const t = useHostTranslate(props.host);
  const [groups, setGroups] = createSignal<AutomationGroup[]>([
    ...DEFAULT_AUTOMATION_GROUPS,
  ]);
  const [newGroupName, setNewGroupName] = createSignal('');
  const [renameTargetId, setRenameTargetId] = createSignal<string | null>(null);
  const [renameDraft, setRenameDraft] = createSignal('');
  const [runAllTarget, setRunAllTarget] = createSignal<AutomationGroup | null>(
    null
  );
  const [feedback, setFeedback] = createSignal('');

  let mutationEpoch = 0;

  const hydrate = async () => {
    const epoch = mutationEpoch;
    const loaded = await loadAutomationGroups(props.host);
    if (!props.host.context.signal.aborted && epoch === mutationEpoch) {
      setGroups(loaded);
    }
  };

  createEffect(() => {
    void hydrate();
  });

  const persist = async (next: AutomationGroup[]) => {
    mutationEpoch += 1;
    setGroups(next);
    await saveAutomationGroups(props.host, next);
  };

  const groupOptions = createMemo(() =>
    groups().map((group) => ({ value: group.id, label: group.name }))
  );

  const handleCreate = () => {
    const clean = newGroupName().trim();
    if (!clean) {
      setFeedback(t('error_empty_name'));
      return;
    }
    setNewGroupName('');
    setFeedback(t('status_group_created', { name: clean }));
    void persist(createGroup(groups(), clean, Date.now()));
  };

  const handleCommitRename = (groupId: string) => {
    const clean = renameDraft().trim();
    if (!clean) {
      setFeedback(t('error_empty_name'));
      return;
    }
    setRenameTargetId(null);
    setRenameDraft('');
    setFeedback(t('status_group_renamed', { name: clean }));
    void persist(renameGroup(groups(), groupId, clean));
  };

  const handleMove = (itemId: string, targetGroupId: string) => {
    void persist(moveAutomationItem(groups(), itemId, targetGroupId));
    setFeedback(t('status_item_moved'));
  };

  const handlePauseAll = (groupId: string) => {
    void persist(setGroupState(groups(), groupId, 'paused'));
    setFeedback(t('status_group_paused'));
  };

  const handleResumeAll = (groupId: string) => {
    void persist(setGroupState(groups(), groupId, 'active'));
    setFeedback(t('status_group_resumed'));
  };

  const handleConfirmRunAll = async () => {
    const target = runAllTarget();
    setRunAllTarget(null);
    if (!target) return;
    await persist(markGroupRunAll(groups(), target.id, Date.now()));
    setFeedback(t('status_group_ran', { name: target.name }));
    toast.success(t('status_group_ran', { name: target.name }));
  };

  return (
    <Panel
      class="flex h-full flex-col gap-3 p-3"
      data-testid="automation-groups-panel"
    >
      <Panel.Header class="flex flex-wrap items-center justify-between gap-2">
        <div class="flex items-center gap-2">
          <h3 class="text-sm font-semibold text-ink">
            {t('panel_groups_title')}
          </h3>
          <CountBadge count={groups().length} variant="neutral" />
        </div>
      </Panel.Header>

      <Panel.Body class="flex min-h-0 flex-1 flex-col gap-3 overflow-auto">
        <div class="flex items-center gap-2">
          <div class="min-w-44 flex-1">
            <Input
              size="sm"
              aria-label={t('aria_new_group_name')}
              placeholder={t('placeholder_new_group_name')}
              value={newGroupName()}
              onInput={(
                event: InputEvent & { currentTarget: HTMLInputElement }
              ) => setNewGroupName(event.currentTarget.value)}
            />
          </div>
          <Button size="xs" variant="primary" onClick={handleCreate}>
            {t('action_create_group')}
          </Button>
        </div>

        <Show when={feedback()}>
          <div
            class="text-xs text-ink-muted"
            role="status"
            data-testid="automation-groups-status"
          >
            {feedback()}
          </div>
        </Show>

        <Show
          when={groups().length > 0}
          fallback={
            <EmptyStatePanel centered title={t('empty_title')}>
              <p class="text-xs text-ink-muted">{t('empty_body')}</p>
            </EmptyStatePanel>
          }
        >
          <div class="flex flex-col gap-3">
            <For each={groups()}>
              {(group) => (
                <Card
                  variant="outlined"
                  class="border-edge-muted bg-panel"
                  data-testid={`automation-group-${group.id}`}
                >
                  <Card.Header class="flex flex-wrap items-center justify-between gap-2 pb-1">
                    <div class="flex items-center gap-2">
                      <Show
                        when={renameTargetId() === group.id}
                        fallback={
                          <Card.Title class="text-xs font-semibold text-ink">
                            {group.name}
                          </Card.Title>
                        }
                      >
                        <div class="flex items-center gap-1">
                          <Input
                            size="sm"
                            aria-label={t('aria_rename_group')}
                            value={renameDraft()}
                            onInput={(
                              event: InputEvent & {
                                currentTarget: HTMLInputElement;
                              }
                            ) => setRenameDraft(event.currentTarget.value)}
                          />
                          <Button
                            size="xs"
                            variant="primary"
                            onClick={() => handleCommitRename(group.id)}
                          >
                            {t('action_save_name')}
                          </Button>
                        </div>
                      </Show>
                      <CountBadge
                        count={group.items.length}
                        variant="neutral"
                      />
                    </div>
                    <div class="flex flex-wrap items-center gap-1">
                      <Button
                        size="xs"
                        variant="ghost"
                        onClick={() => {
                          setRenameTargetId(group.id);
                          setRenameDraft(group.name);
                        }}
                      >
                        {t('action_rename')}
                      </Button>
                      <Button
                        size="xs"
                        variant="outline"
                        onClick={() => handlePauseAll(group.id)}
                      >
                        {t('action_pause_all')}
                      </Button>
                      <Button
                        size="xs"
                        variant="outline"
                        onClick={() => handleResumeAll(group.id)}
                      >
                        {t('action_resume_all')}
                      </Button>
                      <Button
                        size="xs"
                        variant="primary"
                        onClick={() => setRunAllTarget(group)}
                      >
                        {t('action_run_all')}
                      </Button>
                    </div>
                  </Card.Header>

                  <Card.Body class="flex flex-col gap-2 p-2.5">
                    <Show
                      when={group.items.length > 0}
                      fallback={
                        <span class="text-xs text-ink-muted">
                          {t('group_empty')}
                        </span>
                      }
                    >
                      <For each={group.items}>
                        {(item) => (
                          <div class="flex flex-wrap items-center justify-between gap-2 rounded border border-edge-muted bg-surface p-2 text-xs">
                            <div class="flex items-center gap-2">
                              <span class="font-medium text-ink">
                                {item.name}
                              </span>
                              <Badge
                                variant={
                                  item.state === 'active'
                                    ? 'success'
                                    : 'outline'
                                }
                                size="xs"
                              >
                                {t(`state_${item.state}`)}
                              </Badge>
                            </div>
                            <Select
                              options={groupOptions()}
                              optionValue="value"
                              optionTextValue="label"
                              aria-label={t('aria_move_item', {
                                name: item.name,
                              })}
                              value={
                                groupOptions().find(
                                  (opt) => opt.value === group.id
                                ) ?? groupOptions()[0]
                              }
                              onChange={(
                                opt: { value: string; label: string } | null
                              ) => {
                                if (opt && opt.value !== group.id) {
                                  handleMove(item.id, opt.value);
                                }
                              }}
                            >
                              <Select.Trigger class="h-7 w-36 text-xs">
                                <Select.Value>
                                  {(state?: {
                                    selectedOption?: () => {
                                      value: string;
                                      label: string;
                                    };
                                  }) => state?.selectedOption?.()?.label}
                                </Select.Value>
                                <Select.Icon />
                              </Select.Trigger>
                              <Select.Content>
                                <Select.Listbox />
                              </Select.Content>
                            </Select>
                          </div>
                        )}
                      </For>
                    </Show>
                  </Card.Body>
                </Card>
              )}
            </For>
          </div>
        </Show>

        <ConfirmDialog
          open={runAllTarget() !== null}
          onOpenChange={(open: boolean) => {
            if (!open) setRunAllTarget(null);
          }}
          tone="default"
          title={t('confirm_run_all_title', {
            name: runAllTarget()?.name ?? '',
          })}
          body={t('confirm_run_all_body', {
            count:
              runAllTarget()?.items.filter((i) => i.state === 'active')
                .length ?? 0,
          })}
          confirmLabel={t('action_confirm_run_all')}
          cancelLabel={t('action_cancel')}
          onConfirm={() => {
            void handleConfirmRunAll();
          }}
        />
      </Panel.Body>
    </Panel>
  );
}
