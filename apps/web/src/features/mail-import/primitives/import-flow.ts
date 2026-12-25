import { fireAndForget } from '@core/util/fireAndForget';
import type { MachineDef, Transition } from '@rox-one/machine';
import { createSolidMachine } from '@rox-one/machine/solid';
import { ResultAsync } from 'neverthrow';
import { match } from 'ts-pattern';
import { v7 } from 'uuid';
import type {
  MailImportDisplay,
  MailImportPhase,
  MailImportSource,
  MailImportTrace,
  MailImportTraceContext,
} from '../context/contracts';
import {
  applyMailImportReceipt,
  canRollBackMailImport,
  type MailFileDigest,
  type MailImportAction,
  type MailImportFailure,
  type MailImportItemReceipt,
  type MailImportJob,
  type MailImportPlan,
  type MailImportRollback,
  matchPendingMailFiles,
  validateMailFiles,
} from '../core/mail-import';

type SelectedMail = { digest: MailFileDigest; file: File; itemKey?: string };
type JobFiles = { job: MailImportJob; files: readonly SelectedMail[] };

export type MailImportFlowState =
  | { t: 'idle' }
  | {
      t: 'failed';
      failure: MailImportFailure;
      plan?: MailImportPlan;
      files?: readonly SelectedMail[];
    }
  | { t: 'loading'; id: string }
  | {
      t: 'hashing';
      files: readonly File[];
      selected: readonly SelectedMail[];
      plan: Omit<MailImportPlan, 'files'>;
      job?: MailImportJob;
    }
  | { t: 'planning'; plan: MailImportPlan; files: readonly SelectedMail[] }
  | ({
      t: 'job';
      failure?: MailImportFailure;
      /** A counted rollback waiting for the owner's confirmation. */
      rollback?: MailImportRollback;
    } & JobFiles)
  | ({ t: 'controlling'; action: MailImportAction } & JobFiles)
  | ({
      t: 'uploading';
      queue: readonly string[];
      /** Attempted occurrences whose outcome is still unknown or pending. */
      unresolved: readonly string[];
    } & JobFiles)
  // Locally merged receipts are not a global snapshot; read the job once.
  | ({ t: 'refreshing'; unresolved: readonly string[] } & JobFiles)
  | ({ t: 'previewing-rollback' } & JobFiles)
  | ({ t: 'rolling-back'; rollback: MailImportRollback } & JobFiles);

type FlowEvent =
  | { t: 'reset' }
  | { t: 'open'; id: string }
  | { t: 'select'; files: readonly File[]; plan: Omit<MailImportPlan, 'files'> }
  | { t: 'hashed'; selected: SelectedMail }
  | { t: 'loaded'; job: MailImportJob }
  | { t: 'failed'; failure: MailImportFailure; job?: MailImportJob }
  | { t: 'confirm' }
  | { t: 'retry-plan' }
  | { t: 'control'; action: 'pause' | 'cancel' }
  | { t: 'preview-rollback' }
  | { t: 'rollback-previewed'; rollback: MailImportRollback }
  | { t: 'dismiss-rollback' }
  | { t: 'confirm-rollback' }
  | { t: 'uploaded'; receipt?: MailImportItemReceipt };

function ready(
  job: MailImportJob,
  files: readonly SelectedMail[],
  failure?: MailImportFailure
): MailImportFlowState {
  return { t: 'job', job, files, failure };
}

function bindFiles(
  job: MailImportJob,
  files: readonly SelectedMail[]
): SelectedMail[] {
  const matches = matchPendingMailFiles(
    job,
    files.map((file) => file.digest)
  );
  return files.map((file) => ({
    ...file,
    itemKey: matches.find((entry) => entry.fileKey === file.digest.key)
      ?.itemKey,
  }));
}

export function availableMailFiles(
  job: MailImportJob,
  files: readonly SelectedMail[]
): string[] {
  return job.items
    .filter(
      (item) =>
        item.state === 'pending' &&
        files.some((file) => file.itemKey === item.key)
    )
    .map((item) => item.key);
}

