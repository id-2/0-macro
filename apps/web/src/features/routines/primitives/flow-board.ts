import { fireAndForget } from '@core/util/fireAndForget';
import { batch, createEffect, createSignal, on, onCleanup } from 'solid-js';
import type { FlowLayout } from '../flow/types';
import type { BoundFlow, RoutineFlowApi } from '../queries/routine-flow';

export function createFlowBoard(
  api: Pick<RoutineFlowApi, 'load' | 'position' | 'reorder' | 'refresh'>,
  source: {
    id: () => string;
    revision: () => number;
    readOnly: () => boolean;
  }
) {
  const [board, setBoard] = createSignal<BoundFlow>();
  const [saving, setSaving] = createSignal(false);
  const [failed, setFailed] = createSignal(false);
  const [conflict, setConflict] = createSignal<BoundFlow>();
  let epoch = 0;
  let disposed = false;
  let cancel: AbortController | undefined;
  onCleanup(() => {
    disposed = true;
    epoch++;
    cancel?.abort();
  });
  function accept(binding: BoundFlow) {
    setBoard(binding);
    setConflict(undefined);
    setFailed(false);
  }
  async function reload() {
    const id = source.id(),
      rev = source.revision(),
      current = ++epoch;
    cancel?.abort();
    cancel = new AbortController();
    setFailed(false);
    setConflict(undefined);
    setBoard(undefined);
    try {
      const binding = await api.load(id, rev, cancel.signal);
      if (current === epoch) accept(binding);
    } catch {
      if (current === epoch) setFailed(true);
    }
  }
  createEffect(
    on([source.id, source.revision], () => {
      fireAndForget(reload(), 'routines');
    })
  );
  async function change(save: (b: BoundFlow) => Promise<void>) {
    const prior = board();
    if (
      disposed ||
      saving() ||
      !prior ||
      source.readOnly() ||
      conflict() ||
      failed() ||
      prior.scheduleId !== source.id() ||
      prior.revision !== source.revision()
    )
      return false;
    setSaving(true);
    const token = epoch;
    try {
      await save(prior);
      return true;
    } catch {
      if (token === epoch) {
        setBoard(prior);
        setFailed(true);
        try {
          const remote = await api.load(prior.scheduleId);
          if (
            token === epoch &&
            (remote.revision !== prior.revision ||
              remote.layoutRevision !== prior.layoutRevision)
          )
            setConflict(remote);
        } catch {
          /* Preserve the last accepted version until an explicit reload. */
        }
      }
      return false;
    } finally {
      if (!disposed) setSaving(false);
    }
  }
  function position(layout: FlowLayout) {
    return change(async (b) => {
      const positions = Object.entries(layout).map(([nodeId, p]) => ({
        nodeId,
        x: p.x,
        y: p.y,
      }));
      const optimistic = { ...b, positions };
      setBoard(optimistic);
      const saved = await api.position(b, positions);
      if (board() === optimistic && !disposed) accept(saved);
    });
  }
  async function validate() {
    const local = board();
    if (!local || source.readOnly() || saving() || failed()) return false;
    setSaving(true);
    const token = epoch;
    try {
      const latest = await api.load(local.scheduleId);
      if (disposed || token !== epoch) return false;
      if (
        latest.revision !== local.revision ||
        latest.layoutRevision !== local.layoutRevision ||
        latest.nodeIds.join() !== local.nodeIds.join() ||
        latest.stepKinds.join() !== local.stepKinds.join()
      ) {
        setConflict(latest);
        setFailed(true);
        return false;
      }
      return true;
    } catch {
      if (token === epoch) setFailed(true);
      return false;
    } finally {
      if (!disposed) setSaving(false);
    }
  }
  function reorder(ids: readonly string[]) {
    return change(async (b) => {
      await api.reorder(b, ids);
      if (disposed) return;
      // Invalidation refetches the real detail query. Never attach a speculative
      // order to a stale program, even if the subsequent GET failed.
      const updated = await api.load(b.scheduleId);
      if (disposed || source.id() !== b.scheduleId) return;
      if (
        updated.revision !== source.revision() ||
        updated.nodeIds.join() !== ids.join()
      ) {
        batch(() => {
          setConflict(updated);
          setFailed(true);
        });
        throw Error('order_not_observed');
      }
      cancel?.abort();
      epoch++;
      accept(updated);
    });
  }
  async function refresh() {
    try {
      await api.refresh();
      if (!disposed) await reload();
    } catch {
      if (!disposed) setFailed(true);
    }
  }
  return {
    board,
    validate,
    saving,
    failed,
    conflict,
    refresh,
    position,
    reorder,
  };
}
