import type {
  HomeSurfaceReport,
  HomeWidgetTracking,
} from '@service-auth/generated/schemas';
import { createRoot, createSignal } from 'solid-js';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { createSurfaceTracker } from './surface-tracker';

const SETTLED = 3_000;

function track(options: {
  tracking?: HomeWidgetTracking;
  accepts?: () => boolean;
}) {
  const reports: HomeSurfaceReport[] = [];
  const workspace = vi.fn(() => ({ views: ['agent'], connectedApps: [] }));
  const [tracking, setTracking] = createSignal(options.tracking);
  const root = createRoot((dispose) => ({
    dispose,
    tracker: createSurfaceTracker({
      surface: 'browser',
      tracking,
      workspace,
      send: async (report) => {
        reports.push(report);
        return options.accepts?.() ?? true;
      },
    }),
  }));
  root.tracker.setShown(['mail-assistant', 'session-review']);
  return { ...root, reports, workspace, setTracking };
}

describe('createSurfaceTracker', () => {
  beforeEach(() => {
    vi.useFakeTimers();
  });
  afterEach(() => {
    vi.useRealTimers();
  });

  it('reports nothing before the choice of what to remember is known', async () => {
    const home = track({});
    home.tracker.count('mail-assistant', 'open_item');
    await vi.advanceTimersByTimeAsync(SETTLED);
    expect(home.reports).toEqual([]);

    home.setTracking({ actions: true, workspace: false });
    await vi.advanceTimersByTimeAsync(SETTLED);
    expect(home.reports).toEqual([
      {
        surface: 'browser',
        widgets: [{ id: 'mail-assistant' }, { id: 'session-review' }],
        actions: [{ widget: 'mail-assistant', action: 'open_item', count: 1 }],
      },
    ]);
    expect(home.workspace).not.toHaveBeenCalled();
    home.dispose();
  });

  it('drops actions the person does not let be remembered', async () => {
    const home = track({ tracking: { actions: false, workspace: true } });
    home.tracker.count('session-review', 'approve');
    await vi.advanceTimersByTimeAsync(SETTLED);
    home.setTracking({ actions: true, workspace: false });
    await vi.advanceTimersByTimeAsync(SETTLED);
    expect(home.reports.map((report) => report.actions)).toEqual([[], []]);
    expect(home.reports[0]?.workspace).toEqual({
      views: ['agent'],
      connectedApps: [],
    });
    home.dispose();
  });

  it('counts actions once more after a report the server did not take', async () => {
    let accepts = false;
    const home = track({
      tracking: { actions: true, workspace: false },
      accepts: () => accepts,
    });
    home.tracker.count('session-review', 'approve');
    await vi.advanceTimersByTimeAsync(SETTLED);
    accepts = true;
    home.tracker.count('session-review', 'approve');
    await vi.advanceTimersByTimeAsync(SETTLED);
    expect(home.reports.at(-1)?.actions).toEqual([
      { widget: 'session-review', action: 'approve', count: 2 },
    ]);
    home.dispose();
  });

  it('reports what is left when Home closes, and nothing twice', async () => {
    const home = track({ tracking: { actions: true, workspace: false } });
    await vi.advanceTimersByTimeAsync(SETTLED);
    home.tracker.count('mail-assistant', 'prepare_draft');
    home.dispose();
    await vi.advanceTimersByTimeAsync(SETTLED);
    expect(home.reports).toHaveLength(2);
    expect(home.reports[1]?.actions).toEqual([
      { widget: 'mail-assistant', action: 'prepare_draft', count: 1 },
    ]);
  });
});
