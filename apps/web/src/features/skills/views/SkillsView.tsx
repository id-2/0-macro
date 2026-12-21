import { t } from '@app/lib/i18n';
import { toast } from '@core/component/Toast/Toast';
import { fireAndForget } from '@core/util/fireAndForget';
import { useQueryAccount } from '@queries/auth/use-query-account';
import type {
  RegisteredSkillDetail,
  SkillBindingTargetKind,
} from '@service-storage/skills';
import { cn } from '@ui';
import { createEffect, createMemo, createSignal } from 'solid-js';
import { SkillCatalogPane } from '../components/SkillCatalogPane';
import {
  SkillEditorDialog,
  type SkillEditorDialogMode,
} from '../components/SkillEditorDialog';
import { SkillInspectorPane } from '../components/SkillInspectorPane';
import {
  buildEditRevisionDraft,
  buildForkDraft,
  countSkillsByTab,
  createEmptySkillDraft,
  filterSkillsCatalog,
  parseSkillTagsInput,
  type SkillDraftFormValues,
  type SkillsFilterTab,
} from '../core/skills-catalog';
import {
  useArchiveSkillMutation,
  useCreateSkillBindingMutation,
  useCreateSkillMutation,
  useDeleteSkillBindingMutation,
  useSkillDetailQuery,
  useSkillsCrossTabSync,
  useSkillsListQuery,
  useToggleSkillMutation,
  useUpdateSkillMutation,
} from '../queries/use-skills';

export interface SkillsInitialParams {
  skillId?: string;
  tab?: SkillsFilterTab;
}