function beginUpload(
  job: MailImportJob,
  files: readonly SelectedMail[]
): MailImportFlowState {
  if (job.state !== 'running') return ready(job, files);
  const queue = availableMailFiles(job, files);
  if (queue.length === 0)
    return ready(
      job,
      files,
      job.items.some((item) => item.state === 'pending')
        ? 'files-missing'
        : undefined
    );
  return { t: 'uploading', job, files, queue, unresolved: [] };
}

/** An attempted occurrence the authoritative job still lacks an outcome for. */
function unresolvedFailure(
  job: MailImportJob,
  unresolved: readonly string[]
): MailImportFailure | undefined {
  return job.items.some(
    (item) =>
      unresolved.includes(item.key) &&
      (item.state === 'pending' || item.state === 'unavailable')
  )
    ? 'request-failed'
    : undefined;
}

function transition(
  state: MailImportFlowState,
  event: FlowEvent
): Transition<MailImportFlowState, never> | undefined {
  return match(event)
    .with({ t: 'reset' }, () => ({ state: { t: 'idle' } as const }))
    .with({ t: 'open' }, ({ id }) => ({ state: { t: 'loading', id } as const }))
    .with({ t: 'select' }, ({ files, plan }) => {
      if (state.t !== 'idle' && state.t !== 'failed' && state.t !== 'job')
        return;
      // A lost create receipt may still have committed this exact manifest.
      // Require an explicit reset before selecting a different destination/files.
      if (state.t === 'failed' && state.plan) return;
      const failure = validateMailFiles(files);
      if (failure)
        return {
          state:
            state.t === 'job'
              ? ready(state.job, state.files, failure)
              : { t: 'failed' as const, failure },
        };
      const job = state.t === 'job' ? state.job : undefined;
      if (job && !['planned', 'running', 'paused'].includes(job.state)) return;
      return {
        state: {
          t: 'hashing' as const,
          files,
          selected: [],
          job,
          plan: job
            ? {
                id: job.id,
                targetLinkId: job.targetLinkId,
                fallbackReceivedAt: job.fallbackReceivedAt,
              }
            : plan,
        },
      };
    })
    .with({ t: 'hashed' }, ({ selected }) => {
      if (state.t !== 'hashing') return;
      const files = [...state.selected, selected];
      if (files.length < state.files.length)
        return { state: { ...state, selected: files } };
      if (state.job)
        return { state: ready(state.job, bindFiles(state.job, files)) };
      return {
        state: {
          t: 'planning' as const,
          plan: { ...state.plan, files: files.map((file) => file.digest) },
          files,
        },
      };
    })
    .with({ t: 'loaded' }, ({ job }) => {
      if (state.t === 'controlling') {
        return {
          state:
            state.action === 'start' || state.action === 'resume'
              ? beginUpload(job, state.files)
              : ready(job, state.files),
        };
      }
      if (state.t === 'planning')
        return { state: ready(job, bindFiles(job, state.files)) };
      if (state.t === 'loading') return { state: ready(job, []) };
      if (state.t === 'rolling-back') return { state: ready(job, state.files) };
      if (state.t === 'refreshing')
        return {
          state: ready(
            job,
            state.files,
            unresolvedFailure(job, state.unresolved)
          ),
        };
    })
    .with({ t: 'failed' }, ({ failure, job }) => {
      if (state.t === 'planning')
        return {
          state: {
            t: 'failed' as const,
            failure,
            plan: state.plan,
            files: state.files,
          },
        };
      if ('job' in state && state.job) {
        const current = job ?? state.job;
        return {
          state: ready(
            current,
            'selected' in state
              ? bindFiles(current, state.selected)
              : state.files,
            failure
          ),
        };
      }
      return { state: { t: 'failed' as const, failure } };
    })
    .with({ t: 'confirm' }, () => {
      if (state.t !== 'job') return;
      if (!['planned', 'paused', 'running'].includes(state.job.state)) return;
      const matches = availableMailFiles(state.job, state.files);
      if (matches.length === 0)
        return { state: ready(state.job, state.files, 'files-missing') };
      if (state.job.state === 'running')
        return { state: beginUpload(state.job, state.files) };
      return {
        state: {
          t: 'controlling' as const,
          job: state.job,
          files: state.files,
          action:
            state.job.state === 'planned'
              ? ('start' as const)
              : ('resume' as const),
        },
      };
    })
    .with({ t: 'retry-plan' }, () => {
      if (state.t === 'failed' && state.plan && state.files)
        return {
          state: {
            t: 'planning' as const,
            plan: state.plan,
            files: state.files,
          },
        };
    })
    .with({ t: 'control' }, ({ action }) => {
      if (
        state.t !== 'job' &&
        state.t !== 'uploading' &&
        state.t !== 'refreshing'
      )
        return;
      if (action === 'pause' && state.job.state !== 'running') return;
      if (
        action === 'cancel' &&
        !['planned', 'running', 'paused'].includes(state.job.state)
      )
        return;
      return {
        state: {
          t: 'controlling' as const,
          job: state.job,
          files: state.files,
          action,
        },
      };
    })
    .with({ t: 'preview-rollback' }, () => {
      if (state.t !== 'job' || !canRollBackMailImport(state.job)) return;
      return {
        state: {
          t: 'previewing-rollback' as const,
          job: state.job,
          files: state.files,
        },
      };
    })
    .with({ t: 'rollback-previewed' }, ({ rollback }) => {
      if (state.t !== 'previewing-rollback') return;
      return {
        state: {
          t: 'job' as const,
          job: state.job,
          files: state.files,
          rollback,
        },
      };
    })
    .with({ t: 'dismiss-rollback' }, () => {
      if (state.t !== 'job' || !state.rollback) return;
      return { state: ready(state.job, state.files) };
    })
    .with({ t: 'confirm-rollback' }, () => {
      if (state.t !== 'job' || !state.rollback) return;
      return {
        state: {
          t: 'rolling-back' as const,
          job: state.job,
          files: state.files,
          rollback: state.rollback,
        },
      };
    })
    .with({ t: 'uploaded' }, ({ receipt }) => {
      if (state.t !== 'uploading') return;
      const applied =
        receipt?.item.key === state.queue[0]
          ? applyMailImportReceipt(state.job, receipt)
          : undefined;
      const next = applied ?? state.job;
      const [key, ...queue] = state.queue;
      const unresolved =
        !applied ||
        receipt?.item.state === 'pending' ||
        receipt?.item.state === 'unavailable'
          ? [...state.unresolved, key]
          : state.unresolved;
      if (queue.length === 0 || next.state !== 'running')
        return {
          state: {
            t: 'refreshing' as const,
            job: next,
            files: state.files,
            unresolved,
          },
        };
      return { state: { ...state, job: next, queue, unresolved } };
    })
    .exhaustive();
}

