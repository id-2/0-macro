import { setInterfaceLanguage } from '@app/lib/i18n';
import { beforeEach, expect, it, vi } from 'vitest';

const host = vi.hoisted(() => ({
  admin: true,
  flags: true,
  replaceOrInsertSplit: vi.fn(),
}));
vi.mock('@queries/team/teams', () => ({
  useIsTeamAdmin: () => () => host.admin,
}));
vi.mock('@app/lib/analytics/posthog', () => ({
  useFeatureFlag: () => () => ({ enabled: host.flags, loading: false }),
}));
vi.mock('@queries/computers/computers', () => ({
  useRoxComputersRollout: () => () => ({ enabled: true, loading: false }),
}));
vi.mock('@components/app/split-layout/layout', () => ({
  useSplitLayout: () => host,
}));
vi.mock('@app/features/agent-creator/agent-creator-content', () => ({
  agentCreatorContent: () => ({ type: 'component', id: 'agents/dm/draft' }),
}));

import { useNewAgentCommand } from './use-new-agent-command';

beforeEach(() => {
  setInterfaceLanguage('en');
  host.admin = true;
  host.flags = true;
  host.replaceOrInsertSplit.mockClear();
});

it('closes the menu and opens the agent creator', () => {
  const close = vi.fn();
  const command = useNewAgentCommand(close);
  expect(command.label).toBe('New agent');
  command.keyDownHandler();
  expect(close).toHaveBeenCalledOnce();
  expect(host.replaceOrInsertSplit).toHaveBeenCalledWith({
    type: 'component',
    id: 'agents/dm/draft',
  });
});

it('is offered only to someone who may invite an agent', () => {
  expect(useNewAgentCommand(vi.fn()).enabled?.()).toBe(true);
  host.admin = false;
  expect(useNewAgentCommand(vi.fn()).enabled?.()).toBe(false);
  host.admin = true;
  host.flags = false;
  expect(useNewAgentCommand(vi.fn()).enabled?.()).toBe(false);
});
