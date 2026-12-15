import { webcrypto } from 'node:crypto';
import type { ImportRun } from '@service-cognition/import';
import type {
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
  MailImportJob,
  MailImportPlan,
} from '../../mail-import/core/mail-import';
import { createMailImportFlow } from '../../mail-import/primitives/import-flow';
import { mailImportKeys } from '../../mail-import/queries/keys';
import { mailImportHistoryQueryOptions } from '../../mail-import/queries/mail-import-history';
import {
  createMailImportSource,
  type MailImportHistoryData,
  type MailImportHistoryPage,
  updateMailImportHistory,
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
    })),
  });
  function transport(initial?: MailImportJob) {
    let current = initial;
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
        return ok(current);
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
      get: (...args) => {
        expect(active).toBe('reconcile');
        return api.source.get(...args);
      },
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
      expect(api.source.get).toHaveBeenCalledOnce();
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
    let receipt = Promise.withResolvers<ImportJob>();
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
        receipt = Promise.withResolvers<ImportJob>();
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
        receipt.resolve({ ...job, state: 'cancelled' });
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
        total: 1,
        total_bytes: 10,
        imported_bytes: 0,
      },
      entries: [
        {
          deleted: false,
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
    let settle!: (value: Result<MailImportJob, MailImportFailure>) => void;
    api.source.upload = vi.fn(
      () =>
        new Promise<Result<MailImportJob, MailImportFailure>>((resolve) => {
          settle = resolve;
        })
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
    settle(ok(api.current()));
    await Promise.resolve();
    await Promise.resolve();
    expect(api.source.upload).toHaveBeenCalledOnce();
  });

  it('pauses the server job, aborts the active upload, and ignores its late receipt', async () => {
    const api = transport();
    let settle!: (value: Result<MailImportJob, MailImportFailure>) => void;
    api.source.upload = vi.fn(
      () =>
        new Promise<Result<MailImportJob, MailImportFailure>>((resolve) => {
          settle = resolve;
        })
    );
    const { flow, dispose } = mount(api.source);
    try {
      flow.select([eml('one.eml'), eml('two.eml')], 'archive');
      await ready(flow);
      flow.dispatch({ t: 'confirm' });
      await vi.waitFor(() => expect(api.source.upload).toHaveBeenCalledOnce());
      const signal = vi.mocked(api.source.upload).mock.calls[0][3];
      const late = { ...api.current(), state: 'completed' as const };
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
        new Promise<Result<MailImportJob, MailImportFailure>>(() => {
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