export function SkillsView(props: { initial?: SkillsInitialParams }) {
  const account = useQueryAccount();
  useSkillsCrossTabSync(() => account()?.userId);

  const [tab, setTab] = createSignal<SkillsFilterTab>(
    props.initial?.tab ?? 'all'
  );
  const [query, setQuery] = createSignal('');
  const [selectedSkillId, setSelectedSkillId] = createSignal<
    string | undefined
  >(props.initial?.skillId);
  const [mobileInspectOpen, setMobileInspectOpen] = createSignal(
    Boolean(props.initial?.skillId)
  );
  const [editorMode, setEditorMode] = createSignal<SkillEditorDialogMode>({
    kind: 'closed',
  });
  const [togglingId, setTogglingId] = createSignal<string | undefined>(
    undefined
  );

  const listQuery = useSkillsListQuery();
  const detailQuery = useSkillDetailQuery(selectedSkillId);
  const toggleMutation = useToggleSkillMutation();
  const createMutation = useCreateSkillMutation();
  const updateMutation = useUpdateSkillMutation();
  const archiveMutation = useArchiveSkillMutation();
  const createBindingMutation = useCreateSkillBindingMutation();
  const deleteBindingMutation = useDeleteSkillBindingMutation();

  const allItems = createMemo(() => listQuery.data?.items ?? []);
  const counts = createMemo(() => countSkillsByTab(allItems()));
  const filteredItems = createMemo(() =>
    filterSkillsCatalog(allItems(), { tab: tab(), query: query() })
  );

  createEffect(() => {
    const items = allItems();
    if (!selectedSkillId() && items.length > 0) {
      setSelectedSkillId(items[0]?.id);
    }
  });

  const handleSelectSkill = (skillId: string) => {
    setSelectedSkillId(skillId);
    setMobileInspectOpen(true);
  };

  const handleToggleSkill = async (skillId: string, enabled: boolean) => {
    setTogglingId(skillId);
    try {
      await toggleMutation.mutateAsync({
        skillId,
        body: { enabled },
      });
    } catch {
      toast.failure(t('skills.toggleError'));
    } finally {
      setTogglingId(undefined);
    }
  };

  const handleSubmitEditor = async (values: SkillDraftFormValues) => {
    const current = editorMode();
    if (current.kind === 'closed') return;
    try {
      if (current.kind === 'edit') {
        const updated = await updateMutation.mutateAsync({
          skillId: current.skillId,
          body: {
            title: values.title.trim(),
            slug: values.slug.trim() || null,
            description: values.description.trim(),
            tags: parseSkillTagsInput(values.tagsInput),
            markdownBody: values.markdownBody,
          },
        });
        setSelectedSkillId(updated.id);
      } else {
        const created = await createMutation.mutateAsync({
          scopeKind: values.scopeKind,
          ownerTeamId:
            values.scopeKind === 'team'
              ? values.ownerTeamId.trim() || null
              : null,
          forkFromSkillId: values.forkFromSkillId ?? null,
          title: values.title.trim(),
          slug: values.slug.trim() || null,
          description: values.description.trim(),
          tags: parseSkillTagsInput(values.tagsInput),
          markdownBody: values.markdownBody,
        });
        setSelectedSkillId(created.id);
        setMobileInspectOpen(true);
      }
      setEditorMode({ kind: 'closed' });
    } catch {
      toast.failure(t('skills.saveError'));
    }
  };

  const handleArchive = async (skillId: string) => {
    try {
      await archiveMutation.mutateAsync(skillId);
      const remaining = allItems().filter((item) => item.id !== skillId);
      setSelectedSkillId(remaining[0]?.id);
      setMobileInspectOpen(false);
    } catch {
      toast.failure(t('skills.saveError'));
    }
  };

  const handleAddBinding = async (params: {
    skillId: string;
    targetKind: SkillBindingTargetKind;
    targetId: string;
    pinnedRevisionId?: string;
  }) => {
    try {
      await createBindingMutation.mutateAsync({
        skillId: params.skillId,
        targetKind: params.targetKind,
        targetId: params.targetId,
        pinnedRevisionId: params.pinnedRevisionId ?? null,
      });
    } catch {
      toast.failure(t('skills.bindingError'));
    }
  };

  const handleRemoveBinding = async (skillId: string, bindingId: string) => {
    try {
      await deleteBindingMutation.mutateAsync({ skillId, bindingId });
    } catch {
      toast.failure(t('skills.bindingError'));
    }
  };

  return (
    <div
      class="relative flex h-full min-h-0 w-full flex-col overflow-hidden bg-surface"
      data-testid="skills-view"
    >
      <div class="grid h-full min-h-0 flex-1 grid-cols-1 lg:grid-cols-[minmax(340px,0.95fr)_minmax(420px,1.25fr)]">
        <section
          class={cn(
            'min-h-0 border-r border-edge-subtle',
            mobileInspectOpen() ? 'hidden lg:block' : 'block'
          )}
        >
          <SkillCatalogPane
            items={filteredItems()}
            counts={counts()}
            tab={tab()}
            query={query()}
            selectedSkillId={selectedSkillId()}
            loading={listQuery.isPending}
            error={listQuery.isError}
            togglingId={togglingId()}
            onTabChange={setTab}
            onQueryChange={setQuery}
            onSelectSkill={handleSelectSkill}
            onToggleSkill={(id, enabled) =>
              fireAndForget(handleToggleSkill(id, enabled), 'skills')
            }
            onOpenNewSkill={() =>
              setEditorMode({
                kind: 'create',
                initial: createEmptySkillDraft(),
              })
            }
            onRetry={() => fireAndForget(listQuery.refetch(), 'skills')}
          />
        </section>

        <section
          class={cn(
            'min-h-0',
            mobileInspectOpen() ? 'block' : 'hidden lg:block'
          )}
        >
          <SkillInspectorPane
            detail={detailQuery.data}
            loading={detailQuery.isPending}
            toggling={toggleMutation.isPending}
            bindingBusy={
              createBindingMutation.isPending || deleteBindingMutation.isPending
            }
            onBackMobile={() => setMobileInspectOpen(false)}
            onToggle={(id, enabled) =>
              fireAndForget(handleToggleSkill(id, enabled), 'skills')
            }
            onFork={(detail: RegisteredSkillDetail) =>
              setEditorMode({
                kind: 'fork',
                initial: buildForkDraft(detail),
              })
            }
            onEditRevision={(detail: RegisteredSkillDetail) =>
              setEditorMode({
                kind: 'edit',
                skillId: detail.id,
                initial: buildEditRevisionDraft(detail),
              })
            }
            onArchive={(id) => fireAndForget(handleArchive(id), 'skills')}
            onAddBinding={handleAddBinding}
            onRemoveBinding={(skillId, bindingId) =>
              fireAndForget(handleRemoveBinding(skillId, bindingId), 'skills')
            }
          />
        </section>
      </div>

      <SkillEditorDialog
        mode={editorMode()}
        submitting={createMutation.isPending || updateMutation.isPending}
        onClose={() => setEditorMode({ kind: 'closed' })}
        onSubmit={handleSubmitEditor}
      />
    </div>
  );
}
