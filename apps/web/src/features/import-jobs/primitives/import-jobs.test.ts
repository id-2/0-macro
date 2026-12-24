import { webcrypto } from 'node:crypto';
import type { ImportRun } from '@service-cognition/import';
import type {
  ImportItemReceipt,
  ImportJob,
  ListImportsResponse,
} from '@service-email/generated/schemas';
import {
  InfiniteQueryObserver,
  onlineManager,
  QueryClient,
} from '@tanstack/query-core';
import { err, ok, type Result, ResultAsync } from 'neverthrow';
import { createRoot, createSignal } from 'solid-js';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import type {
  MailImportPhase,
  MailImportSource,
  MailImportTrace,
} from '../../mail-import/context/contracts';
import type {
  MailImportFailure,
  MailImportItemReceipt,
  MailImportJob,
  MailImportPlan,
  MailImportRollback,
} from '../../mail-import/core/mail-import';
import {
  canRollBackMailImport,
  mailImportCatchUpOrigin,
  mailImportProgress,
} from '../../mail-import/core/mail-import';
import { createMailImportFlow } from '../../mail-import/primitives/import-flow';
import { mailImportKeys } from '../../mail-import/queries/keys';
import { mailImportHistoryQueryOptions } from '../../mail-import/queries/mail-import-history';
import {
  createMailImportSource,
  type MailImportHistoryData,
  type MailImportHistoryPage,
  updateMailImportHistory,
  updateMailImportHistoryItem,
} from '../../mail-import/queries/mail-import-source';
import { createImportJobs } from './import-jobs';

beforeEach(() => {
  vi.useFakeTimers();
  vi.setSystemTime(Date.parse('2026-11-06T12:00:00Z'));
});
afterEach(() => {
  vi.useRealTimers();
});

it('drops a plan waiting for approval an hour after its last change while nothing else moves', () => {
  const { jobs, dispose } = createRoot((dispose) => ({
    dispose,
    ...createImportJobs({
      runs: {
        runs: () => [
          {
            source: 'linear',
            status: 'ready',
            updated_at: '2026-11-06T11:01:00Z',
          },
        ],
        slackChannelsImporting: () => 0,
      },
      createReport: () => () => undefined,
      dismissals: { restore: () => [], save: () => {} },
    }),
  }));
  expect(jobs().map((job) => job.source)).toEqual(['linear']);

  vi.advanceTimersByTime(60 * 1000);
  expect(jobs()).toEqual([]);
  dispose();
});

it('lets a finished import go after a few seconds and keeps a failure until dismissed', () => {
  const { jobs, dismiss, dispose } = createRoot((dispose) => ({
    dispose,
    ...createImportJobs({
      runs: {
        runs: () => [
          {
            source: 'notion',
            status: 'completed',
            updated_at: '2026-11-06T12:00:00Z',
          },
          {
            source: 'jira',
            status: 'failed',
            error_kind: 'access_lost',
            updated_at: '2026-11-06T12:00:00Z',
          },
        ],
        slackChannelsImporting: () => 0,
      },
      createReport: () => () => undefined,
      dismissals: { restore: () => [], save: () => {} },
    }),
  }));
  expect(jobs().map((job) => job.source)).toEqual(['notion', 'jira']);

  vi.advanceTimersByTime(5_000);
  expect(jobs().map((job) => job.source)).toEqual(['jira']);

  // A failure stays, hours later, until it is dismissed...
  vi.advanceTimersByTime(3 * 60 * 60 * 1000);
  expect(jobs().map((job) => job.source)).toEqual(['jira']);
  const [failed] = jobs();
  dismiss(failed.key);
  expect(jobs()).toEqual([]);
  dispose();
});

it('remembers a dismissed failure across reloads', () => {
  const failed = {
    source: 'jira' as const,
    status: 'failed' as const,
    error_kind: 'access_lost' as const,
    updated_at: '2026-11-06T11:00:00Z',
  };
  const saved: (readonly string[])[] = [];
  const first = createRoot((dispose) => ({
    dispose,
    ...createImportJobs({
      runs: { runs: () => [failed], slackChannelsImporting: () => 0 },
      createReport: () => () => undefined,
      dismissals: { restore: () => [], save: (keys) => saved.push(keys) },
    }),
  }));
  const [job] = first.jobs();
  first.dismiss(job.key);
  expect(first.jobs()).toEqual([]);
  expect(saved.at(-1)).toEqual([job.key]);
  first.dispose();

  // A new tray (a reload) restores it, so the failure stays dismissed.
  const second = createRoot((dispose) => ({
    dispose,
    ...createImportJobs({
      runs: { runs: () => [failed], slackChannelsImporting: () => 0 },
      createReport: () => () => undefined,
      dismissals: { restore: () => saved.at(-1) ?? [], save: () => {} },
    }),
  }));
  expect(second.jobs()).toEqual([]);
  second.dispose();
});

it('keeps an import that finished with failures until it is dismissed', () => {
  const { jobs, dispose } = createRoot((dispose) => ({
    dispose,
    ...createImportJobs({
      runs: {
        runs: () => [
          {
            source: 'notion',
            status: 'completed',
            error: '2 objects could not be imported. Plan again to retry them.',
            updated_at: '2026-11-06T12:00:00Z',
          },
          {
            source: 'linear',
            status: 'failed',
            error_kind: 'a_kind_from_a_newer_server' as never,
            updated_at: '2026-11-06T12:00:00Z',
          },
        ],
        slackChannelsImporting: () => 0,
      },
      createReport: () => () => undefined,
      dismissals: { restore: () => [], save: () => {} },
    }),
  }));
  vi.advanceTimersByTime(60_000);
  expect(jobs().map((job) => job.phase)).toEqual([
    { kind: 'completed', outcome: { kind: 'some', problems: null } },
    // An unknown kind still lists, read as Macro's side.
    { kind: 'failed', errorKind: 'internal' },
  ]);
  dispose();
});

it('stops listing a failure nobody dismissed after a week', () => {
  const { jobs, dispose } = createRoot((dispose) => ({
    dispose,
    ...createImportJobs({
      runs: {
        runs: () => [
          {
            source: 'notion',
            status: 'failed',
            error_kind: 'unreachable',
            updated_at: '2026-11-06T12:00:00Z',
          },
        ],
        slackChannelsImporting: () => 0,
      },
      createReport: () => () => undefined,
      dismissals: { restore: () => [], save: () => {} },
    }),
  }));
  vi.advanceTimersByTime(6 * 24 * 60 * 60 * 1000);
  expect(jobs()).toHaveLength(1);
  vi.advanceTimersByTime(24 * 60 * 60 * 1000);
  expect(jobs()).toEqual([]);
  dispose();
});

