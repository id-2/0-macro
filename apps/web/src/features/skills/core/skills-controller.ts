import type {
  CreateRegisteredSkillPayload,
  CreateSkillBindingPayload,
  DeleteSkillBindingResponse,
  RegisteredSkillDetail,
  RegisteredSkillSummary,
  SkillBindingRecord,
  ToggleRegisteredSkillPayload,
  ToggleRegisteredSkillResponse,
  UpdateRegisteredSkillPayload,
} from '@service-storage/skills';
import type { SkillsBroadcastBus } from './skills-broadcast';
import {
  countSkillsByTab,
  filterSkillsCatalog,
  parseSkillTagsInput,
  type SkillDraftFormValues,
  type SkillsFilterTab,
  type SkillsTabCounts,
} from './skills-catalog';

export interface SkillsWorkspaceApiPort {
  listSkills(): Promise<RegisteredSkillSummary[]>;
  getSkill(skillId: string): Promise<RegisteredSkillDetail>;
  createSkill(
    payload: CreateRegisteredSkillPayload
  ): Promise<RegisteredSkillDetail>;
  updateSkill(
    skillId: string,
    payload: UpdateRegisteredSkillPayload
  ): Promise<RegisteredSkillDetail>;
  archiveSkill(
    skillId: string
  ): Promise<{ skillId: string; archivedAt: string }>;
  toggleSkill(
    skillId: string,
    payload: ToggleRegisteredSkillPayload
  ): Promise<ToggleRegisteredSkillResponse>;
  createBinding(
    payload: CreateSkillBindingPayload
  ): Promise<SkillBindingRecord>;
  deleteBinding(bindingId: string): Promise<DeleteSkillBindingResponse>;
}

export interface SkillsControllerSnapshot {
  items: RegisteredSkillSummary[];
  filteredItems: RegisteredSkillSummary[];
  counts: SkillsTabCounts;
  tab: SkillsFilterTab;
  query: string;
  selectedSkillId: string | undefined;
  selectedDetail: RegisteredSkillDetail | undefined;
  invalidationCount: number;
}

function detailToSummary(
  detail: RegisteredSkillDetail
): RegisteredSkillSummary {
  return {
    id: detail.id,
    slug: detail.slug,
    scopeKind: detail.scopeKind,
    ownerUserId: detail.ownerUserId,
    ownerTeamId: detail.ownerTeamId,
    extensionPackageId: detail.extensionPackageId,
    forkedFromSkillId: detail.forkedFromSkillId,
    title: detail.title,
    description: detail.description,
    tags: detail.tags,
    latestRevisionId: detail.latestRevisionId,
    latestRevisionNumber: detail.latestRevisionNumber,
    latestContentSha256: detail.latestContentSha256,
    enabled: detail.enabled,
    pinnedRevisionId: detail.pinnedRevisionId,
    activeBindingsCount: detail.activeBindingsCount,
    createdAt: detail.createdAt,
    updatedAt: detail.updatedAt,
    archivedAt: detail.archivedAt,
  };
}

/**
 * Pure headless state controller for the `/app/skills` workspace.
 * Coordinates filtering, optimistic runtime toggles with rollback, starter forking,
 * immutable revision publishing, target bindings, and live cross-tab `BroadcastChannel` sync.
 */
