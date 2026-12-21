import { t } from '@app/lib/i18n';
import FolderSimpleIcon from '@icon/system/regular/folder-simple.svg';
import { Badge, Button } from '@ui';
import { createEffect, createMemo, createSignal, For, Show } from 'solid-js';
import {
  getAvailableReplicantGroups,
  type KbGroupLike,
  resolveActiveReplicantGroups,
} from '../core/kb-organization';

export interface KbReplicantsControlProps {
  databaseId: string;
  primaryGroupId?: string | null;
  replicantGroupIds: readonly string[];
  groups: readonly KbGroupLike[];
  disabled?: boolean;
  onAddReplicant: (groupId: string) => void;
  onRemoveReplicant: (groupId: string) => void;
  onRevealGroup?: (groupId: string) => void;
}

export function KbReplicantsControl(props: KbReplicantsControlProps) {
  const [selectedGroupId, setSelectedGroupId] = createSignal('');

  const activeReplicants = createMemo(() =>
    resolveActiveReplicantGroups(
      props.groups,
      props.databaseId,
      props.replicantGroupIds
    )
  );

  const availableGroups = createMemo(() =>
    getAvailableReplicantGroups(props.groups, {
      kbDatabaseId: props.databaseId,
      groupId: props.primaryGroupId,
      replicantGroupIds: props.replicantGroupIds,
    })
  );

  createEffect(() => {
    const candidates = availableGroups();
    const current = selectedGroupId();
    if (!candidates.some((c) => c.projectId === current)) {
      setSelectedGroupId(candidates[0]?.projectId ?? '');
    }
  });

  return (
    <div
      class="flex flex-col gap-2 border-t border-edge-subtle pt-3"
      data-testid="kb-replicants-section"
    >
      <div class="flex items-center justify-between gap-2">
        <span class="text-[11px] font-medium text-ink-muted">
          {t('kb.inspectorReplicantsLabel')}
        </span>
        <Show when={activeReplicants().length > 0}>
          <Badge size="sm" variant="accent" data-testid="kb-replicant-badge">
            {t('kb.badgeReplicant')}
          </Badge>
        </Show>
      </div>

      <Show
        when={activeReplicants().length > 0}
        fallback={
          <p class="text-[11px] text-ink-extra-muted">
            {t('kb.inspectorNoReplicants')}
          </p>
        }
      >
        <div class="flex flex-wrap gap-1.5">
          <For each={activeReplicants()}>
            {(group) => (
              <Badge
                variant="secondary"
                class="gap-1"
                data-testid={`kb-replicant-chip-${group.projectId}`}
              >
                <FolderSimpleIcon class="size-3" />
                <button
                  type="button"
                  onClick={() => props.onRevealGroup?.(group.projectId)}
                  class="hover:underline"
                >
                  {group.pathLabel}
                </button>
                <button
                  type="button"
                  aria-label={t('kb.actionRemoveReplicant', {
                    group: group.pathLabel,
                  })}
                  data-testid={`kb-remove-replicant-${group.projectId}`}
                  disabled={props.disabled}
                  onClick={() => props.onRemoveReplicant(group.projectId)}
                  class="ml-0.5 hover:text-ink"
                >
                  ×
                </button>
              </Badge>
            )}
          </For>
        </div>
      </Show>

      <Show when={availableGroups().length > 0}>
        <div class="flex items-center gap-1.5">
          <select
            value={selectedGroupId()}
            aria-label={t('kb.actionReplicateToGroup')}
            data-testid="kb-replicate-group-select"
            disabled={props.disabled}
            onChange={(e) => setSelectedGroupId(e.currentTarget.value)}
            class="min-w-0 flex-1 rounded-md border border-edge bg-surface px-2 py-1 text-xs text-ink"
          >
            <For each={availableGroups()}>
              {(opt) => <option value={opt.projectId}>{opt.pathLabel}</option>}
            </For>
          </select>
          <Button
            size="xs"
            variant="secondary"
            data-testid="kb-replicate-group-btn"
            disabled={props.disabled || !selectedGroupId()}
            onClick={() => {
              const target = selectedGroupId();
              if (target) props.onAddReplicant(target);
            }}
          >
            {t('kb.actionReplicateToGroup')}
          </Button>
        </div>
      </Show>
    </div>
  );
}
