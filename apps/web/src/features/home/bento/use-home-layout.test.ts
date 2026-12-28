import { queryClient } from '@queries/client';
import { authServiceClient } from '@service-auth/client';
import type {
  ApplicableHomeLayouts,
  HomeLayout,
} from '@service-auth/generated/schemas';
import { QueryClientProvider } from '@tanstack/solid-query';
import { err, ok } from 'neverthrow';
import { createComponent, createRoot } from 'solid-js';
import { afterEach, beforeEach, expect, it, vi } from 'vitest';
import {
  createDefaultHomeLayout,
  HOME_BENTO_PREFS_KEY,
  toPlacements,
} from './home-layout';
import type { HomeWidgetConfig, HomeWidgetId } from './types';
import { useHomeLayout } from './use-home-layout';

vi.mock('@service-auth/client', () => ({
  authServiceClient: {
    getHomeLayouts: vi.fn(),
    savePersonalHomeLayout: vi.fn(),
    deletePersonalHomeLayout: vi.fn(),
    saveTeamHomeLayout: vi.fn(),
    deleteTeamHomeLayout: vi.fn(),
  },
}));
vi.mock('@queries/client', async () => {
  const { QueryClient } = await import('@tanstack/solid-query');
  return {
    queryClient: new QueryClient({
      defaultOptions: { queries: { retry: false } },
    }),
  };
});

const api = vi.mocked(authServiceClient);
const FAILED = err([{ code: 'HTTP_ERROR', message: 'down' }]) as never;
const disposers: (() => void)[] = [];
let server: ApplicableHomeLayouts;

const without = (id: HomeWidgetId): HomeLayout => ({
  widgets: toPlacements(
    createDefaultHomeLayout().widgets.map((w) =>
      w.id === id ? { ...w, enabled: false } : w
    )
  ),
});
const shown = (home: ReturnType<typeof useHomeLayout>) =>
  home.visibleWidgets().map((w) => w.id);

/** What the browser kept before the server did. */
function keepInBrowser(widgets: HomeWidgetConfig[]) {
  const { synced: _, ...prefs } = createDefaultHomeLayout();
  localStorage.setItem(
    HOME_BENTO_PREFS_KEY,
    JSON.stringify({ ...prefs, widgets })
  );
}

function open() {
  let home!: ReturnType<typeof useHomeLayout>;
  createRoot((dispose) => {
    disposers.push(dispose);
    createComponent(QueryClientProvider, {
      client: queryClient,
      get children() {
        return createComponent(() => {
          home = useHomeLayout();
          return null;
        }, {});
      },
    });
  });
  return home;
}

beforeEach(() => {
  server = { canEditTeam: false };
  api.getHomeLayouts.mockImplementation(async () => ok({ ...server }));
  api.savePersonalHomeLayout.mockImplementation(async (layout) => {
    server.personal = layout;
    return ok(layout);
  });
  api.deletePersonalHomeLayout.mockImplementation(async () => {
    server.personal = undefined;
    return ok({}) as never;
  });
  api.saveTeamHomeLayout.mockImplementation(async (layout) => {
    server.team = layout;
    return ok(layout);
  });
});

afterEach(() => {
  for (const dispose of disposers.splice(0)) dispose();
  queryClient.clear();
  localStorage.clear();
  vi.clearAllMocks();
});

it('prefers the own layout, then the team one, then the shared one', async () => {
  server.global = without('ask-rox');
  server.team = without('my-tasks');
  const home = open();
  await vi.waitFor(() => expect(home.source()).toBe('team'));
  expect(shown(home)).not.toContain('my-tasks');
  expect(shown(home)).toContain('ask-rox');

  home.toggleWidget('team-chats', false);
  await home.save();
  expect(home.source()).toBe('personal');
  expect(shown(home)).not.toContain('team-chats');
});

