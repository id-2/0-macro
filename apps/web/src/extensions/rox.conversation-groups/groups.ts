// Core sorting, grouping, collapsible sections, and per-item permission-checked
// bulk action engine for `rox.conversation-groups` (B08).

import type {
  Host,
  ObjectRef,
  SessionSnapshot,
  SidebarGroupProjection,
  SidebarTarget,
} from '@rox-one/extension-sdk';

export type SortMode = 'manual' | 'recent' | 'waiting-longest' | 'created';
export type GroupByMode = 'none' | 'status' | 'type' | 'custom';
export type BulkActionKind =
  | 'archive'
  | 'restore'
  | 'mark-read'
  | 'move-to-group';

export interface ConversationItem {
  readonly id: string;
  readonly title: string;
  readonly status: 'active' | 'waiting' | 'archived';
  readonly kind: 'agent' | 'channel';
  readonly updatedAtMs: number;
  readonly createdAtMs: number;
  readonly waitingSinceMs?: number;
  readonly unread: boolean;
  readonly editable: boolean;
}

export interface CustomGroup {
  readonly id: string;
  readonly title: string;
  readonly memberIds: readonly string[];
}

export interface PersistedGroupsState {
  readonly manualOrder: readonly string[];
  readonly customGroups: readonly CustomGroup[];
  readonly collapsedIds: readonly string[];
}

export interface GroupedSection {
  readonly id: string;
  readonly title: string;
  readonly collapsed: boolean;
  readonly items: readonly ConversationItem[];
}

export interface BulkItemOutcome {
  readonly id: string;
  readonly outcome: 'done' | 'refused' | 'unchanged';
  readonly reason?: 'no_permission' | 'already_in_state';
}

export interface BulkActionReport {
  readonly action: BulkActionKind;
  readonly done: readonly string[];
  readonly refused: readonly {
    readonly id: string;
    readonly reason: 'no_permission';
  }[];
  readonly unchanged: readonly string[];
  readonly items: readonly BulkItemOutcome[];
}

export interface BulkMutationAdapter {
  apply(
    item: ConversationItem,
    action: BulkActionKind,
    targetGroupId?: string
  ): Promise<'done' | 'refused' | 'unchanged'>;
}

export interface BulkReplyTarget {
  readonly sessionId: string;
  readonly title: string;
}

export interface BulkReplyItemResult {
  readonly sessionId: string;
  readonly title: string;
  readonly outcome: 'sent' | 'refused' | 'failed';
  readonly reason?: string;
}

export interface BulkReplyReport {
  readonly sent: readonly BulkReplyItemResult[];
  readonly refused: readonly BulkReplyItemResult[];
  readonly failed: readonly BulkReplyItemResult[];
  readonly items: readonly BulkReplyItemResult[];
}

export class GroupsInputError extends Error {
  constructor(
    readonly code: 'EMPTY_GROUP_TITLE' | 'EMPTY_REPLY',
    message: string
  ) {
    super(message);
    this.name = 'GroupsInputError';
  }
}

const EMPTY_STATE: PersistedGroupsState = {
  manualOrder: [],
  customGroups: [],
  collapsedIds: [],
};

export function stateKey(profileId: string): string {
  return `groups-state/${profileId}`;
}

export async function loadGroupsState(
  host: Host
): Promise<PersistedGroupsState> {
  const entry = await host.storage.get<PersistedGroupsState>(
    stateKey(host.context.profileId)
  );
  return entry?.value ?? EMPTY_STATE;
}

export async function saveGroupsState(
  host: Host,
  state: PersistedGroupsState
): Promise<PersistedGroupsState> {
  await host.storage.set(stateKey(host.context.profileId), state);
  return state;
}

/** Moves `dragId` directly before `beforeId` (or to end when `beforeId` is null). */
export function reorderIds(
  current: readonly string[],
  allIds: readonly string[],
  dragId: string,
  beforeId: string | null
): string[] {
  const merged = [
    ...current.filter((id) => allIds.includes(id)),
    ...allIds.filter((id) => !current.includes(id)),
  ];
  const without = merged.filter((id) => id !== dragId);
  if (beforeId === null) {
    without.push(dragId);
    return without;
  }
  const idx = without.indexOf(beforeId);
  if (idx < 0) {
    without.push(dragId);
    return without;
  }
  without.splice(idx, 0, dragId);
  return without;
}