it('keeps a partly failed import listed however old, until dismissed', () => {
  const { jobs, dispose } = createRoot((dispose) => ({
    dispose,
    ...createImportJobs({
      runs: {
        runs: () => [
          {
            source: 'linear',
            status: 'completed',
            error: '2 objects could not be imported. Plan again to retry them.',
            updated_at: '2026-10-27T12:00:00Z',
          },
        ],
        slackChannelsImporting: () => 0,
      },
      createReport: () => () => undefined,
      dismissals: { restore: () => [], save: () => {} },
    }),
  }));
  // Ten days after it finished.
  expect(jobs().map((job) => job.phase)).toEqual([
    { kind: 'completed', outcome: { kind: 'some', problems: null } },
  ]);
  dispose();
});

it('hides an entry the review card dismissed, now and after a reload', () => {
  const failed = {
    source: 'notion' as const,
    status: 'failed' as const,
    error_kind: 'connection_unavailable' as const,
    updated_at: '2026-11-06T11:00:00Z',
  };
  let stored: readonly string[] = [];
  const listeners: (() => void)[] = [];
  const dismissals = {
    restore: () => stored,
    save: (keys: readonly string[]) => {
      stored = keys;
    },
    subscribe: (onChange: () => void) => {
      listeners.push(onChange);
      return () => {};
    },
  };
  const tray = createRoot((dispose) => ({
    dispose,
    ...createImportJobs({
      runs: { runs: () => [failed], slackChannelsImporting: () => 0 },
      createReport: () => () => undefined,
      dismissals,
    }),
  }));
  expect(tray.jobs()).toHaveLength(1);

  // The card records the dismissal and tells the tray.
  stored = ['notion:failed:2026-11-06T11:00:00Z'];
  for (const listener of listeners) listener();
  expect(tray.jobs()).toEqual([]);
  tray.dispose();

  const reloaded = createRoot((dispose) => ({
    dispose,
    ...createImportJobs({
      runs: { runs: () => [failed], slackChannelsImporting: () => 0 },
      createReport: () => () => undefined,
      dismissals,
    }),
  }));
  expect(reloaded.jobs()).toEqual([]);
  reloaded.dispose();
});

it('shows a new failure after a replan even though the old one was dismissed', () => {
  // The run row is reused per source; each attempt changes its updated_at,
  // which the dismissal key includes.
  const [runs, setRuns] = createSignal<ImportRun[]>([
    {
      source: 'notion',
      status: 'failed',
      error_kind: 'unreachable',
      updated_at: '2026-11-06T11:00:00Z',
    },
  ]);
  let stored: readonly string[] = [];
  const { jobs, dismiss, dispose } = createRoot((dispose) => ({
    dispose,
    ...createImportJobs({
      runs: { runs, slackChannelsImporting: () => 0 },
      createReport: () => () => undefined,
      dismissals: {
        restore: () => stored,
        save: (keys) => {
          stored = keys;
        },
      },
    }),
  }));
  const [failed] = jobs();
  dismiss(failed.key);
  expect(jobs()).toEqual([]);

  // Planned again, and failed again.
  setRuns([
    {
      source: 'notion',
      status: 'failed',
      error_kind: 'access_lost',
      updated_at: '2026-11-06T11:40:00Z',
    },
  ]);
  expect(jobs().map((job) => job.phase)).toEqual([
    { kind: 'failed', errorKind: 'access_lost' },
  ]);
  dispose();
});