export function createSkillsWorkspaceController(deps: {
  api: SkillsWorkspaceApiPort;
  bus: SkillsBroadcastBus;
}) {
  let items: RegisteredSkillSummary[] = [];
  let tab: SkillsFilterTab = 'all';
  let query = '';
  let selectedSkillId: string | undefined;
  let selectedDetail: RegisteredSkillDetail | undefined;
  let invalidationCount = 0;
  const listeners = new Set<() => void>();

  function notifyListeners(): void {
    for (const listener of listeners) {
      listener();
    }
  }

  function subscribe(listener: () => void): () => void {
    listeners.add(listener);
    return () => {
      listeners.delete(listener);
    };
  }

  const unsubscribe = deps.bus.subscribe((event) => {
    invalidationCount += 1;
    if (event.type === 'skill-toggled') {
      items = items.map((item) =>
        item.id === event.skillId
          ? { ...item, enabled: event.enabled, updatedAt: event.updatedAt }
          : item
      );
      if (selectedDetail && selectedDetail.id === event.skillId) {
        selectedDetail = {
          ...selectedDetail,
          enabled: event.enabled,
          updatedAt: event.updatedAt,
        };
      }
    }
    notifyListeners();
  });

  function snapshot(): SkillsControllerSnapshot {
    return {
      items,
      filteredItems: filterSkillsCatalog(items, { tab, query }),
      counts: countSkillsByTab(items),
      tab,
      query,
      selectedSkillId,
      selectedDetail,
      invalidationCount,
    };
  }

  async function refresh(): Promise<SkillsControllerSnapshot> {
    items = await deps.api.listSkills();
    if (!selectedSkillId && items[0]) {
      selectedSkillId = items[0].id;
    }
    if (selectedSkillId) {
      selectedDetail = await deps.api.getSkill(selectedSkillId);
    }
    return snapshot();
  }

  async function selectSkill(skillId: string): Promise<RegisteredSkillDetail> {
    selectedSkillId = skillId;
    const detail = await deps.api.getSkill(skillId);
    selectedDetail = detail;
    return detail;
  }

  function setTab(nextTab: SkillsFilterTab): SkillsControllerSnapshot {
    tab = nextTab;
    return snapshot();
  }

  function setQuery(nextQuery: string): SkillsControllerSnapshot {
    query = nextQuery;
    return snapshot();
  }

  async function toggleSkill(
    skillId: string,
    enabled: boolean
  ): Promise<ToggleRegisteredSkillResponse> {
    const previousItems = items;
    const previousDetail = selectedDetail;

    items = items.map((item) =>
      item.id === skillId ? { ...item, enabled } : item
    );
    if (selectedDetail && selectedDetail.id === skillId) {
      selectedDetail = { ...selectedDetail, enabled };
    }

    try {
      const res = await deps.api.toggleSkill(skillId, { enabled });
      items = items.map((item) =>
        item.id === skillId
          ? { ...item, enabled: res.enabled, updatedAt: res.updatedAt }
          : item
      );
      if (selectedDetail && selectedDetail.id === skillId) {
        selectedDetail = {
          ...selectedDetail,
          enabled: res.enabled,
          updatedAt: res.updatedAt,
        };
      }
      deps.bus.publish({
        type: 'skill-toggled',
        skillId,
        enabled: res.enabled,
        updatedAt: res.updatedAt,
      });
      return res;
    } catch (error) {
      items = previousItems;
      selectedDetail = previousDetail;
      throw error;
    }
  }

  async function createOrForkSkill(
    draft: SkillDraftFormValues
  ): Promise<RegisteredSkillDetail> {
    const created = await deps.api.createSkill({
      scopeKind: draft.scopeKind,
      ownerTeamId:
        draft.scopeKind === 'team' ? draft.ownerTeamId.trim() || null : null,
      forkFromSkillId: draft.forkFromSkillId ?? null,
      title: draft.title.trim() || null,
      slug: draft.slug.trim() || null,
      description: draft.description.trim(),
      tags: parseSkillTagsInput(draft.tagsInput),
      markdownBody: draft.markdownBody,
    });
    const summary = detailToSummary(created);
    items = [summary, ...items.filter((item) => item.id !== created.id)];
    selectedSkillId = created.id;
    selectedDetail = created;
    deps.bus.publish({
      type: 'skills-mutated',
      skillId: created.id,
      reason: draft.forkFromSkillId ? 'forked' : 'created',
    });
    return created;
  }

  async function publishRevision(
    skillId: string,
    draft: SkillDraftFormValues
  ): Promise<RegisteredSkillDetail> {
    const updated = await deps.api.updateSkill(skillId, {
      title: draft.title.trim(),
      slug: draft.slug.trim() || null,
      description: draft.description.trim(),
      tags: parseSkillTagsInput(draft.tagsInput),
      markdownBody: draft.markdownBody,
    });
    const summary = detailToSummary(updated);
    items = items.map((item) => (item.id === updated.id ? summary : item));
    if (selectedSkillId === updated.id) {
      selectedDetail = updated;
    }
    deps.bus.publish({
      type: 'skills-mutated',
      skillId: updated.id,
      reason: 'updated',
    });
    return updated;
  }

  async function addBinding(
    payload: CreateSkillBindingPayload
  ): Promise<SkillBindingRecord> {
    const binding = await deps.api.createBinding(payload);
    if (selectedSkillId === payload.skillId) {
      selectedDetail = await deps.api.getSkill(payload.skillId);
      if (selectedDetail) {
        const refreshedSummary = detailToSummary(selectedDetail);
        items = items.map((item) =>
          item.id === refreshedSummary.id ? refreshedSummary : item
        );
      }
    }
    deps.bus.publish({
      type: 'skills-mutated',
      skillId: payload.skillId,
      reason: 'binding-changed',
    });
    return binding;
  }

  async function removeBinding(
    skillId: string,
    bindingId: string
  ): Promise<DeleteSkillBindingResponse> {
    const removed = await deps.api.deleteBinding(bindingId);
    if (selectedSkillId === skillId) {
      selectedDetail = await deps.api.getSkill(skillId);
      if (selectedDetail) {
        const refreshedSummary = detailToSummary(selectedDetail);
        items = items.map((item) =>
          item.id === refreshedSummary.id ? refreshedSummary : item
        );
      }
    }
    deps.bus.publish({
      type: 'skills-mutated',
      skillId,
      reason: 'binding-changed',
    });
    return removed;
  }

  async function archiveSkill(
    skillId: string
  ): Promise<{ skillId: string; archivedAt: string }> {
    const res = await deps.api.archiveSkill(skillId);
    items = items.filter((item) => item.id !== skillId);
    if (selectedSkillId === skillId) {
      selectedSkillId = items[0]?.id;
      selectedDetail = selectedSkillId
        ? await deps.api.getSkill(selectedSkillId)
        : undefined;
    }
    deps.bus.publish({
      type: 'skills-mutated',
      skillId,
      reason: 'archived',
    });
    return res;
  }

  function dispose(): void {
    listeners.clear();
    unsubscribe();
    deps.bus.close();
  }

  return {
    snapshot,
    subscribe,
    refresh,
    selectSkill,
    setTab,
    setQuery,
    toggleSkill,
    createOrForkSkill,
    publishRevision,
    archiveSkill,
    addBinding,
    removeBinding,
    dispose,
  };
}