export function sortConversations(
  items: readonly ConversationItem[],
  sortMode: SortMode,
  manualOrder: readonly string[]
): ConversationItem[] {
  const copy = [...items];
  if (sortMode === 'manual') {
    const rank = new Map<string, number>();
    manualOrder.forEach((id, i) => rank.set(id, i));
    return copy.sort((a, b) => {
      const ra = rank.get(a.id) ?? Number.MAX_SAFE_INTEGER;
      const rb = rank.get(b.id) ?? Number.MAX_SAFE_INTEGER;
      if (ra !== rb) return ra - rb;
      return b.updatedAtMs - a.updatedAtMs;
    });
  }
  if (sortMode === 'recent') {
    return copy.sort((a, b) => b.updatedAtMs - a.updatedAtMs);
  }
  if (sortMode === 'waiting-longest') {
    return copy.sort((a, b) => {
      const wa = a.waitingSinceMs ?? Number.MAX_SAFE_INTEGER;
      const wb = b.waitingSinceMs ?? Number.MAX_SAFE_INTEGER;
      if (wa !== wb) return wa - wb;
      return b.updatedAtMs - a.updatedAtMs;
    });
  }
  return copy.sort((a, b) => b.createdAtMs - a.createdAtMs);
}

/** Maps a live `SessionSnapshot` returned by `host.data.sessions.list` into a `ConversationItem`. */
export function snapshotToConversationItem(
  snap: SessionSnapshot,
  index = 0
): ConversationItem {
  const status: ConversationItem['status'] =
    snap.status === 'archived' ||
    snap.status === 'closed' ||
    snap.status === 'done'
      ? 'archived'
      : snap.status === 'waiting' ||
          snap.status === 'permission' ||
          snap.status === 'elicitation' ||
          snap.status === 'stalled'
        ? 'waiting'
        : 'active';
  const orderWeight = -index;
  return {
    id: snap.ref.id,
    title: snap.ref.title || snap.ref.id,
    status,
    kind: 'agent',
    updatedAtMs: orderWeight,
    createdAtMs: orderWeight,
    waitingSinceMs: status === 'waiting' ? index : undefined,
    unread:
      snap.status === 'waiting' ||
      snap.status === 'permission' ||
      snap.status === 'elicitation',
    editable: true,
  };
}

/** Maps host `ObjectRef` items passed to a `sidebarGroup` provider into sortable items. */
export function objectRefsToConversationItems(
  items: readonly ObjectRef[]
): ConversationItem[] {
  return items.map((ref, index) => ({
    id: ref.id,
    title: ref.title || ref.id,
    status: 'active',
    kind: ref.type === 'channel' ? 'channel' : 'agent',
    updatedAtMs: -index,
    createdAtMs: -index,
    unread: false,
    editable: true,
  }));
}

export function createCustomGroup(
  state: PersistedGroupsState,
  title: string,
  id?: string
): PersistedGroupsState {
  const trimmed = title.trim();
  if (trimmed.length === 0) {
    throw new GroupsInputError(
      'EMPTY_GROUP_TITLE',
      'Group title must not be empty'
    );
  }
  const slug =
    id ??
    `grp-${trimmed
      .toLowerCase()
      .replace(/[^a-z0-9]+/g, '-')
      .replace(/^-|-$/g, '')
      .slice(0, 32)}-${state.customGroups.length + 1}`;
  let uniqueId = slug;
  let suffix = 2;
  const taken = new Set(state.customGroups.map((g) => g.id));
  while (taken.has(uniqueId)) {
    uniqueId = `${slug}-${suffix}`;
    suffix += 1;
  }
  return {
    ...state,
    customGroups: [
      ...state.customGroups,
      { id: uniqueId, title: trimmed, memberIds: [] },
    ],
  };
}

export function renameCustomGroup(
  state: PersistedGroupsState,
  groupId: string,
  title: string
): PersistedGroupsState {
  const trimmed = title.trim();
  if (trimmed.length === 0) {
    throw new GroupsInputError(
      'EMPTY_GROUP_TITLE',
      'Group title must not be empty'
    );
  }
  return {
    ...state,
    customGroups: state.customGroups.map((g) =>
      g.id === groupId ? { ...g, title: trimmed } : g
    ),
  };
}

export function deleteCustomGroup(
  state: PersistedGroupsState,
  groupId: string
): PersistedGroupsState {
  return {
    ...state,
    customGroups: state.customGroups.filter((g) => g.id !== groupId),
    collapsedIds: state.collapsedIds.filter((id) => id !== `custom:${groupId}`),
  };
}

export function assignConversationToGroup(
  state: PersistedGroupsState,
  groupId: string | null,
  conversationId: string
): PersistedGroupsState {
  return {
    ...state,
    customGroups: state.customGroups.map((g) => {
      const without = g.memberIds.filter((id) => id !== conversationId);
      if (groupId !== null && g.id === groupId) {
        return { ...g, memberIds: [...without, conversationId] };
      }
      return without.length === g.memberIds.length
        ? g
        : { ...g, memberIds: without };
    }),
  };
}

