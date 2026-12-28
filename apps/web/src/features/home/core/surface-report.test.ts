import { describe, expect, it, vi } from 'vitest';
import {
  addAction,
  mergeTallies,
  surfaceReport,
  workspaceNames,
} from './surface-report';

const seen = (
  over: Partial<Parameters<typeof surfaceReport>[0]> = {}
): Parameters<typeof surfaceReport>[0] => ({
  surface: 'browser',
  shown: ['mail-assistant', 'feed'],
  states: { 'mail-assistant': 'empty', 'session-review': 'ready' },
  tally: addAction([], 'mail-assistant', 'prepare_draft'),
  workspace: () => workspaceNames(['email'], ['notion']),
  tracking: { actions: false, workspace: false },
  ...over,
});

describe('surfaceReport', () => {
  it('sends only places and states without a choice, and reads no workspace', () => {
    const workspace = vi.fn(() => workspaceNames([], []));
    expect(surfaceReport(seen({ workspace }))).toEqual({
      surface: 'browser',
      widgets: [{ id: 'mail-assistant', state: 'empty' }, { id: 'feed' }],
      actions: [],
    });
    expect(workspace).not.toHaveBeenCalled();
  });

  it('adds what the person let be remembered', () => {
    expect(
      surfaceReport(seen({ tracking: { actions: true, workspace: true } }))
    ).toMatchObject({
      actions: [
        { widget: 'mail-assistant', action: 'prepare_draft', count: 1 },
      ],
      workspace: { views: ['email'], connectedApps: ['notion'] },
    });
  });
});

it('adds the counts of a failed report to the newer ones', () => {
  const failed = addAction([], 'feed', 'open_item', 2);
  const newer = addAction([], 'feed', 'open_item');
  expect(mergeTallies(newer, failed)).toEqual([
    { widget: 'feed', action: 'open_item', count: 3 },
  ]);
});

it('names kinds once and drops anything that is not a plain name', () => {
  expect(
    workspaceNames(['task', 'email', 'task', 'person@example.com'], ['Notion'])
  ).toEqual({ views: ['email', 'task'], connectedApps: [] });
});
