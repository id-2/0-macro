import { parseCommaList } from './file-capture';

export interface KbGroupLike {
  projectId: string;
  kbDatabaseId: string;
  parentProjectId?: string | null;
  name: string;
  isInboxGroup: boolean;
  recordCount: number;
}

export interface KbFlattenedGroupOption {
  projectId: string;
  name: string;
  pathLabel: string;
  depth: number;
}

export type KbSmartRuleActionPayload =
  | { kind: 'add_tags'; tags: string[] }
  | { kind: 'replicate_to_group'; groupId: string }
  | { kind: 'move_to_group'; groupId: string }
  | { kind: 'run_routine'; routineId: string };

/** Build depth-ordered hierarchical group options (`Parent / Subgroup`) for a database. */
export function flattenDatabaseGroups(
  groups: readonly KbGroupLike[],
  databaseId: string
): KbFlattenedGroupOption[] {
  const dbGroups = groups.filter(
    (g) => g.kbDatabaseId === databaseId && !g.isInboxGroup
  );
  const byId = new Map(dbGroups.map((g) => [g.projectId, g]));
  const childrenByParent = new Map<string, KbGroupLike[]>();
  const roots: KbGroupLike[] = [];

  for (const group of dbGroups) {
    if (group.parentProjectId && byId.has(group.parentProjectId)) {
      const existing = childrenByParent.get(group.parentProjectId) ?? [];
      existing.push(group);
      childrenByParent.set(group.parentProjectId, existing);
    } else {
      roots.push(group);
    }
  }

  const sortByName = (a: KbGroupLike, b: KbGroupLike) =>
    a.name.localeCompare(b.name);
  roots.sort(sortByName);
  for (const list of childrenByParent.values()) {
    list.sort(sortByName);
  }

  const result: KbFlattenedGroupOption[] = [];
  const visited = new Set<string>();

  const visit = (node: KbGroupLike, depth: number, ancestry: string[]) => {
    if (visited.has(node.projectId)) return;
    visited.add(node.projectId);
    const nextPath = [...ancestry, node.name];
    result.push({
      projectId: node.projectId,
      name: node.name,
      pathLabel: nextPath.join(' / '),
      depth,
    });
    for (const child of childrenByParent.get(node.projectId) ?? []) {
      visit(child, depth + 1, nextPath);
    }
  };

  for (const root of roots) {
    visit(root, 0, []);
  }

  return result;
}

/** Return candidate groups in the record's database where the record can still be replicated. */
export function getAvailableReplicantGroups(
  groups: readonly KbGroupLike[],
  record: {
    kbDatabaseId: string;
    groupId?: string | null;
    replicantGroupIds?: readonly string[];
  }
): KbFlattenedGroupOption[] {
  const excluded = new Set<string>();
  if (record.groupId) excluded.add(record.groupId);
  for (const id of record.replicantGroupIds ?? []) {
    excluded.add(id);
  }
  return flattenDatabaseGroups(groups, record.kbDatabaseId).filter(
    (g) => !excluded.has(g.projectId)
  );
}

/** Resolve active Replicant group memberships to their display entries. */
export function resolveActiveReplicantGroups(
  groups: readonly KbGroupLike[],
  databaseId: string,
  replicantGroupIds: readonly string[]
): KbFlattenedGroupOption[] {
  if (replicantGroupIds.length === 0) return [];
  const flattened = flattenDatabaseGroups(groups, databaseId);
  const byId = new Map(flattened.map((g) => [g.projectId, g]));
  return replicantGroupIds.map(
    (id) =>
      byId.get(id) ?? {
        projectId: id,
        name: id,
        pathLabel: id,
        depth: 0,
      }
  );
}

/** Build validated Smart Rule actions from dialog form inputs. */
export function buildSmartRuleActions(draft: {
  addTagsRaw: string;
  groupActionKind: 'none' | 'replicate_to_group' | 'move_to_group';
  targetGroupId: string;
  routineId: string;
}): KbSmartRuleActionPayload[] {
  const actions: KbSmartRuleActionPayload[] = [];
  const tags = parseCommaList(draft.addTagsRaw);
  if (tags.length > 0) {
    actions.push({ kind: 'add_tags', tags });
  }
  const groupId = draft.targetGroupId.trim();
  if (draft.groupActionKind === 'replicate_to_group' && groupId.length > 0) {
    actions.push({ kind: 'replicate_to_group', groupId });
  } else if (draft.groupActionKind === 'move_to_group' && groupId.length > 0) {
    actions.push({ kind: 'move_to_group', groupId });
  }
  const routineId = draft.routineId.trim();
  if (routineId.length > 0) {
    actions.push({ kind: 'run_routine', routineId });
  }
  return actions;
}
