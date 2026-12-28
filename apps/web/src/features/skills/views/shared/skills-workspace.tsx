import { interfaceLanguage, t } from '@app/lib/i18n';
import { toast } from '@core/component/Toast/Toast';
import { fireAndForget } from '@core/util/fireAndForget';
import { useQueryAccount } from '@queries/auth/use-query-account';
import { queryReadyGate } from '@queries/gate';
import { useUserTeamsQuery } from '@queries/team/teams';
import type { RegisteredSkillDetail } from '@service-storage/skills';
import { createMediaQuery } from '@solid-primitives/media';
import { cn } from '@ui';
import {
  type Component,
  createEffect,
  createMemo,
  createSignal,
  Show,
} from 'solid-js';
import { Dynamic } from 'solid-js/web';
import type { AddSkillBinding } from '../../components/SkillBindings';
import {
  SkillCatalogPane,
  skillsTabLabel,
} from '../../components/SkillCatalogPane';
import {
  SkillEditorDialog,
  type SkillEditorDialogMode,
} from '../../components/SkillEditorDialog';
import { SkillInspectorPane } from '../../components/SkillInspectorPane';
import { skillDisplayText } from '../../core/builtin-skills';
import {
  buildEditRevisionDraft,
  buildForkDraft,
  countSkillsByTab,
  createEmptySkillDraft,
  filterSkillsCatalog,
  openSkillVisibility,
  parseSkillTagsInput,
  type SkillDraftFormValues,
  type SkillsFilterTab,
} from '../../core/skills-catalog';
import { useBindingTargets } from '../../queries/use-binding-targets';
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
} from '../../queries/use-skills';

export interface SkillsInitialParams {
  skillId?: string;
  tab?: SkillsFilterTab;
}

export interface SkillsHeaderProps {
  /** One pane shows the open skill instead of the list. */
  skillOpen: boolean;
  /** The open skill's name, once it is known. */
  skillTitle: string | undefined;
  onCloseSkill(): void;
  onNewSkill(): void;
}

/** A copy is the person's own, so it is named in their language. */
function copyTextOf(source: RegisteredSkillDetail) {
  const { title, description } = skillDisplayText(source, interfaceLanguage());
  return { title: t('skills.copyTitle', { title }), description };
}

/** The list beside the open skill, or one of them at a time when narrow. */
export function SkillsWorkspace(props: {
  initial?: SkillsInitialParams;
  /** Replaces the panes' own title, New, and Back with the shell's header. */
  header?: Component<SkillsHeaderProps>;
}) {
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

  const headerInShell = () => Boolean(props.header);
  // Tailwind's `lg`, where the list and the skill sit side by side.
  const twoPanes = createMediaQuery('(min-width: 64rem)');

  const listQuery = useSkillsListQuery();
  const detailQuery = useSkillDetailQuery(selectedSkillId);
  const toggleMutation = useToggleSkillMutation();
  const createMutation = useCreateSkillMutation();
  const updateMutation = useUpdateSkillMutation();
  const archiveMutation = useArchiveSkillMutation();
  const createBindingMutation = useCreateSkillBindingMutation();
  const deleteBindingMutation = useDeleteSkillBindingMutation();

  const bindingTargets = useBindingTargets();
  const teamsQuery = useUserTeamsQuery();
  const teams = () =>
    queryReadyGate(teamsQuery)
      ? teamsQuery.data.map(({ id, name }) => ({ id, name }))
      : undefined;

  // Reading a query's data before it is ready would suspend the whole view.
  const allItems = createMemo(() =>
    queryReadyGate(listQuery) ? listQuery.data.items : []
  );
  const detail = () =>
    queryReadyGate(detailQuery) ? detailQuery.data : undefined;
  const counts = createMemo(() => countSkillsByTab(allItems()));
  const filteredItems = createMemo(() =>
    filterSkillsCatalog(allItems(), { tab: tab(), query: query() }, (skill) =>
      skillDisplayText(skill, interfaceLanguage())
    )
  );
  const visibility = () =>
    openSkillVisibility(allItems(), filteredItems(), selectedSkillId(), tab());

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

  const handleAddBinding: AddSkillBinding = async (params) => {
    try {
      await createBindingMutation.mutateAsync({
        skillId: params.skillId,
        targetKind: params.targetKind,
        targetId: params.targetId,
        pinnedRevisionId: params.pinnedRevisionId ?? null,
      });
      return true;
    } catch {
      toast.failure(t('skills.bindingError'));
      return false;
    }
  };

  const handleRemoveBinding = async (skillId: string, bindingId: string) => {
    try {
      await deleteBindingMutation.mutateAsync({ skillId, bindingId });
    } catch {
      toast.failure(t('skills.bindingError'));
    }
  };

  const openNewSkill = () =>
    setEditorMode({ kind: 'create', initial: createEmptySkillDraft() });
  const openTitle = () => {
    const open = detail();
    return open && skillDisplayText(open, interfaceLanguage()).title;
  };

  return (
    <div
      class={cn(
        'relative flex h-full min-h-0 w-full flex-col overflow-hidden bg-surface',
        headerInShell() && 'pt-(--mobile-content-inset-top)'
      )}
      data-testid="skills-view"
    >
      <Show when={props.header}>
        <Dynamic
          component={props.header}
          skillOpen={mobileInspectOpen() && !twoPanes()}
          skillTitle={openTitle()}
          onCloseSkill={() => setMobileInspectOpen(false)}
          onNewSkill={openNewSkill}
        />
      </Show>
      <div
        class="grid h-full min-h-0 flex-1 grid-cols-1 lg:grid-cols-[minmax(340px,0.8fr)_minmax(420px,1.4fr)]"
        // The view already clears the header, so an empty state must not again.
        style={{
          '--mobile-content-inset-top': headerInShell() ? '0px' : undefined,
        }}
      >
        <section
          class={cn(
            'min-h-0 border-edge-muted lg:border-r',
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
            error={listQuery.isLoadingError}
            togglingId={togglingId()}
            onTabChange={setTab}
            onQueryChange={setQuery}
            onSelectSkill={handleSelectSkill}
            onToggleSkill={(id, enabled) =>
              fireAndForget(handleToggleSkill(id, enabled), 'skills')
            }
            onOpenNewSkill={openNewSkill}
            headerInShell={headerInShell()}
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
            detail={detail()}
            loading={
              listQuery.isPending ||
              (Boolean(selectedSkillId()) && detailQuery.isPending)
            }
            error={detailQuery.isLoadingError}
            visibility={visibility()}
            tabLabel={skillsTabLabel(tab())}
            targets={bindingTargets()}
            currentUserId={account()?.userId}
            onShowInList={() => {
              setTab('all');
              setQuery('');
            }}
            onRetry={() => fireAndForget(detailQuery.refetch(), 'skills')}
            toggling={toggleMutation.isPending}
            bindingBusy={
              createBindingMutation.isPending || deleteBindingMutation.isPending
            }
            onBackMobile={() => setMobileInspectOpen(false)}
            backInShell={headerInShell()}
            onToggle={(id, enabled) =>
              fireAndForget(handleToggleSkill(id, enabled), 'skills')
            }
            onFork={(detail: RegisteredSkillDetail) =>
              setEditorMode({
                kind: 'fork',
                initial: buildForkDraft(detail, copyTextOf(detail)),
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
        teams={teams()}
        submitting={createMutation.isPending || updateMutation.isPending}
        onClose={() => setEditorMode({ kind: 'closed' })}
        onSubmit={handleSubmitEditor}
      />
    </div>
  );
}