describe('historical mail uploads', () => {
  beforeEach(() => {
    vi.useRealTimers();
    vi.stubGlobal('crypto', webcrypto);
  });
  afterEach(() => vi.unstubAllGlobals());

  const eml = (
    name: string,
    body = 'From: source@example.com\r\nSubject: Archive\r\n\r\nOriginal'
  ) => {
    const bytes = new TextEncoder().encode(body);
    const file = new File([bytes], name, { type: 'message/rfc822' });
    // jsdom's File lacks this browser IO method; the controller receives a
    // real File with deterministic bytes through its explicit input boundary.
    file.arrayBuffer = async () => bytes.buffer;
    return file;
  };
  const fromPlan = (plan: MailImportPlan): MailImportJob => ({
    id: plan.id,
    targetLinkId: plan.targetLinkId,
    fallbackReceivedAt: plan.fallbackReceivedAt,
    createdAt: plan.fallbackReceivedAt,
    state: 'planned',
    items: plan.files.map((file) => ({
      ...file,
      state: 'pending',
      deleted: false,
      alreadyPresent: false,
    })),
  });
  const receiptOf = (
    job: MailImportJob,
    key: string
  ): MailImportItemReceipt => ({
    jobId: job.id,
    targetLinkId: job.targetLinkId,
    state: job.state,
    item: job.items.find((item) => item.key === key)!,
  });
  function transport(initial?: MailImportJob) {
    let current = initial;
    // The first message was changed after the import, the others were not.
    const rollbackOf = (jobId: string): MailImportRollback => ({
      jobId,
      removable: (current?.items.length ?? 1) - 1,
      alreadyDeleted: 0,
      alreadyPresent: 0,
      kept: (current?.items ?? [])
        .slice(0, 1)
        .map(({ key, filename }) => ({ key, filename })),
    });
    const source: MailImportSource = {
      create: vi.fn(async (plan) => {
        current = fromPlan(plan);
        return ok(current);
      }),
      get: vi.fn(async () => (current ? ok(current) : err('request-failed'))),
      control: vi.fn(async (_id, action) => {
        if (!current) return err('request-failed');
        current = {
          ...current,
          state:
            action === 'pause'
              ? 'paused'
              : action === 'cancel'
                ? 'cancelled'
                : 'running',
        };
        return ok(current);
      }),
      upload: vi.fn(async (_id, key) => {
        if (!current) return err('request-failed');
        const items = current.items.map((item) =>
          item.key === key
            ? { ...item, state: 'imported' as const, threadId: `thread-${key}` }
            : item
        );
        current = {
          ...current,
          items,
          state: items.some((item) => item.state === 'pending')
            ? 'running'
            : 'completed',
        };
        return ok(receiptOf(current, key));
      }),
      item: vi.fn(async (_id, key) =>
        current ? ok(receiptOf(current, key)) : err('request-failed')
      ),
      previewRollback: vi.fn(async (id) => ok(rollbackOf(id))),
      rollBack: vi.fn(async (id) => {
        if (!current) return err('request-failed');
        const report = rollbackOf(id);
        current = {
          ...current,
          rolledBackAt: '2026-12-24T12:00:00Z',
          items: current.items.map((item, index) => ({
            ...item,
            rollback: index === 0 ? ('kept' as const) : ('removed' as const),
            deleted: index !== 0,
          })),
        };
        return ok(report);
      }),
    };
    return {
      source,
      current: () => current!,
      save: (job: MailImportJob) => {
        current = job;
      },
    };
  }
  const mount = (source: MailImportSource, active = () => true) =>
    createRoot((dispose) => ({
      flow: createMailImportFlow(source, active),
      dispose,
    }));
  const ready = async (flow: ReturnType<typeof createMailImportFlow>) => {
    await vi.waitFor(() => expect(flow.state().t).toBe('job'));
  };

  it('hashes locally, saves a UUIDv7 plan, and uploads only after confirmation', async () => {
    const api = transport();
    const { flow, dispose } = mount(api.source);
    try {
      const file = eml('one.eml');
      flow.select([file], 'archive');
      await ready(flow);
      expect(api.source.create).toHaveBeenCalledOnce();
      const plan = vi.mocked(api.source.create).mock.calls[0][0];
      expect(plan.id).toMatch(
        /^[0-9a-f]{8}-[0-9a-f]{4}-7[0-9a-f]{3}-[89ab][0-9a-f]{3}-[0-9a-f]{12}$/
      );
      expect(plan.files[0]).toMatchObject({
        filename: 'one.eml',
        size: file.size,
      });
      expect(plan.files[0].sha256).toMatch(/^[a-f0-9]{64}$/);
      expect(api.source.control).not.toHaveBeenCalled();
      expect(api.source.upload).not.toHaveBeenCalled();
      flow.dispatch({ t: 'confirm' });
      await ready(flow);
      expect(api.current().state).toBe('completed');
      expect(api.source.control).toHaveBeenCalledWith(
        plan.id,
        'start',
        expect.any(AbortSignal)
      );
      expect(api.source.upload).toHaveBeenCalledExactlyOnceWith(
        plan.id,
        plan.files[0].key,
        file,
        expect.any(AbortSignal)
      );
    } finally {
      dispose();
    }
  });

  const finished = (count: number): MailImportJob => ({
    ...fromPlan({
      id: 'finished',
      targetLinkId: 'archive',
      fallbackReceivedAt: '2026-12-14T12:00:00Z',
      files: Array.from({ length: count }, (_, index) => ({
        key: `message-${index}`,
        filename: `${index}.eml`,
        sha256: 'a'.repeat(64),
        size: 10,
      })),
    }),
    state: 'completed',
  });
  const imported = (job: MailImportJob): MailImportJob => ({
    ...job,
    items: job.items.map((item) => ({ ...item, state: 'imported' })),
  });

  it('counts a rollback first and removes nothing until it is confirmed', async () => {
    const api = transport(imported(finished(3)));
    const { flow, dispose } = mount(api.source);
    const counted = () =>
      vi.waitFor(() =>
        expect(flow.display()).toMatchObject({
          busy: undefined,
          rollback: { removable: 2, kept: [{ filename: '0.eml' }] },
        })
      );
    try {
      flow.dispatch({ t: 'open', id: 'finished' });
      await ready(flow);
      // Nothing was counted, so there is nothing to confirm.
      flow.dispatch({ t: 'confirm-rollback' });
      flow.dispatch({ t: 'preview-rollback' });
      await counted();
      flow.dispatch({ t: 'dismiss-rollback' });
      expect(flow.display()).toMatchObject({ rollback: undefined });
      expect(api.source.rollBack).not.toHaveBeenCalled();

      flow.dispatch({ t: 'preview-rollback' });
      await counted();
      flow.dispatch({ t: 'confirm-rollback' });
      // A second click while it runs starts no second request.
      flow.dispatch({ t: 'confirm-rollback' });
      await ready(flow);
      expect(api.source.rollBack).toHaveBeenCalledExactlyOnceWith(
        'finished',
        expect.any(AbortSignal)
      );
      const job = api.current();
      expect(flow.display()).toMatchObject({ kind: 'job', job });
      expect(mailImportProgress(job)).toMatchObject({ removed: 2, kept: 1 });
      expect(canRollBackMailImport(job)).toBe(false);
      flow.dispatch({ t: 'preview-rollback' });
      expect(flow.state().t).toBe('job');
    } finally {
      dispose();
    }
  });

  it.each([
    { committed: true, failure: undefined },
    { committed: false, failure: 'request-failed' },
  ])(
    'reads the job after a lost rollback reply, committed=$committed',
    async ({ committed, failure }) => {
      const api = transport(imported(finished(2)));
      const rollBack = api.source.rollBack;
      api.source.rollBack = async (id, signal) => {
        if (committed) await rollBack(id, signal);
        return err('request-failed');
      };
      const { flow, dispose } = mount(api.source);
      try {
        flow.dispatch({ t: 'open', id: 'finished' });
        await ready(flow);
        flow.dispatch({ t: 'preview-rollback' });
        await vi.waitFor(() =>
          expect(flow.display()).toHaveProperty('rollback.removable', 1)
        );
        flow.dispatch({ t: 'confirm-rollback' });
        await ready(flow);
        const display = flow.display();
        expect(display).toMatchObject({ kind: 'job', failure });
        expect(display.kind === 'job' && !!display.job.rolledBackAt).toBe(
          committed
        );
      } finally {
        dispose();
      }
    }
  );

  it('offers a rollback and a catch-up only where they can do something', () => {
    const done = imported(finished(1));
    expect(canRollBackMailImport(done)).toBe(true);
    expect(canRollBackMailImport({ ...done, state: 'cancelled' })).toBe(true);
    expect(canRollBackMailImport({ ...done, state: 'running' })).toBe(false);
    for (const change of [
      { alreadyPresent: true },
      { deleted: true },
      { rollback: 'kept' as const },
    ])
      expect(
        canRollBackMailImport({
          ...done,
          items: done.items.map((item) => ({ ...item, ...change })),
        })
      ).toBe(false);
    // Files chosen in the browser have no mailbox to go back to.
    expect(mailImportCatchUpOrigin(done)).toBeUndefined();
    expect(mailImportCatchUpOrigin({ ...done, origin: 'gmail' })).toBe('gmail');
    expect(
      mailImportCatchUpOrigin({ ...done, origin: 'gmail', state: 'paused' })
    ).toBeUndefined();
  });

  it('carries each bounded phase through async work and lost-response reconciliation', async () => {
    const api = transport();
    const phases: MailImportPhase[] = [];
    const failures: MailImportFailure[] = [];
    let active: MailImportPhase['name'] | undefined;
    const trace: MailImportTrace = (phase, work) => {
      phases.push(phase);
      return work({
        run: (operation) => {
          const previous = active;
          active = phase.name;
          try {
            return operation();
          } finally {
            active = previous;
          }
        },
        failed: (failure) => failures.push(failure),
        cancelled() {},
      });
    };
    const source: MailImportSource = {
      create: (...args) => {
        expect(active).toBe('plan');
        return api.source.create(...args);
      },
      control: (...args) => {
        expect(active).toBe('control');
        return api.source.control(...args);
      },
      upload: async (...args) => {
        expect(active).toBe('upload');
        await api.source.upload(...args);
        // The import committed, but its HTTP receipt was lost.
        return err('request-failed');
      },
      item: (...args) => {
        expect(active).toBe('reconcile');
        return api.source.item(...args);
      },
      get: (...args) => {
        expect(active).toBe('refresh');
        return api.source.get(...args);
      },
      previewRollback: api.source.previewRollback,
      rollBack: api.source.rollBack,
    };
    const { flow, dispose } = createRoot((dispose) => ({
      flow: createMailImportFlow(source, () => true, trace),
      dispose,
    }));
    try {
      const filename = 'sensitive-name.eml';
      flow.select([eml(filename)], 'archive');
      await ready(flow);
      flow.dispatch({ t: 'confirm' });
      await ready(flow);
      expect(api.current().state).toBe('completed');
      expect(phases.map((phase) => phase.name)).toEqual([
        'hash',
        'plan',
        'control',
        'upload',
        'reconcile',
        'refresh',
      ]);
      expect(phases.every((phase) => phase.jobId === api.current().id)).toBe(
        true
      );
      expect(failures).toEqual(['request-failed']);
      expect(JSON.stringify(phases)).not.toContain(filename);
      expect(JSON.stringify(phases)).not.toContain('source@example.com');
      expect(JSON.stringify(phases)).not.toContain('sha256');
    } finally {
      dispose();
    }
  });

  it.each([true, false])(
    'continues and reconciles a permanent content rejection, invalid first=%s',
    async (invalidFirst) => {
      const api = transport();
      const normalUpload = api.source.upload;
      api.source.upload = vi.fn(async (id, key, file, signal) => {
        if (file.name === 'invalid.eml') {
          const job = api.current();
          const items = job.items.map((item) =>
            item.key === key
              ? { ...item, state: 'failed' as const, error: 'invalid_message' }
              : item
          );
          api.save({
            ...job,
            items,
            state: items.some((item) => item.state === 'pending')
              ? 'running'
              : 'completed',
          });
          return err('request-failed');
        }
        return normalUpload(id, key, file, signal);
      });
      const { flow, dispose } = mount(api.source);
      try {
        flow.select(
          (invalidFirst
            ? ['invalid.eml', 'valid.eml']
            : ['valid.eml', 'invalid.eml']
          ).map((name) => eml(name)),
          'archive'
        );
        await ready(flow);
        flow.dispatch({ t: 'confirm' });
        await ready(flow);
        expect(api.current().state).toBe('completed');
        expect(api.current().items.map((item) => item.state)).toEqual(
          invalidFirst ? ['failed', 'imported'] : ['imported', 'failed']
        );
        expect(flow.display()).toMatchObject({
          job: { state: 'completed' },
          failure: undefined,
        });
        // The rejected occurrence is read alone; the job once at the end.
        expect(api.source.item).toHaveBeenCalledOnce();
        expect(api.source.get).toHaveBeenCalledOnce();
        expect(api.source.upload).toHaveBeenCalledTimes(2);
      } finally {
        dispose();
      }
    }
  );

  it('does not reuse a single reselected file for two identical remaining occurrences', async () => {
    const api = transport();
    const first = mount(api.source);
    first.flow.select([eml('one.eml'), eml('two.eml')], 'archive');
    await ready(first.flow);
    const planned = api.current();
    first.dispose();
    api.save({ ...planned, state: 'paused' });
    const { flow, dispose } = mount(api.source);
    try {
      flow.dispatch({ t: 'open', id: planned.id });
      await ready(flow);
      flow.dispatch({ t: 'confirm' });
      expect(api.source.upload).not.toHaveBeenCalled();
      flow.select([eml('renamed.eml')], 'archive');
      await ready(flow);
      expect(flow.display()).toMatchObject({ kind: 'job', available: 1 });
      flow.dispatch({ t: 'confirm' });
      await ready(flow);
      expect(api.source.upload).toHaveBeenCalledTimes(1);
      expect(api.current().items.map((item) => item.state)).toEqual([
        'imported',
        'pending',
      ]);
      flow.dispatch({ t: 'confirm' });
      expect(flow.display()).toMatchObject({ failure: 'files-missing' });
      expect(api.source.upload).toHaveBeenCalledTimes(1);
      flow.select([eml('renamed.eml', 'Different bytes')], 'archive');
      await ready(flow);
      expect(flow.display()).toMatchObject({ available: 0 });
      flow.select([eml('renamed.eml')], 'archive');
      await ready(flow);
      flow.dispatch({ t: 'confirm' });
      await ready(flow);
      expect(api.current().state).toBe('completed');
      expect(api.source.upload).toHaveBeenCalledTimes(2);
    } finally {
      dispose();
    }
  });

  it('keeps the same immutable plan when its create response was lost', async () => {
    const api = transport();
    const create = api.source.create;
    let first = true;
    api.source.create = vi.fn(async (plan, signal) => {
      const result = await create(plan, signal);
      if (first) {
        first = false;
        return err('request-failed');
      }
      return result;
    });
    const { flow, dispose } = mount(api.source);
    try {
      flow.select([eml('one.eml')], 'archive');
      await vi.waitFor(() =>
        expect(flow.display()).toMatchObject({
          kind: 'failed',
          planTargetLinkId: 'archive',
        })
      );
      flow.select([eml('different.eml')], 'another-inbox');
      expect(flow.display()).toMatchObject({
        kind: 'failed',
        planTargetLinkId: 'archive',
      });
      expect(api.source.create).toHaveBeenCalledOnce();
      flow.dispatch({ t: 'retry-plan' });
      await ready(flow);
      const calls = vi.mocked(api.source.create).mock.calls;
      expect(calls[1][0]).toEqual(calls[0][0]);
      expect(api.source.upload).not.toHaveBeenCalled();
    } finally {
      dispose();
    }
  });

  it('reconciles a committed upload whose transport unexpectedly rejects', async () => {
    const api = transport();
    const upload = api.source.upload;
    api.source.upload = async (...args) => {
      await upload(...args);
      throw new Error('Receipt projection failed after commit');
    };
    const { flow, dispose } = mount(api.source);
    try {
      flow.select([eml('one.eml')], 'archive');
      await ready(flow);
      flow.dispatch({ t: 'confirm' });
      await ready(flow);
      expect(flow.display()).toMatchObject({
        kind: 'job',
        job: { state: 'completed' },
        failure: undefined,
      });
      expect(api.current().items[0].state).toBe('imported');
      expect(api.source.item).toHaveBeenCalledOnce();
      expect(upload).toHaveBeenCalledOnce();
      expect(api.source.get).toHaveBeenCalledOnce();
    } finally {
      dispose();
    }
  });

  it('merges compact receipts and reads the full job once, at the end of the run', async () => {
    const api = transport();
    const { flow, dispose } = mount(api.source);
    try {
      flow.select(
        [eml('one.eml', 'First'), eml('two.eml', 'Second'), eml('three.eml')],
        'archive'
      );
      await ready(flow);
      flow.dispatch({ t: 'confirm' });
      await ready(flow);
      expect(api.source.upload).toHaveBeenCalledTimes(3);
      expect(api.source.item).not.toHaveBeenCalled();
      expect(api.source.get).toHaveBeenCalledOnce();
      expect(flow.display()).toMatchObject({
        kind: 'job',
        job: api.current(),
        failure: undefined,
      });
    } finally {
      dispose();
    }
  });

  it('shows occurrences another device imported once the final refresh lands', async () => {
    const api = transport();
    const first = mount(api.source);
    first.flow.select(
      [eml('one.eml', 'First'), eml('two.eml', 'Second')],
      'archive'
    );
    await ready(first.flow);
    const planned = api.current();
    first.dispose();
    api.save({ ...planned, state: 'running' });
    const { flow, dispose } = mount(api.source);
    try {
      flow.dispatch({ t: 'open', id: planned.id });
      await ready(flow);
      flow.select([eml('one.eml', 'First')], 'archive');
      await ready(flow);
      // Another device commits the second occurrence while this one uploads.
      const [, second] = planned.items;
      const remote = { ...second, state: 'imported' as const, threadId: 't2' };
      api.save({
        ...api.current(),
        items: api
          .current()
          .items.map((item) => (item.key === second.key ? remote : item)),
      });
      flow.dispatch({ t: 'confirm' });
      await ready(flow);
      expect(api.source.upload).toHaveBeenCalledOnce();
      expect(flow.display()).toMatchObject({
        kind: 'job',
        job: { state: 'completed', items: [{ state: 'imported' }, remote] },
        failure: undefined,
      });
    } finally {
      dispose();
    }
  });

  it('clears an unresolved upload when the final job read shows it committed', async () => {
    const api = transport();
    const upload = api.source.upload;
    api.source.upload = vi.fn(async (id, key, file, signal) => {
      await upload(id, key, file, signal);
      return err('request-failed' as const);
    });
    // The item read is lost too; only the final job read can settle it.
    api.source.item = vi.fn(async () => err('request-failed' as const));
    const { flow, dispose } = mount(api.source);
    try {
      flow.select([eml('one.eml')], 'archive');
      await ready(flow);
      flow.dispatch({ t: 'confirm' });
      await ready(flow);
      expect(api.source.item).toHaveBeenCalledOnce();
      expect(api.source.get).toHaveBeenCalledOnce();
      expect(flow.display()).toMatchObject({
        kind: 'job',
        job: { state: 'completed', items: [{ state: 'imported' }] },
        failure: undefined,
      });
    } finally {
      dispose();
    }
  });

  it('treats a receipt for another occurrence as an unresolved upload', async () => {
    const api = transport();
    const upload = api.source.upload;
    api.source.upload = vi.fn(async (id, key, file, signal) => {
      const result = await upload(id, key, file, signal);
      return result.map((receipt) => ({
        ...receipt,
        item: { ...receipt.item, key: 'another-occurrence' },
      }));
    });
    api.source.get = vi.fn(async () => err('request-failed' as const));
    const { flow, dispose } = mount(api.source);
    try {
      flow.select([eml('one.eml')], 'archive');
      await ready(flow);
      flow.dispatch({ t: 'confirm' });
      await ready(flow);
      expect(flow.display()).toMatchObject({
        kind: 'job',
        job: { state: 'running', items: [{ state: 'pending' }] },
        failure: 'request-failed',
      });
    } finally {
      dispose();
    }
  });

  it('can upload the matched subset when a later reselected file cannot be read', async () => {
    const api = transport();
    const first = mount(api.source);
    first.flow.select(
      [eml('one.eml'), eml('two.eml', 'Second message')],
      'archive'
    );
    await ready(first.flow);
    const planned = api.current();
    first.dispose();
    api.save({ ...planned, state: 'paused' });
    const { flow, dispose } = mount(api.source);
    try {
      flow.dispatch({ t: 'open', id: planned.id });
      await ready(flow);
      const unreadable = eml('two.eml', 'Second message');
      unreadable.arrayBuffer = async () => {
        throw new Error('File unavailable');
      };
      flow.select([eml('renamed.eml'), unreadable], 'archive');
      await ready(flow);
      expect(flow.display()).toMatchObject({
        kind: 'job',
        available: 1,
        failure: 'read-failed',
      });
      flow.dispatch({ t: 'confirm' });
      await ready(flow);
      expect(api.current().items.map((item) => item.state)).toEqual([
        'imported',
        'pending',
      ]);
    } finally {
      dispose();
    }
  });

  const compactReceipt = (
    state: ImportItemReceipt['job_state'],
    item: Partial<ImportItemReceipt['item']> = {}
  ): ImportItemReceipt => ({
    job_id: 'job',
    target_link_id: 'archive',
    job_state: state,
    updated_at: '2026-12-14T12:00:00Z',
    item: {
      deleted: false,
      already_present: false,
      state: 'imported',
      thread_id: 'thread',
      entry: {
        key: 'message',
        filename: 'message.eml',
        sha256: 'a'.repeat(64),
        size: 10,
        is_read: true,
        is_starred: false,
      },
      ...item,
    },
  });

  it('sends compact uploads, reads one lost item, and patches only a loaded history row', async () => {
    const queryClient = new QueryClient();
    const account = { userId: 'owner', session: 1 };
    const queryKey = mailImportKeys.historyPages(
      account.userId,
      account.session
    ).queryKey;
    const uploaded = vi.fn(async () => ok(compactReceipt('running')));
    const read = vi.fn(async () =>
      ok(
        compactReceipt('completed', {
          state: 'failed',
          error: 'invalid_message',
        })
      )
    );
    const source = createMailImportSource({
      account,
      queryClient,
      isCurrentAccount: () => true,
      captureTrace: () => ({ run: (work) => work() }),
      client: {
        createMailImport: async () => err([]),
        getMailImport: async () => err([]),
        controlMailImport: async () => err([]),
        uploadMailImportItem: uploaded,
        getMailImportItem: read,
        previewMailImportRollback: async () => err([]),
        rollbackMailImport: async () => err([]),
      },
    });
    const pending: MailImportJob = {
      id: 'job',
      targetLinkId: 'archive',
      state: 'running',
      createdAt: '2026-12-14T12:00:00Z',
      fallbackReceivedAt: '2026-12-14T12:00:00Z',
      items: [
        {
          key: 'message',
          filename: 'message.eml',
          sha256: 'a'.repeat(64),
          size: 10,
          state: 'pending',
          deleted: false,
          alreadyPresent: false,
        },
        {
          key: 'other',
          filename: 'other.eml',
          sha256: 'b'.repeat(64),
          size: 20,
          state: 'pending',
          deleted: false,
          alreadyPresent: false,
        },
      ],
    };
    const unrelated = { ...pending, id: 'unrelated' };
    try {
      const signal = new AbortController().signal;
      // Unknown history is neither created nor reloaded by a receipt.
      expect(
        await source.upload('job', 'message', eml('m.eml'), signal)
      ).toEqual(
        ok({
          jobId: 'job',
          targetLinkId: 'archive',
          state: 'running',
          item: { ...pending.items[0], state: 'imported', threadId: 'thread' },
        })
      );
      expect(queryClient.getQueryState(queryKey)).toBeUndefined();
      queryClient.setQueryData<MailImportHistoryData>(queryKey, {
        pages: [{ jobs: [unrelated, pending], nextCursor: 'older' }],
        pageParams: [undefined],
      });
      const before = queryClient.getQueryData(queryKey);
      uploaded.mockResolvedValueOnce(
        ok(
          compactReceipt('completed', {
            entry: { ...compactReceipt('running').item.entry, key: 'other' },
          })
        )
      );
      // A reply for another occurrence is rejected before any cache write.
      expect(
        (await source.upload('job', 'message', eml('m.eml'), signal)).isErr()
      ).toBe(true);
      expect(queryClient.getQueryData(queryKey)).toBe(before);
      const lost = await source.item('job', 'message', signal);
      expect(read).toHaveBeenCalledExactlyOnceWith('job', 'message', signal);
      expect(lost.map((receipt) => receipt.state)).toEqual(ok('completed'));
      const [page] =
        queryClient.getQueryData<MailImportHistoryData>(queryKey)!.pages;
      expect(page.nextCursor).toBe('older');
      expect(page.jobs[0]).toBe(unrelated);
      // A receipt is unordered: only full reads change a history row's state.
      expect(page.jobs[1]).toEqual({
        ...pending,
        items: [
          {
            ...pending.items[0],
            state: 'failed',
            error: 'invalid_message',
            threadId: 'thread',
          },
          pending.items[1],
        ],
      });
      expect(uploaded).toHaveBeenCalledTimes(2);
    } finally {
      queryClient.clear();
    }
  });

  it('ignores a receipt whose frozen entry disagrees with a loaded history row', async () => {
    const client = new QueryClient();
    const queryKey = ['mail-import-history'];
    const job: MailImportJob = {
      id: 'job',
      targetLinkId: 'archive',
      state: 'running',
      createdAt: '2026-12-14T12:00:00Z',
      fallbackReceivedAt: '2026-12-14T12:00:00Z',
      items: [
        {
          key: 'message',
          filename: 'message.eml',
          sha256: 'a'.repeat(64),
          size: 10,
          state: 'pending',
          deleted: false,
          alreadyPresent: false,
        },
      ],
    };
    const history: MailImportHistoryData = {
      pages: [{ jobs: [job], nextCursor: null }],
      pageParams: [undefined],
    };
    try {
      client.setQueryData(queryKey, history);
      const updatedAt = client.getQueryState(queryKey)?.dataUpdatedAt;
      await updateMailImportHistoryItem(
        client,
        queryKey,
        {
          jobId: 'job',
          targetLinkId: 'archive',
          state: 'completed',
          item: { ...job.items[0], sha256: 'c'.repeat(64), state: 'imported' },
        },
        () => true
      );
      expect(client.getQueryData(queryKey)).toBe(history);
      expect(client.getQueryState(queryKey)?.dataUpdatedAt).toBe(updatedAt);
    } finally {
      client.clear();
    }
  });

  it('keeps unknown history incomplete and preserves loaded pages when a receipt cancels an old list', async () => {
    const client = new QueryClient({
      defaultOptions: { queries: { retry: false } },
    });
    const queryKey = ['mail-import-history'];
    const job: MailImportJob = {
      id: 'new-job',
      targetLinkId: 'archive',
      state: 'completed',
      items: [],
      createdAt: '2026-12-14T12:00:00Z',
      fallbackReceivedAt: '2026-12-14T12:00:00Z',
    };
    try {
      await updateMailImportHistory(client, queryKey, job, () => true);
      expect(client.getQueryData(queryKey)).toBeUndefined();
      const older = { ...job, id: 'older', state: 'paused' as const };
      const oldest = { ...job, id: 'oldest', state: 'running' as const };
      const history: MailImportHistoryData = {
        pages: [
          { jobs: [older], nextCursor: 'page-two' },
          { jobs: [oldest], nextCursor: 'page-three' },
        ],
        pageParams: [undefined, 'page-two'],
      };
      client.setQueryData(queryKey, history);
      let settle!: (page: MailImportHistoryPage) => void;
      const oldList = new Promise<MailImportHistoryPage>((resolve) => {
        settle = resolve;
      });
      const request = ResultAsync.fromPromise(
        client.fetchInfiniteQuery({
          queryKey,
          initialPageParam: undefined,
          queryFn: () => oldList,
          getNextPageParam: () => undefined,
        }),
        () => 'cancelled'
      );
      await updateMailImportHistory(client, queryKey, job, () => true);
      settle({ jobs: [], nextCursor: null });
      await request;
      const expected = {
        ...history,
        pages: [{ ...history.pages[0], jobs: [job, older] }, history.pages[1]],
      };
      expect(client.getQueryData(queryKey)).toEqual(expected);
      await updateMailImportHistory(
        client,
        queryKey,
        { ...job, state: 'cancelled' },
        () => false
      );
      expect(client.getQueryData(queryKey)).toEqual(expected);
      await updateMailImportHistory(
        client,
        queryKey,
        { ...oldest, state: 'paused' },
        () => true
      );
      expect(client.getQueryData(queryKey)).toEqual({
        ...expected,
        pages: [
          expected.pages[0],
          { ...history.pages[1], jobs: [{ ...oldest, state: 'paused' }] },
        ],
      });
    } finally {
      client.clear();
    }
  });

  it('keeps explicit requests fresh and traced without replaying writes or retaining interrupted receipts', async () => {
    const queryClient = new QueryClient({
      defaultOptions: { mutations: { retry: 2 } },
    });
    const account = { userId: 'owner', session: 1 };
    const queryKey = mailImportKeys.historyPages(
      account.userId,
      account.session
    ).queryKey;
    const job: ImportJob = {
      id: 'job',
      target_link_id: 'archive',
      state: 'paused',
      entries: [],
      created_at: '2026-12-14T12:00:00Z',
      updated_at: '2026-12-14T12:00:00Z',
      fallback_received_at: '2026-12-14T12:00:00Z',
      counts: {
        pending: 0,
        imported: 0,
        failed: 0,
        already_present: 0,
        total: 0,
        total_bytes: 0,
        imported_bytes: 0,
      },
    };
    let active = true;
    let phase: string | undefined;
    const observed: (string | undefined)[] = [];
    let controlRequests = 0;
    let uploads = 0;
    let reads = 0;
    let serverJob = job;
    let started = Promise.withResolvers<void>();
    let receipt = Promise.withResolvers<ImportItemReceipt>();
    const source = createMailImportSource({
      account,
      queryClient,
      isCurrentAccount: () => active,
      captureTrace: () => {
        const captured = phase;
        return {
          run(work) {
            const previous = phase;
            phase = captured;
            try {
              return work();
            } finally {
              phase = previous;
            }
          },
        };
      },
      client: {
        createMailImport: async () => {
          observed.push(phase);
          return ok(job);
        },
        getMailImport: async () => {
          reads++;
          observed.push(phase);
          return ok(serverJob);
        },
        controlMailImport: async () => {
          controlRequests++;
          return err([{ code: 'HTTP_ERROR', message: 'Offline' }]);
        },
        uploadMailImportItem: async () => {
          observed.push(phase);
          uploads++;
          started.resolve();
          return ok(await receipt.promise);
        },
        getMailImportItem: async () =>
          err([{ code: 'HTTP_ERROR', message: 'Offline' }]),
        previewMailImportRollback: async () => err([]),
        rollbackMailImport: async () => err([]),
      },
    });
    queryClient.setQueryData<MailImportHistoryData>(queryKey, {
      pages: [{ jobs: [], nextCursor: 'older' }],
      pageParams: [undefined],
    });
    const failures: unknown[] = [];
    const unsubscribe = queryClient.getMutationCache().subscribe((event) => {
      if (event.type === 'updated' && event.mutation.state.status === 'error')
        failures.push(event.mutation.state.error);
    });
    const wasOnline = onlineManager.isOnline();
    queryClient.mount();
    onlineManager.setOnline(false);
    try {
      phase = 'plan';
      const planned = source.create(
        {
          id: 'job',
          targetLinkId: 'archive',
          files: [],
          fallbackReceivedAt: job.created_at,
        },
        new AbortController().signal
      );
      phase = undefined;
      expect(queryClient.getMutationCache().getAll()[0]?.state.isPaused).toBe(
        false
      );
      expect((await planned).isOk()).toBe(true);
      expect(observed).toEqual(['plan']);
      expect(
        (
          await source.control('job', 'pause', new AbortController().signal)
        ).isErr()
      ).toBe(true);
      expect(controlRequests).toBe(1);
      expect(failures).toHaveLength(1);
      expect(queryClient.getMutationCache().getAll()).toEqual([]);
      onlineManager.setOnline(true);
      await queryClient.resumePausedMutations();
      expect(controlRequests).toBe(1);
      onlineManager.setOnline(false);
      const jobKey = mailImportKeys.job(
        account.userId,
        account.session,
        job.id
      ).queryKey;
      queryClient.setQueryData(jobKey, job);
      const oldStarted = Promise.withResolvers<void>();
      const oldReceipt = Promise.withResolvers<ImportJob>();
      const oldRead = ResultAsync.fromPromise(
        queryClient.fetchQuery({
          queryKey: jobKey,
          networkMode: 'always',
          queryFn: () => {
            oldStarted.resolve();
            return oldReceipt.promise;
          },
        }),
        () => 'cancelled'
      );
      await oldStarted.promise;
      serverJob = { ...job, state: 'running' };
      phase = 'reconcile';
      const fresh = source.get(job.id, new AbortController().signal);
      phase = undefined;
      expect((await fresh).map((job) => job.state)).toEqual(ok('running'));
      expect(observed.at(-1)).toBe('reconcile');
      oldReceipt.resolve(job);
      await oldRead;
      expect(queryClient.getQueryData<ImportJob>(jobKey)?.state).toBe(
        'running'
      );
      serverJob = { ...job, state: 'completed' };
      expect(
        (await source.get(job.id, new AbortController().signal)).map(
          (job) => job.state
        )
      ).toEqual(ok('completed'));
      expect(reads).toBe(2);
      const history = queryClient.getQueryData(queryKey);
      for (const interruption of ['abort', 'account'] as const) {
        started = Promise.withResolvers<void>();
        receipt = Promise.withResolvers<ImportItemReceipt>();
        const controller = new AbortController();
        phase = `upload-${interruption}`;
        const pending = source.upload(
          'job',
          'message',
          eml('message.eml'),
          controller.signal
        );
        phase = undefined;
        await started.promise;
        expect(observed.at(-1)).toBe(`upload-${interruption}`);
        expect(queryClient.isMutating()).toBe(1);
        expect(queryClient.getMutationCache().getAll()[0]?.state.isPaused).toBe(
          false
        );
        if (interruption === 'abort') controller.abort();
        else active = false;
        receipt.resolve(compactReceipt('cancelled'));
        expect((await pending).isErr()).toBe(true);
        expect(queryClient.getQueryData(queryKey)).toEqual(history);
        expect(queryClient.getMutationCache().getAll()).toEqual([]);
      }
      expect(
        (
          await source.control('job', 'pause', new AbortController().signal)
        ).isErr()
      ).toBe(true);
      expect(controlRequests).toBe(1);
      expect(uploads).toBe(2);
    } finally {
      unsubscribe();
      onlineManager.setOnline(wasOnline);
      queryClient.unmount();
      queryClient.clear();
    }
  });

  it('resumes history after reconnecting and retries beyond an empty page without losing loaded jobs', async () => {
    const client = new QueryClient();
    const wasOnline = onlineManager.isOnline();
    const newer: ImportJob = {
      id: 'newer',
      target_link_id: 'archive',
      state: 'paused',
      created_at: '2026-12-14T12:00:00.100Z',
      updated_at: '2026-12-14T12:00:00Z',
      fallback_received_at: '2026-12-14T12:00:00Z',
      counts: {
        pending: 1,
        imported: 0,
        failed: 0,
        already_present: 0,
        total: 1,
        total_bytes: 10,
        imported_bytes: 0,
      },
      entries: [
        {
          deleted: false,
          already_present: false,
          state: 'pending',
          entry: {
            key: 'message',
            filename: 'message.eml',
            sha256: 'a'.repeat(64),
            size: 10,
            is_read: true,
            is_starred: false,
          },
        },
      ],
    };
    const older = { ...newer, id: 'older', created_at: '2026-12-14T12:00:00Z' };
    let failedOnce = false;
    const options = mailImportHistoryQueryOptions(
      { userId: 'owner', session: 1 },
      {
        async listMailImports(_signal, cursor) {
          if (cursor === undefined)
            return ok({ jobs: [], next_cursor: 'visible-page' });
          if (cursor === 'visible-page')
            return ok({ jobs: [newer], next_cursor: 'older-page' });
          if (cursor !== 'older-page') throw new Error('Unexpected cursor');
          if (!failedOnce) {
            failedOnce = true;
            throw new Error('Older page unavailable');
          }
          return ok({ jobs: [older], next_cursor: null });
        },
      },
      () => {}
    );
    const observer = new InfiniteQueryObserver(client, {
      ...options,
      enabled: false,
    });
    const unsubscribe = observer.subscribe(() => {});
    client.mount();
    try {
      onlineManager.setOnline(false);
      const first = observer.fetchNextPage();
      expect(observer.getCurrentResult().isPaused).toBe(true);
      onlineManager.setOnline(true);
      await first;
      expect(observer.getCurrentResult().data).toEqual([]);
      expect(observer.getCurrentResult().hasNextPage).toBe(true);
      await observer.fetchNextPage();
      expect(observer.getCurrentResult().data?.map((job) => job.id)).toEqual([
        'newer',
      ]);
      await observer.fetchNextPage();
      expect(observer.getCurrentResult().isFetchNextPageError).toBe(true);
      expect(observer.getCurrentResult().data?.map((job) => job.id)).toEqual([
        'newer',
      ]);
      expect(
        client.getQueryData<MailImportHistoryData>(options.queryKey)?.pageParams
      ).toEqual([undefined, 'visible-page']);
      await observer.fetchNextPage();
      expect(observer.getCurrentResult().data?.map((job) => job.id)).toEqual([
        'newer',
        'older',
      ]);
      expect(observer.getCurrentResult().hasNextPage).toBe(false);
      expect(
        client.getQueryData<MailImportHistoryData>(options.queryKey)?.pageParams
      ).toEqual([undefined, 'visible-page', 'older-page']);
    } finally {
      onlineManager.setOnline(wasOnline);
      unsubscribe();
      client.unmount();
      client.clear();
    }
  });

  it('rejects a history page that arrives after the account changes', async () => {
    const client = new QueryClient();
    let active = true;
    let started!: () => void;
    const begin = new Promise<void>((resolve) => {
      started = resolve;
    });
    let settle!: (response: ListImportsResponse) => void;
    const pending = new Promise<ListImportsResponse>((resolve) => {
      settle = resolve;
    });
    const options = mailImportHistoryQueryOptions(
      { userId: 'previous-owner', session: 1 },
      {
        async listMailImports() {
          started();
          return ok(await pending);
        },
      },
      () => {
        if (!active) throw new Error('Account changed');
      }
    );
    try {
      const request = ResultAsync.fromPromise(
        client.fetchInfiniteQuery(options),
        () => 'account-changed'
      );
      await begin;
      active = false;
      settle({ jobs: [], next_cursor: 'obsolete-page' });
      expect((await request).isErr()).toBe(true);
      expect(client.getQueryData(options.queryKey)).toBeUndefined();
    } finally {
      client.clear();
    }
  });

  it('aborts the active upload and rejects late results after account disposal', async () => {
    const api = transport();
    let settle!: (
      value: Result<MailImportItemReceipt, MailImportFailure>
    ) => void;
    api.source.upload = vi.fn(
      () =>
        new Promise<Result<MailImportItemReceipt, MailImportFailure>>(
          (resolve) => {
            settle = resolve;
          }
        )
    );
    let active = true;
    const { flow, dispose } = mount(api.source, () => active);
    flow.select([eml('one.eml'), eml('two.eml')], 'archive');
    await ready(flow);
    flow.dispatch({ t: 'confirm' });
    await vi.waitFor(() => expect(api.source.upload).toHaveBeenCalledOnce());
    const signal = vi.mocked(api.source.upload).mock.calls[0][3];
    active = false;
    dispose();
    expect(signal.aborted).toBe(true);
    settle(ok(receiptOf(api.current(), api.current().items[0].key)));
    await Promise.resolve();
    await Promise.resolve();
    expect(api.source.upload).toHaveBeenCalledOnce();
  });

  it('pauses the server job, aborts the active upload, and ignores its late receipt', async () => {
    const api = transport();
    let settle!: (
      value: Result<MailImportItemReceipt, MailImportFailure>
    ) => void;
    api.source.upload = vi.fn(
      () =>
        new Promise<Result<MailImportItemReceipt, MailImportFailure>>(
          (resolve) => {
            settle = resolve;
          }
        )
    );
    const { flow, dispose } = mount(api.source);
    try {
      flow.select([eml('one.eml'), eml('two.eml')], 'archive');
      await ready(flow);
      flow.dispatch({ t: 'confirm' });
      await vi.waitFor(() => expect(api.source.upload).toHaveBeenCalledOnce());
      const signal = vi.mocked(api.source.upload).mock.calls[0][3];
      const late = {
        ...receiptOf(api.current(), api.current().items[0].key),
        state: 'completed' as const,
      };
      flow.dispatch({ t: 'control', action: 'pause' });
      await ready(flow);
      expect(signal.aborted).toBe(true);
      expect(api.current().state).toBe('paused');
      settle(ok(late));
      await Promise.resolve();
      await Promise.resolve();
      expect(flow.display()).toMatchObject({
        kind: 'job',
        job: { state: 'paused' },
      });
      expect(api.source.upload).toHaveBeenCalledOnce();
    } finally {
      dispose();
    }
  });

  it('reconciles saved server state when a control request fails after the final upload commits', async () => {
    const api = transport();
    let uploadStarted!: () => void;
    const uploading = new Promise<void>((resolve) => {
      uploadStarted = resolve;
    });
    const normalControl = api.source.control;
    api.source.upload = vi.fn(
      () =>
        new Promise<Result<MailImportItemReceipt, MailImportFailure>>(() => {
          uploadStarted();
        })
    );
    api.source.control = vi.fn(async (id, action, signal) => {
      if (action === 'pause') {
        const job = api.current();
        api.save({
          ...job,
          state: 'completed',
          items: job.items.map((item) => ({
            ...item,
            state: 'imported' as const,
            threadId: `thread-${item.key}`,
          })),
        });
        return err('request-failed');
      }
      return normalControl(id, action, signal);
    });
    const { flow, dispose } = mount(api.source);
    try {
      flow.select([eml('one.eml')], 'archive');
      await ready(flow);
      flow.dispatch({ t: 'confirm' });
      await uploading;
      flow.dispatch({ t: 'control', action: 'pause' });
      await ready(flow);
      expect(flow.display()).toMatchObject({
        kind: 'job',
        job: { state: 'completed' },
        failure: 'request-failed',
      });
      expect(api.source.get).toHaveBeenCalledOnce();
    } finally {
      dispose();
    }
  });
});