export function toggleSectionCollapsed(
  state: PersistedGroupsState,
  sectionId: string
): PersistedGroupsState {
  const isCollapsed = state.collapsedIds.includes(sectionId);
  return {
    ...state,
    collapsedIds: isCollapsed
      ? state.collapsedIds.filter((id) => id !== sectionId)
      : [...state.collapsedIds, sectionId],
  };
}

export function buildSections(
  items: readonly ConversationItem[],
  sortMode: SortMode,
  groupBy: GroupByMode,
  state: PersistedGroupsState
): GroupedSection[] {
  const sorted = sortConversations(items, sortMode, state.manualOrder);
  const collapsed = new Set(state.collapsedIds);

  if (groupBy === 'none') {
    return [
      {
        id: 'all',
        title: 'All',
        collapsed: collapsed.has('all'),
        items: sorted,
      },
    ];
  }
  if (groupBy === 'status') {
    const buckets = new Map<string, ConversationItem[]>();
    for (const item of sorted) {
      const list = buckets.get(item.status) ?? [];
      list.push(item);
      buckets.set(item.status, list);
    }
    return [...buckets.entries()].map(([status, bucket]) => ({
      id: `status:${status}`,
      title: status,
      collapsed: collapsed.has(`status:${status}`),
      items: bucket,
    }));
  }
  if (groupBy === 'type') {
    const buckets = new Map<string, ConversationItem[]>();
    for (const item of sorted) {
      const list = buckets.get(item.kind) ?? [];
      list.push(item);
      buckets.set(item.kind, list);
    }
    return [...buckets.entries()].map(([kind, bucket]) => ({
      id: `type:${kind}`,
      title: kind,
      collapsed: collapsed.has(`type:${kind}`),
      items: bucket,
    }));
  }

  // custom groups
  const assigned = new Set<string>();
  const sections: GroupedSection[] = [];
  for (const group of state.customGroups) {
    const memberSet = new Set(group.memberIds);
    const groupItems = sorted.filter((item) => memberSet.has(item.id));
    for (const item of groupItems) assigned.add(item.id);
    sections.push({
      id: `custom:${group.id}`,
      title: group.title,
      collapsed: collapsed.has(`custom:${group.id}`),
      items: groupItems,
    });
  }
  const rest = sorted.filter((item) => !assigned.has(item.id));
  if (rest.length > 0) {
    sections.push({
      id: 'custom:ungrouped',
      title: 'Ungrouped',
      collapsed: collapsed.has('custom:ungrouped'),
      items: rest,
    });
  }
  return sections;
}

export function pruneDeletedIds(
  state: PersistedGroupsState,
  existingIds: ReadonlySet<string>
): PersistedGroupsState {
  return {
    manualOrder: state.manualOrder.filter((id) => existingIds.has(id)),
    customGroups: state.customGroups.map((g) => ({
      ...g,
      memberIds: g.memberIds.filter((id) => existingIds.has(id)),
    })),
    collapsedIds: [...state.collapsedIds],
  };
}

export function createDefaultBulkAdapter(): BulkMutationAdapter {
  return {
    async apply(item, action) {
      if (!item.editable) return 'refused';
      if (action === 'archive') {
        return item.status === 'archived' ? 'unchanged' : 'done';
      }
      if (action === 'restore') {
        return item.status !== 'archived' ? 'unchanged' : 'done';
      }
      if (action === 'mark-read') {
        return !item.unread ? 'unchanged' : 'done';
      }
      return 'done';
    },
  };
}

/**
 * Executes a bulk action across a heterogeneous selection, checking permissions per item.
 * Unauthorized items are refused without mutating them; items already in target state are unchanged.
 */
export async function executeBulkAction(
  host: Host,
  items: readonly ConversationItem[],
  action: BulkActionKind,
  adapter: BulkMutationAdapter = createDefaultBulkAdapter(),
  targetGroupId?: string
): Promise<BulkActionReport> {
  const hasWrite = host.permissions.has('sessions.write');
  const done: string[] = [];
  const refused: { id: string; reason: 'no_permission' }[] = [];
  const unchanged: string[] = [];
  const outcomes: BulkItemOutcome[] = [];

  for (const item of items) {
    if (!hasWrite) {
      refused.push({ id: item.id, reason: 'no_permission' });
      outcomes.push({
        id: item.id,
        outcome: 'refused',
        reason: 'no_permission',
      });
      continue;
    }
    const res = await adapter.apply(item, action, targetGroupId);
    if (res === 'done') {
      done.push(item.id);
      outcomes.push({ id: item.id, outcome: 'done' });
    } else if (res === 'refused') {
      refused.push({ id: item.id, reason: 'no_permission' });
      outcomes.push({
        id: item.id,
        outcome: 'refused',
        reason: 'no_permission',
      });
    } else {
      unchanged.push(item.id);
      outcomes.push({
        id: item.id,
        outcome: 'unchanged',
        reason: 'already_in_state',
      });
    }
  }

  return { action, done, refused, unchanged, items: outcomes };
}

