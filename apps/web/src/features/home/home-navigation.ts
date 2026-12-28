import { createAgentRosterSource } from '@app/features/agents-view/queries/agent-roster-source';
import { startPendingSession } from '@app/features/block-agent/context/pending-session';
import { openEntityInSplitFromUnifiedList } from '@app/features/next-soup/utils';
import {
  tasksTabSearch,
  tasksTabSearchCodec,
} from '@app/features/tasks-view/tasks-tab-search';
import { globalSplitManager } from '@app/signal/splitLayout';
import { navigateToSidebarView } from '@components/app/app-sidebar/sidebar';
import { useSplitLayout } from '@components/app/split-layout/layout';
import { useUserId } from '@core/context/user';
import { fireAndForget } from '@core/util/fireAndForget';
import type { EntityData } from '@entity';

export function useHomeNavigation() {
  const layout = useSplitLayout();
  const openSection = (
    viewId: string,
    search?: Parameters<typeof navigateToSidebarView>[0]['search']
  ) => {
    navigateToSidebarView({
      viewId,
      search,
      shiftKey: false,
      openWithSplit: layout.openWithSplit,
      referredFrom: 'sidebar',
    });
  };
  return {
    openContent: layout.openWithSplit,
    openSection,
    openEntity: (entity: EntityData) =>
      fireAndForget(
        openEntityInSplitFromUnifiedList(entity, {}),
        'home-open-entity'
      ),
    /** The open tasks of the viewer: the set the task widget counts. */
    openMyTasks: () =>
      openSection('tasks', {
        [tasksTabSearch.namespace]: tasksTabSearchCodec.serialize({
          ...tasksTabSearch.defaults,
          tab: 'my-tasks',
        }),
      }),
  };
}

type StartChat = (prompt: string, onFailure: () => void) => void;

/**
 * How Home starts a chat with the person's first agent, beside Home. Read at
 * the press: `undefined` while there is no agent or no place to open it.
 */
export function useHomeChat(): () => StartChat | undefined {
  const userId = useUserId();
  const roster = createAgentRosterSource();
  return () => {
    const agent = roster.roster()[0];
    const splits = globalSplitManager();
    if (!agent || !splits) return undefined;
    return (prompt, onFailure) => {
      const id = startPendingSession({
        botId: agent.botId,
        prompt,
        userId: userId(),
        submitSurface: 'home',
        onFailure,
      });
      splits.openWithSplit(
        { type: 'agent', id },
        { activate: true, preferNewSplit: true }
      );
    };
  };
}
