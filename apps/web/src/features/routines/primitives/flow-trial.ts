import { fireAndForget } from '@core/util/fireAndForget';
import { createEffect, createSignal, on, onCleanup } from 'solid-js';
import type { FlowTrial, RoutineFlowApi } from '../queries/routine-flow';

export function createFlowTrial(
  api: Pick<RoutineFlowApi, 'start' | 'trial' | 'stop' | 'usage'>,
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
    trial()?.status === 'running' || trial()?.status === 'waiting_for_owner';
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
  async function refresh() {
    reset();
    controller = new AbortController();
    const { signal } = controller;
    const generationAtStart = generation,
      id = source.id(),
      wasRunning = running();
    try {
      const latest = await api.trial(id, pinned, signal);
      if (signal.aborted) return;
      setTrial(latest ?? undefined);
      setReady(true);
      setFailed(false);
      if (!latest) return;
      pinned = latest.runId;
      if (running()) {
        timer = setTimeout(() => fireAndForget(refresh(), 'routines'), 2000);
        return;
      }
      if (wasRunning)
        fireAndForget(
          source.refreshHistory().then(() => undefined),
          'routines'
        );
      const cost = await api
        .usage(id, latest.runId, signal)
        .catch(() => undefined);
      if (generationAtStart === generation) setUsage(cost);
    } catch {
      if (!signal.aborted) setFailed(true);
    }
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
      if (current === generation) await refresh();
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