export async function executeBulkReply(
  host: Host,
  targets: readonly BulkReplyTarget[],
  message: string,
  turn = 1
): Promise<BulkReplyReport> {
  const trimmed = message.trim();
  if (trimmed.length === 0) {
    throw new GroupsInputError(
      'EMPTY_REPLY',
      'Reply message must not be empty'
    );
  }
  const hasWrite = host.permissions.has('sessions.write');
  const sent: BulkReplyItemResult[] = [];
  const refused: BulkReplyItemResult[] = [];
  const failed: BulkReplyItemResult[] = [];
  const items: BulkReplyItemResult[] = [];

  if (!hasWrite) {
    for (const target of targets) {
      const entry: BulkReplyItemResult = {
        sessionId: target.sessionId,
        title: target.title,
        outcome: 'refused',
        reason: 'permission_denied',
      };
      refused.push(entry);
      items.push(entry);
    }
    return { sent, refused, failed, items };
  }

  const stamp = Date.now();
  const settled = await Promise.allSettled(
    targets.map(async (target) => {
      await host.data.sessions.submit({
        sessionId: target.sessionId,
        turn,
        cardId: `bulk-reply-${target.sessionId}-${turn}-${stamp}`,
        value: { text: trimmed },
      });
      return target;
    })
  );

  settled.forEach((result, idx) => {
    const target = targets[idx]!;
    if (result.status === 'fulfilled') {
      const entry: BulkReplyItemResult = {
        sessionId: target.sessionId,
        title: target.title,
        outcome: 'sent',
      };
      sent.push(entry);
      items.push(entry);
      return;
    }
    const err = result.reason as
      | { code?: string; message?: string }
      | undefined;
    const code = typeof err?.code === 'string' ? err.code : undefined;
    const isRefused =
      code === 'permission_denied' ||
      code === 'permission_revoked' ||
      code === 'forbidden';
    const entry: BulkReplyItemResult = {
      sessionId: target.sessionId,
      title: target.title,
      outcome: isRefused ? 'refused' : 'failed',
      reason: code ?? (err?.message || 'submit_failed'),
    };
    if (isRefused) {
      refused.push(entry);
    } else {
      failed.push(entry);
    }
    items.push(entry);
  });

  return { sent, refused, failed, items };
}

export async function projectSidebarGroups(
  host: Host,
  context: {
    readonly target: SidebarTarget;
    readonly items: readonly ObjectRef[];
  },
  onOpenBulkReply?: (itemIds: readonly string[]) => void
): Promise<SidebarGroupProjection> {
  if (context.target !== 'conversations') {
    return { groups: [] };
  }
  const sortMode =
    (host.settings.get<string>('sort-mode') as SortMode) ?? 'recent';
  const groupBy =
    (host.settings.get<string>('group-by') as GroupByMode) ?? 'status';
  let state = EMPTY_STATE;
  try {
    state = await loadGroupsState(host);
  } catch {
    state = EMPTY_STATE;
  }
  const convItems = objectRefsToConversationItems(context.items);
  const sections = buildSections(convItems, sortMode, groupBy, state);
  const bulkActions: NonNullable<
    SidebarGroupProjection['bulkActions']
  >[number][] = [];

  if (host.permissions.has('sessions.write')) {
    bulkActions.push({
      id: 'open-bulk-reply',
      label: host.ui.t('action_open_bulk_reply'),
      run: async (itemIds) => {
        onOpenBulkReply?.(itemIds);
        await host.ui.open('groups-rail');
      },
    });
  }

  return {
    groups: sections.map((section) => ({
      id: section.id,
      label: section.title,
      itemIds: section.items.map((item) => item.id),
      badgeCount: section.items.length,
      collapsed: section.collapsed,
    })),
    bulkActions,
  };
}

export async function deleteAllGroupsData(host: Host): Promise<number> {
  const keys = await host.storage.list({ prefix: 'groups-state/' });
  for (const key of keys) {
    await host.storage.delete(key);
  }
  return keys.length;
}
