import { fireAndForget } from '@core/util/fireAndForget';
import { createEffect, createSignal, on, onCleanup } from 'solid-js';
import type { FlowTrial, RoutineFlowApi } from '../queries/routine-flow';

export function createFlowTrial(
  api: Pick<
    RoutineFlowApi,
    'start' | 'trial' | 'stop' | 'usage' | 'invalidateTrial'
  >,
  source: {
    id: () => string;
    revision: () => number;
    allowed: () => boolean;
    refreshHistory: () => Promise<unknown>;
  }
) {
  const [trial, setTrial] = createSignal<FlowTrial>();
  const [usage, setUsage] =
    createSignal<Awaited<ReturnType<RoutineFlowApi['usage']>>>();
  const [busy, setBusy] = createSignal(false);
  const [failed, setFailed] = createSignal(false);
  const [ready, setReady] = createSignal(false);
  const [retry, setRetry] = createSignal(false);
  const running = () =>
    (trial()?.status === 'running' && !trial()?.claimExpired) ||
    trial()?.status === 'waiting_for_owner';
  let timer: ReturnType<typeof setTimeout> | undefined;
  let requestKey: string | undefined;
  let pinned: string | undefined;
  let generation = 0;
  let controller: AbortController | undefined;
  function reset() {
    clearTimeout(timer);
    controller?.abort();
    generation++;
  }
  onCleanup(reset);
  function updateHistory() {
    fireAndForget(
      source.refreshHistory().then(() => undefined),
      'routines'
    );
  }
  async function readUsage(
    id: string,
    runId: string,
    signal: AbortSignal,
    attempt = 0
  ) {
    const cost = await api.usage(id, runId, signal).catch(() => undefined);
    if (signal.aborted) return;
    if (cost) setUsage(cost);
    // Execution history can commit just after the terminal run status.
    // Retry only the read, never the paid operation.
    if ((!cost || cost.partial) && attempt < 2 && !trial()?.claimExpired) {
      timer = setTimeout(
        () => {
          if (signal.aborted) return;
          updateHistory();
          fireAndForget(readUsage(id, runId, signal, attempt + 1), 'routines');
        },
        attempt === 0 ? 1500 : 4500
      );
    }
  }
  async function poll() {
    reset();
    controller = new AbortController();
    const { signal } = controller;
    const id = source.id();
    const previous = trial();
    const wasRunning = running();
    try {
      const latest = await api.trial(id, pinned, signal);
      if (signal.aborted) return;
      if (previous?.runId !== latest?.runId) setUsage(undefined);
      setTrial(latest ?? undefined);
      setReady(true);
      setFailed(false);
      if (!latest) return;
      pinned = latest.runId;
      if (running()) {
        timer = setTimeout(() => fireAndForget(poll(), 'routines'), 2000);
        return;
      }
      if (
        wasRunning ||
        previous?.runId !== latest.runId ||
        previous.status !== latest.status
      ) {
        api.invalidateTrial(id);
        updateHistory();
      }
      await readUsage(id, latest.runId, signal);
    } catch {
      if (!signal.aborted) setFailed(true);
    }
  }
  async function refresh() {
    if (busy()) return;
    // Follow a running or unconfirmed receipt by ID. A manual refresh after a
    // terminal state may discover a newer trial submitted by another client.
    if (trial() && !running()) pinned = undefined;
    await poll();
  }
  createEffect(
    on([source.id, source.revision], () => {
      reset();
      pinned = undefined;
      requestKey = undefined;
      setTrial(undefined);
      setUsage(undefined);
      setBusy(false);
      setReady(false);
      setRetry(false);
      setFailed(false);
      fireAndForget(refresh(), 'routines');
    })
  );
  async function act(action: 'start' | 'stop') {
    if (busy() || !ready()) return;
    const id = source.id(),
      revision = source.revision(),
      active = trial();
    if (action === 'start' && (!source.allowed() || running())) return;
    if (action === 'stop' && (!running() || !active)) return;
    reset();
    const current = generation;
    setBusy(true);
    setFailed(false);
    try {
      if (action === 'start') {
        // A lost POST response may already have consumed quota. Reuse its key.
        requestKey ??= crypto.randomUUID();
        const receipt = await api.start(id, revision, requestKey);
        if (current !== generation) return;
        pinned = receipt.runId;
        requestKey = undefined;
        setTrial(undefined);
        setUsage(undefined);
        setReady(false);
        setRetry(false);
      } else if (active) await api.stop(id, active.runId);
      if (current === generation) await poll();
    } catch {
      if (current === generation) {
        setFailed(true);
        setRetry(action === 'start');
      }
    } finally {
      if (source.id() === id && source.revision() === revision) setBusy(false);
    }
  }
  return { trial, usage, busy, running, failed, ready, retry, act, refresh };
}