const IMPORT_FLOW: MachineDef<MailImportFlowState, FlowEvent> = {
  idle: { on: transition },
  failed: { on: transition },
  loading: { on: transition },
  hashing: { on: transition },
  planning: { on: transition },
  job: { on: transition },
  controlling: { on: transition },
  uploading: { on: transition },
  refreshing: { on: transition },
  'previewing-rollback': { on: transition },
  'rolling-back': { on: transition },
};

/** A selected file is never uploaded by this operation. */
async function digestFile(file: File) {
  const bytes = await file.arrayBuffer();
  const digest = await crypto.subtle.digest('SHA-256', bytes);
  return Array.from(new Uint8Array(digest), (byte) =>
    byte.toString(16).padStart(2, '0')
  ).join('');
}

const untraced: MailImportTrace = (_phase, work) =>
  work({ run: (operation) => operation(), failed() {}, cancelled() {} });

/** Each asynchronous phase owns an abort signal and rejects late account results. */
export function createMailImportFlow(
  source: MailImportSource,
  isCurrentAccount: () => boolean,
  trace: MailImportTrace = untraced
) {
  function scope(
    phase: MailImportPhase,
    work: (
      signal: AbortSignal,
      dispatch: (event: FlowEvent) => void,
      context: MailImportTraceContext
    ) => Promise<void>,
    dispatch: (event: FlowEvent) => void
  ) {
    const controller = new AbortController();
    if (isCurrentAccount()) {
      // Source operations return Results; this boundary also contains file IO failures.
      const run = () =>
        trace(phase, async (context) => {
          const send = (event: FlowEvent) => {
            if (controller.signal.aborted || !isCurrentAccount()) {
              context.cancelled();
              return;
            }
            if (event.t === 'failed') context.failed(event.failure);
            context.run(() => dispatch(event));
          };
          const result = await ResultAsync.fromPromise(
            context.run(() => work(controller.signal, send, context)),
            () => 'request-failed' as const
          );
          if (result.isErr()) send({ t: 'failed', failure: result.error });
        });
      fireAndForget(run(), 'mail-import');
    }
    return () => controller.abort();
  }

  const reconcile = (
    jobId: string,
    signal: AbortSignal,
    context: MailImportTraceContext
  ) =>
    context.run(() =>
      trace({ name: 'reconcile', jobId }, async (reconciliation) => {
        const result = await reconciliation.run(() =>
          source.get(jobId, signal)
        );
        if (result.isErr()) reconciliation.failed(result.error);
        return result;
      })
    );

  const machine = createSolidMachine<MailImportFlowState, FlowEvent>({
    initial: { t: 'idle' },
    def: IMPORT_FLOW,
    scopes: {
      hashing: (state, dispatch) =>
        scope(
          {
            name: 'hash',
            jobId: state.plan.id,
            bytes: state.files[state.selected.length].size,
            count: state.files.length,
          },
          async (_signal, send) => {
            const file = state.files[state.selected.length];
            const result = await ResultAsync.fromPromise(
              digestFile(file),
              () => 'read-failed' as const
            );
            if (result.isErr())
              return send({ t: 'failed', failure: result.error });
            send({
              t: 'hashed',
              selected: {
                file,
                digest: {
                  key: v7(),
                  filename: file.name,
                  size: file.size,
                  sha256: result.value,
                },
              },
            });
          },
          dispatch
        ),
      planning: (state, dispatch) =>
        scope(
          {
            name: 'plan',
            jobId: state.plan.id,
            count: state.plan.files.length,
          },
          async (signal, send) => {
            const result = await source.create(state.plan, signal);
            send(
              result.isOk()
                ? { t: 'loaded', job: result.value }
                : { t: 'failed', failure: result.error }
            );
          },
          dispatch
        ),
      loading: (state, dispatch) =>
        scope(
          { name: 'load', jobId: state.id },
          async (signal, send) => {
            const result = await source.get(state.id, signal);
            send(
              result.isOk()
                ? { t: 'loaded', job: result.value }
                : { t: 'failed', failure: result.error }
            );
          },
          dispatch
        ),
      controlling: (state, dispatch) =>
        scope(
          { name: 'control', jobId: state.job.id, action: state.action },
          async (signal, send, context) => {
            const attempt = await ResultAsync.fromPromise(
              (async () =>
                source.control(state.job.id, state.action, signal))(),
              () => 'request-failed' as const
            );
            const result = attempt.andThen((value) => value);
            if (result.isOk()) return send({ t: 'loaded', job: result.value });
            if (signal.aborted || !isCurrentAccount()) {
              context.cancelled();
              return;
            }
            const saved = await reconcile(state.job.id, signal, context);
            send({
              t: 'failed',
              failure: result.error,
              job: saved.isOk() ? saved.value : undefined,
            });
          },
          dispatch
        ),
      uploading: (state, dispatch) =>
        scope(
          { name: 'upload', jobId: state.job.id, count: state.queue.length },
          async (signal, send, context) => {
            const key = state.queue[0];
            const selected = state.files.find((file) => file.itemKey === key);
            if (!selected) return send({ t: 'uploaded' });
            const attempt = await ResultAsync.fromPromise(
              (async () =>
                source.upload(state.job.id, key, selected.file, signal))(),
              () => 'request-failed' as const
            );
            const result = attempt.andThen((value) => value);
            if (result.isOk())
              return send({ t: 'uploaded', receipt: result.value });
            if (signal.aborted || !isCurrentAccount()) {
              context.cancelled();
              return;
            }
            context.failed(result.error);
            // A rejected MIME can be terminal in the ledger, and a lost response
            // can hide a committed import. Read that one item without retrying bytes.
            const saved = await context.run(() =>
              trace(
                { name: 'reconcile', jobId: state.job.id },
                async (reconciliation) => {
                  const read = await ResultAsync.fromPromise(
                    reconciliation.run(() =>
                      source.item(state.job.id, key, signal)
                    ),
                    () => 'request-failed' as const
                  ).andThen((value) => value);
                  if (read.isErr()) reconciliation.failed(read.error);
                  return read;
                }
              )
            );
            send({
              t: 'uploaded',
              receipt: saved.isOk() ? saved.value : undefined,
            });
          },
          dispatch
        ),
      refreshing: (state, dispatch) =>
        scope(
          { name: 'refresh', jobId: state.job.id },
          async (signal, send) => {
            const result = await source.get(state.job.id, signal);
            send(
              result.isOk()
                ? { t: 'loaded', job: result.value }
                : { t: 'failed', failure: result.error }
            );
          },
          dispatch
        ),
      'previewing-rollback': (state, dispatch) =>
        scope(
          { name: 'rollback_preview', jobId: state.job.id },
          async (signal, send) => {
            const result = await source.previewRollback(state.job.id, signal);
            send(
              result.isOk()
                ? { t: 'rollback-previewed', rollback: result.value }
                : { t: 'failed', failure: result.error }
            );
          },
          dispatch
        ),
      'rolling-back': (state, dispatch) =>
        scope(
          {
            name: 'rollback',
            jobId: state.job.id,
            count: state.rollback.removable,
          },
          async (signal, send, context) => {
            const result = await source.rollBack(state.job.id, signal);
            if (signal.aborted || !isCurrentAccount()) {
              context.cancelled();
              return;
            }
            // Every removed or kept message is recorded on the job, also when
            // the reply was lost, so the job alone tells the outcome.
            const saved = await reconcile(state.job.id, signal, context);
            const job = saved.isOk() ? saved.value : undefined;
            if (job && (result.isOk() || job.rolledBackAt))
              return send({ t: 'loaded', job });
            send({
              t: 'failed',
              failure: result.isErr() ? result.error : 'request-failed',
              job,
            });
          },
          dispatch
        ),
    },
  });
  return {
    ...machine,
    display(): MailImportDisplay {
      return match(machine.state())
        .returnType<MailImportDisplay>()
        .with({ t: 'idle' }, () => ({ kind: 'idle' }))
        .with({ t: 'failed' }, (state) => ({
          kind: 'failed',
          failure: state.failure,
          planTargetLinkId: state.plan?.targetLinkId,
        }))
        .with({ t: 'loading' }, () => ({ kind: 'loading' }))
        .with({ t: 'planning' }, () => ({ kind: 'planning' }))
        .with({ t: 'hashing' }, (state) => ({
          kind: 'hashing',
          done: state.selected.length,
          total: state.files.length,
        }))
        .with({ t: 'job' }, (state) => ({
          kind: 'job',
          job: state.job,
          available: availableMailFiles(state.job, state.files).length,
          busy: undefined,
          failure: state.failure,
          rollback: state.rollback,
        }))
        .with({ t: 'previewing-rollback' }, (state) => ({
          kind: 'job',
          job: state.job,
          available: 0,
          busy: 'rolling-back',
        }))
        .with({ t: 'rolling-back' }, (state) => ({
          kind: 'job',
          job: state.job,
          available: 0,
          busy: 'rolling-back',
          rollback: state.rollback,
        }))
        .with({ t: 'controlling' }, (state) => ({
          kind: 'job',
          job: state.job,
          available: 0,
          busy: 'controlling',
        }))
        .with({ t: 'uploading' }, (state) => ({
          kind: 'job',
          job: state.job,
          available: state.queue.length,
          busy: 'uploading',
        }))
        .with({ t: 'refreshing' }, (state) => ({
          kind: 'job',
          job: state.job,
          available: 0,
          busy: 'uploading',
        }))
        .exhaustive();
    },
    select(files: readonly File[], targetLinkId: string) {
      machine.dispatch({
        t: 'select',
        files,
        plan: {
          id: v7(),
          targetLinkId,
          fallbackReceivedAt: new Date().toISOString(),
        },
      });
    },
  };
}
