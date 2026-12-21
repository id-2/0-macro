/**
 * @vitest-environment jsdom
 */

import type { ObjectRef } from '@rox-one/extension-sdk';
import { cleanup, fireEvent, render, screen } from '@solidjs/testing-library';
import { createSignal, For } from 'solid-js';
import { afterEach, describe, expect, it, vi } from 'vitest';
import { ExtensionHostContextProvider } from '../context/extension-host-context';
import type { ExtensionHost, SidebarGroupResult } from '../primitives/host';
import type { TransformRow } from '../primitives/transforms';
import {
  TransformHiddenNotice,
  useContentTransform,
} from './content-transform';
import { ExtensionSidebarGroups } from './sidebar-groups';

vi.mock('@app/lib/i18n', () => ({
  t: (key: string, values?: Record<string, unknown>) =>
    values ? `${key} ${JSON.stringify(values)}` : key,
}));

type Task = { id: string; title: string; status: string; priority: string };

const TASKS: Task[] = [
  { id: 't1', title: 'Write', status: 'open', priority: 'high' },
  { id: 't2', title: 'Ship', status: 'done', priority: 'low' },
  { id: 't3', title: 'Plan', status: 'done', priority: 'low' },
];

const HIDE_DONE: TransformRow = {
  key: 'test.tasks/hide-done',
  packageId: 'test.tasks' as TransformRow['packageId'],
  contribution: {
    kind: 'contentTransform',
    id: 'hide-done',
    titleKey: 'hideDone',
    target: 'task-list',
    ops: [
      { op: 'hideWhere', when: { field: 'status', values: ['done'] } },
      {
        op: 'badgeWhere',
        when: { field: 'priority', values: ['high'] },
        labelKey: 'hot',
      },
    ],
  } as TransformRow['contribution'],
};

function fakeHost(parts: {
  rows?: readonly TransformRow[];
  groups?: (
    items: readonly ObjectRef[]
  ) => Promise<SidebarGroupResult> | SidebarGroupResult;
}): ExtensionHost {
  return {
    slots: {
      transformRowsFor: () => parts.rows ?? [],
      reportSlotError: vi.fn(),
    },
    translate: (_key: string, messageKey: string) => `label:${messageKey}`,
    sidebarGroupsFor: async (_target: string, items: readonly ObjectRef[]) =>
      parts.groups ? parts.groups(items) : { groups: [], bulkActions: [] },
  } as unknown as ExtensionHost;
}

function TaskList() {
  const view = useContentTransform({
    target: 'task-list',
    items: () => TASKS,
    idOf: (task) => task.id,
    read: (task, field) => task[field as keyof Task],
  });
  return (
    <div>
      <TransformHiddenNotice target="task-list" view={view()} />
      <For each={view().items}>
        {(task) => (
          <div data-testid="task">
            {task.title}
            {view().decoration(task.id)?.badges.join(',')}
          </div>
        )}
      </For>
    </div>
  );
}

afterEach(cleanup);

describe('useContentTransform', () => {
  it('shows the list unchanged without a host', () => {
    render(() => <TaskList />);
    expect(screen.getAllByTestId('task').map((n) => n.textContent)).toEqual([
      'Write',
      'Ship',
      'Plan',
    ]);
    expect(document.querySelector('[data-transform-hidden]')).toBeNull();
  });

  it('hides and badges items, names the package, and shows hidden items on request', async () => {
    render(() => (
      <ExtensionHostContextProvider host={fakeHost({ rows: [HIDE_DONE] })}>
        <TaskList />
      </ExtensionHostContextProvider>
    ));
    expect(screen.getAllByTestId('task').map((n) => n.textContent)).toEqual([
      'Writelabel:hot',
    ]);
    const notice = document.querySelector(
      '[data-transform-hidden="task-list"]'
    );
    expect(notice?.textContent).toContain('"count":2');
    expect(notice?.textContent).toContain('test.tasks');

    fireEvent.click(screen.getByText('extensionHost.transformShow'));
    expect(screen.getAllByTestId('task')).toHaveLength(3);
  });
});

describe('ExtensionSidebarGroups', () => {
  const rows = new Map([
    ['c1', 'First'],
    ['c2', 'Second'],
  ]);
  const refs = (): readonly ObjectRef[] =>
    [...rows.keys()].map((id) => ({
      type: 'channel',
      id,
      title: rows.get(id) ?? '',
    }));

  function renderGroups(host?: ExtensionHost) {
    const groups = () => (
      <ExtensionSidebarGroups
        target="conversations"
        refs={refs}
        rowOf={(id) => rows.get(id)}
        renderRows={(found) => (
          <For each={found}>
            {(row) => <span data-testid="row">{row}</span>}
          </For>
        )}
      />
    );
    return render(() =>
      host ? (
        <ExtensionHostContextProvider host={host}>
          {groups()}
        </ExtensionHostContextProvider>
      ) : (
        groups()
      )
    );
  }

  it('renders nothing without a host', () => {
    renderGroups();
    expect(
      document.querySelector('[data-extension-sidebar-groups]')
    ).toBeNull();
  });

  it('renders projected groups with their known rows and runs bulk actions on the group', async () => {
    const run = vi.fn();
    const seen = createSignal<readonly ObjectRef[]>([]);
    renderGroups(
      fakeHost({
        groups: (items) => {
          seen[1](items);
          return {
            groups: [
              {
                id: 'pinned',
                label: 'Pinned',
                itemIds: ['c2', 'missing'],
                badgeCount: 1,
              },
              { id: 'empty', label: 'Empty', itemIds: ['missing'] },
            ],
            bulkActions: [{ id: 'archive', label: 'Archive', run }],
          } as unknown as SidebarGroupResult;
        },
      })
    );
    const group = await screen.findByText('Pinned');
    expect(seen[0]().map((ref) => ref.id)).toEqual(['c1', 'c2']);
    expect(screen.getAllByTestId('row').map((n) => n.textContent)).toEqual([
      'Second',
    ]);
    expect(document.querySelector('[data-sidebar-group="empty"]')).toBeNull();
    expect(group.closest('[data-sidebar-group]')?.textContent).toContain('1');

    fireEvent.click(screen.getByText('Archive'));
    expect(run).toHaveBeenCalledWith(['c2', 'missing']);
  });
});
