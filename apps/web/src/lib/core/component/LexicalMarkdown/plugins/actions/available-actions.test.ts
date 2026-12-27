import { DatabaseQueryNode } from '@rox-one/lexical-core/nodes/DatabaseQueryNode';
import { DocumentCardNode } from '@rox-one/lexical-core/nodes/DocumentCardNode';
import { describe, expect, it } from 'vitest';
import { availableActions } from './available-actions';
import { type Action, ActionCategory } from './types';

const icon = () => null;
const run = () => {};

const actions: Action[] = [
  {
    id: 'database-query',
    name: 'Query',
    keywords: ['query'],
    category: ActionCategory.DATA,
    icon,
    dependencies: [DatabaseQueryNode],
    action: run,
  },
  {
    id: 'database',
    name: 'Database',
    keywords: ['database'],
    category: ActionCategory.DATA,
    icon,
    dependencies: [DocumentCardNode],
    action: run,
  },
  {
    id: 'paragraph',
    name: 'Normal Text',
    keywords: ['paragraph'],
    category: ActionCategory.TEXT,
    icon,
    action: run,
  },
];

describe('slash menu actions', () => {
  it('offers the database answer while databases are on', () => {
    expect(
      availableActions(actions, {
        databasesEnabled: true,
        promptBlocksEnabled: false,
        syncedBlocksEnabled: false,
        hasNodes: () => true,
      }).map((action) => action.id)
    ).toEqual(['database-query', 'database', 'paragraph']);
  });

  it('leaves the database answer out while databases are off', () => {
    expect(
      availableActions(actions, {
        databasesEnabled: false,
        promptBlocksEnabled: false,
        syncedBlocksEnabled: false,
        hasNodes: () => true,
      }).map((action) => action.id)
    ).toEqual(['paragraph']);
  });

  it('leaves out ignored actions and actions whose nodes the editor lacks', () => {
    expect(
      availableActions(actions, {
        databasesEnabled: true,
        promptBlocksEnabled: false,
        syncedBlocksEnabled: false,
        hasNodes: () => false,
      }).map((action) => action.id)
    ).toEqual(['paragraph']);
    expect(
      availableActions(actions, {
        databasesEnabled: true,
        promptBlocksEnabled: false,
        syncedBlocksEnabled: false,
        ignoreActionIds: ['paragraph'],
        hasNodes: () => true,
      }).map((action) => action.id)
    ).toEqual(['database-query', 'database']);
  });

  it('offers prompt blocks only in editors that allow them', () => {
    const withPrompt: Action[] = [
      ...actions,
      {
        id: 'prompt',
        name: 'Prompt',
        keywords: ['prompt'],
        category: ActionCategory.TEXT,
        icon,
        action: run,
      },
    ];
    const ids = (promptBlocksEnabled: boolean) =>
      availableActions(withPrompt, {
        databasesEnabled: false,
        promptBlocksEnabled,
        syncedBlocksEnabled: false,
        hasNodes: () => true,
      }).map((action) => action.id);
    expect(ids(true)).toEqual(['paragraph', 'prompt']);
    expect(ids(false)).toEqual(['paragraph']);
  });

  it('offers synced blocks only once every open tab can read them', () => {
    const withSynced: Action[] = [
      ...actions,
      {
        id: 'synced-block',
        name: 'Synced block',
        keywords: ['synced'],
        category: 'Elements',
        icon,
        action: run,
      },
    ];
    const ids = (syncedBlocksEnabled: boolean) =>
      availableActions(withSynced, {
        databasesEnabled: false,
        promptBlocksEnabled: false,
        syncedBlocksEnabled,
        hasNodes: () => true,
      }).map((action) => action.id);
    expect(ids(true)).toEqual(['paragraph', 'synced-block']);
    expect(ids(false)).toEqual(['paragraph']);
  });
});
