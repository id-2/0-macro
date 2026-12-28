import type { Action } from './types';

/** The slash-menu entries this editor offers, in their listed order. */
/** Actions that add nodes an app build from before them would delete. */
const NEW_BLOCK_ACTION_IDS = new Set(['synced-block', 'callout', 'toggle']);

export function availableActions(
  actions: readonly Action[],
  options: {
    databasesEnabled: boolean;
    promptBlocksEnabled: boolean;
    newBlocksEnabled: boolean;
    ignoreActionIds?: readonly string[];
    hasNodes: (dependencies: NonNullable<Action['dependencies']>) => boolean;
  }
): Action[] {
  return actions.filter((action) => {
    if (
      (action.id === 'database-query' || action.id === 'database') &&
      !options.databasesEnabled
    )
      return false;
    if (action.id === 'prompt' && !options.promptBlocksEnabled) return false;
    if (NEW_BLOCK_ACTION_IDS.has(action.id) && !options.newBlocksEnabled)
      return false;
    if (options.ignoreActionIds?.includes(action.id)) return false;
    const { dependencies } = action;
    if (dependencies === undefined || dependencies.length === 0) return true;
    return options.hasNodes(dependencies);
  });
}
