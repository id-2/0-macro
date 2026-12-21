import { describe, expect, it } from 'vitest';
import {
  buildSmartRuleActions,
  flattenDatabaseGroups,
  getAvailableReplicantGroups,
  type KbGroupLike,
  resolveActiveReplicantGroups,
} from './kb-organization';

const SAMPLE_GROUPS: KbGroupLike[] = [
  {
    projectId: 'grp-inbox',
    kbDatabaseId: 'db-1',
    parentProjectId: null,
    name: 'Inbox',
    isInboxGroup: true,
    recordCount: 3,
  },
  {
    projectId: 'grp-eng',
    kbDatabaseId: 'db-1',
    parentProjectId: 'proj-root',
    name: 'Engineering',
    isInboxGroup: false,
    recordCount: 4,
  },
  {
    projectId: 'grp-arch',
    kbDatabaseId: 'db-1',
    parentProjectId: 'grp-eng',
    name: 'Architecture',
    isInboxGroup: false,
    recordCount: 2,
  },
  {
    projectId: 'grp-fin',
    kbDatabaseId: 'db-1',
    parentProjectId: 'proj-root',
    name: 'Finance',
    isInboxGroup: false,
    recordCount: 1,
  },
  {
    projectId: 'grp-other-db',
    kbDatabaseId: 'db-2',
    parentProjectId: null,
    name: 'External',
    isInboxGroup: false,
    recordCount: 5,
  },
];

describe('KB group hierarchy, Replicants, and Smart Rule helpers', () => {
  it('flattens nested groups in depth-first path order and excludes inbox and other DBs', () => {
    const flat = flattenDatabaseGroups(SAMPLE_GROUPS, 'db-1');
    expect(flat).toEqual([
      {
        projectId: 'grp-eng',
        name: 'Engineering',
        pathLabel: 'Engineering',
        depth: 0,
      },
      {
        projectId: 'grp-arch',
        name: 'Architecture',
        pathLabel: 'Engineering / Architecture',
        depth: 1,
      },
      {
        projectId: 'grp-fin',
        name: 'Finance',
        pathLabel: 'Finance',
        depth: 0,
      },
    ]);
  });

  it('filters primary and existing replicant groups from available replicant targets', () => {
    const available = getAvailableReplicantGroups(SAMPLE_GROUPS, {
      kbDatabaseId: 'db-1',
      groupId: 'grp-eng',
      replicantGroupIds: ['grp-fin'],
    });
    expect(available.map((g) => g.projectId)).toEqual(['grp-arch']);

    const active = resolveActiveReplicantGroups(SAMPLE_GROUPS, 'db-1', [
      'grp-arch',
    ]);
    expect(active[0]?.pathLabel).toBe('Engineering / Architecture');
  });

  it('builds combined Smart Rule tag and group actions', () => {
    expect(
      buildSmartRuleActions({
        addTagsRaw: 'invoice, q4',
        groupActionKind: 'replicate_to_group',
        targetGroupId: 'grp-fin',
        routineId: 'routine-1',
      })
    ).toEqual([
      { kind: 'add_tags', tags: ['invoice', 'q4'] },
      { kind: 'replicate_to_group', groupId: 'grp-fin' },
      { kind: 'run_routine', routineId: 'routine-1' },
    ]);

    expect(
      buildSmartRuleActions({
        addTagsRaw: '',
        groupActionKind: 'move_to_group',
        targetGroupId: 'grp-arch',
        routineId: '  ',
      })
    ).toEqual([{ kind: 'move_to_group', groupId: 'grp-arch' }]);
  });
});
