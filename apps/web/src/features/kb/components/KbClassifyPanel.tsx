import { t } from '@app/lib/i18n';
import FolderSimpleIcon from '@icon/system/regular/folder-simple.svg';
import SparkleIcon from '@icon/system/regular/sparkle.svg';
import TagIcon from '@icon/system/regular/tag.svg';
import { Badge, Button } from '@ui';
import { Skeleton } from '@ui/components/Skeleton';
import { For, Show } from 'solid-js';

export interface KbClassifyGroupCandidate {
  groupId: string;
  groupName: string;
  score: number;
  reasons: readonly string[];
}

export interface KbClassifyTagCandidate {
  optionId?: string | null;
  name: string;
  color?: string | null;
  score: number;
}

export interface KbClassifyPanelProps {
  suggestedGroups?: readonly KbClassifyGroupCandidate[];
  suggestedTags?: readonly KbClassifyTagCandidate[];
  hasLoaded?: boolean;
  isClassifying?: boolean;
  isMutating?: boolean;
  onRunClassify: () => void;
  onMoveToGroup: (groupId: string) => void;
  onReplicateToGroup: (groupId: string) => void;
  onApplyTag: (tagName: string) => void;
}

export function KbClassifyPanel(props: KbClassifyPanelProps) {
  const groups = () => props.suggestedGroups ?? [];
  const tags = () => props.suggestedTags ?? [];

  return (
    <div
      class="flex flex-col gap-2.5 border-t border-edge-subtle pt-3"
      data-testid="kb-classify-panel"
    >
      <div class="flex items-center justify-between gap-2">
        <div class="min-w-0">
          <div class="flex items-center gap-1.5 text-xs font-semibold text-ink">
            <SparkleIcon class="size-3.5 shrink-0 text-accent" />
            <span>{t('kb.inspectorClassifyTitle')}</span>
          </div>
          <p class="text-[11px] text-ink-extra-muted">
            {t('kb.inspectorClassifyHint')}
          </p>
        </div>

        <Button
          size="xs"
          variant="secondary"
          data-testid="kb-classify-btn"
          disabled={props.isClassifying || props.isMutating}
          onClick={() => props.onRunClassify()}
        >
          {t('kb.actionClassify')}
        </Button>
      </div>

      <Show when={props.isClassifying}>
        <Skeleton.Root
          label={t('common.loading')}
          class="flex flex-col gap-1.5"
        >
          <Skeleton.Box class="h-8 w-full" />
          <Skeleton.Box class="h-8 w-full" />
        </Skeleton.Root>
      </Show>

      <Show when={!props.isClassifying && props.hasLoaded}>
        <Show
          when={groups().length > 0 || tags().length > 0}
          fallback={
            <p
              class="text-[11px] text-ink-muted"
              data-testid="kb-classify-empty"
            >
              {t('kb.inspectorClassifyEmpty')}
            </p>
          }
        >
          <Show when={groups().length > 0}>
            <div class="flex flex-col gap-1.5">
              <span class="text-[11px] font-medium text-ink-muted">
                {t('kb.inspectorClassifyGroupsLabel')}
              </span>
              <For each={groups()}>
                {(candidate) => (
                  <div
                    data-testid={`kb-classify-group-${candidate.groupId}`}
                    class="flex flex-wrap items-center justify-between gap-2 rounded-md border border-edge-subtle bg-surface-subtle px-2.5 py-1.5"
                  >
                    <div class="flex min-w-0 items-center gap-1.5">
                      <FolderSimpleIcon class="size-3.5 shrink-0 text-ink-muted" />
                      <span class="truncate font-medium text-ink">
                        {candidate.groupName}
                      </span>
                      <Badge size="sm" variant="secondary">
                        {Math.round(candidate.score * 100)}%
                      </Badge>
                    </div>
                    <div class="flex items-center gap-1">
                      <Button
                        size="xs"
                        variant="primary"
                        disabled={props.isMutating}
                        data-testid={`kb-classify-move-${candidate.groupId}`}
                        aria-label={t('kb.inspectorClassifyMoveAction', {
                          group: candidate.groupName,
                        })}
                        onClick={() => props.onMoveToGroup(candidate.groupId)}
                      >
                        {t('kb.actionFileToGroup')}
                      </Button>
                      <Button
                        size="xs"
                        variant="ghost"
                        disabled={props.isMutating}
                        data-testid={`kb-classify-replicate-${candidate.groupId}`}
                        aria-label={t('kb.inspectorClassifyReplicateAction', {
                          group: candidate.groupName,
                        })}
                        onClick={() =>
                          props.onReplicateToGroup(candidate.groupId)
                        }
                      >
                        {t('kb.actionReplicateToGroup')}
                      </Button>
                    </div>
                  </div>
                )}
              </For>
            </div>
          </Show>

          <Show when={tags().length > 0}>
            <div class="flex flex-col gap-1.5">
              <span class="text-[11px] font-medium text-ink-muted">
                {t('kb.inspectorClassifyTagsLabel')}
              </span>
              <div class="flex flex-wrap gap-1.5">
                <For each={tags()}>
                  {(tag) => (
                    <Button
                      size="xs"
                      variant="secondary"
                      disabled={props.isMutating}
                      data-testid={`kb-classify-tag-${tag.name}`}
                      aria-label={t('kb.inspectorClassifyApplyTagAction', {
                        tag: tag.name,
                      })}
                      onClick={() => props.onApplyTag(tag.name)}
                    >
                      <TagIcon class="size-3" />
                      <span>{tag.name}</span>
                      <span class="text-[10px] text-ink-muted">
                        {Math.round(tag.score * 100)}%
                      </span>
                    </Button>
                  )}
                </For>
              </div>
            </div>
          </Show>
        </Show>
      </Show>
    </div>
  );
}