it('goes back to following the default when the draft equals it', async () => {
  server.team = without('my-tasks');
  server.personal = without('ask-rox');
  const home = open();
  await vi.waitFor(() => expect(home.source()).toBe('personal'));

  home.startEditing();
  home.resetDraft();
  await home.save();
  expect(api.deletePersonalHomeLayout).toHaveBeenCalledOnce();
  expect(home.source()).toBe('team');
});

it('writes nothing when nothing was changed', async () => {
  const home = open();
  await vi.waitFor(() => expect(home.source()).toBe('builtin'));
  home.startEditing();
  await home.save();
  expect(home.editing()).toBe(false);
  expect(api.savePersonalHomeLayout).not.toHaveBeenCalled();
  expect(api.deletePersonalHomeLayout).not.toHaveBeenCalled();
});

it('keeps the draft open when saving fails', async () => {
  const home = open();
  await vi.waitFor(() => expect(home.source()).toBe('builtin'));
  api.savePersonalHomeLayout.mockResolvedValue(FAILED);
  home.toggleWidget('my-tasks', false);
  await expect(home.save()).rejects.toThrow();
  expect(home.editing()).toBe(true);

  home.cancel();
  expect(shown(home)).toContain('my-tasks');
});

it('takes over the layout this browser kept before the server did', async () => {
  keepInBrowser(
    createDefaultHomeLayout().widgets.map((w) =>
      w.id === 'my-tasks' ? { ...w, enabled: false } : w
    )
  );
  server.team = without('ask-rox');
  const home = open();
  expect(shown(home)).not.toContain('my-tasks');
  await vi.waitFor(() => expect(home.source()).toBe('personal'));
  expect(server.personal).toEqual(without('my-tasks'));
  expect(shown(home)).not.toContain('my-tasks');
});

it('offers the browser layout again after the server refused it', async () => {
  keepInBrowser(
    createDefaultHomeLayout().widgets.map((w) =>
      w.id === 'my-tasks' ? { ...w, enabled: false } : w
    )
  );
  api.savePersonalHomeLayout.mockResolvedValueOnce(FAILED);
  const home = open();
  await vi.waitFor(() => expect(home.source()).toBe('personal'));
  expect(shown(home)).not.toContain('my-tasks');
  expect(server.personal).toBeUndefined();

  await queryClient.refetchQueries();
  expect(server.personal).toEqual(without('my-tasks'));
});

it('does not offer a copy of a removed layout as the own one', async () => {
  server.personal = without('my-tasks');
  open();
  await vi.waitFor(() =>
    expect(localStorage.getItem(HOME_BENTO_PREFS_KEY)).toContain(
      '"synced":true'
    )
  );
  // Another device dropped it.
  server.personal = undefined;
  await queryClient.refetchQueries();
  expect(api.savePersonalHomeLayout).not.toHaveBeenCalled();
});

it('shows the last known layout while the server is away', async () => {
  server.personal = without('my-tasks');
  open();
  await vi.waitFor(() =>
    expect(localStorage.getItem(HOME_BENTO_PREFS_KEY)).toContain(
      '"synced":true'
    )
  );
  queryClient.clear();
  api.getHomeLayouts.mockResolvedValue(FAILED);
  expect(shown(open())).not.toContain('my-tasks');
});

it('sets the team default from what is on screen', async () => {
  server.canEditTeam = true;
  const home = open();
  await vi.waitFor(() => expect(home.team.canEdit()).toBe(true));
  home.toggleWidget('my-tasks', false);
  await home.team.save();
  expect(server.team).toEqual(without('my-tasks'));

  // The draft is now the default, so the lead follows it too.
  await home.save();
  expect(home.source()).toBe('team');
});

it('leaves the draft alone when the activity panel opens', async () => {
  const home = open();
  await vi.waitFor(() => expect(home.source()).toBe('builtin'));
  home.toggleWidget('my-tasks', false);
  home.toggleDockPanel('activity');
  expect(home.layout().activeDockPanel).toBe('activity');
  expect(home.editing()).toBe(true);
  expect(shown(home)).not.toContain('my-tasks');
});
