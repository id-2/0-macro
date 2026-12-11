export type Disposer = () => void;

export type DisposalError = { step: string; error: unknown };

/** LIFO, idempotent. One failing disposer never stops the others. */
export type DisposalScope = {
  add(step: string, dispose: Disposer): Disposer;
  /** Aborted when the scope is disposed. */
  readonly signal: AbortSignal;
  readonly disposed: () => boolean;
  /** Disposers still held. Zero after `dispose`. */
  readonly size: () => number;
  dispose(): readonly DisposalError[];
};

export function createDisposalScope(): DisposalScope {
  const controller = new AbortController();
  const entries: { step: string; dispose: Disposer }[] = [];
  let disposed = false;

  const add = (step: string, dispose: Disposer): Disposer => {
    if (disposed) {
      // A late registration after disable is undone at once.
      dispose();
      return () => {};
    }
    const entry = { step, dispose };
    entries.push(entry);
    let done = false;
    return () => {
      if (done) return;
      done = true;
      const index = entries.indexOf(entry);
      if (index !== -1) entries.splice(index, 1);
      dispose();
    };
  };

  const dispose = (): readonly DisposalError[] => {
    if (disposed) return [];
    disposed = true;
    controller.abort();
    const errors: DisposalError[] = [];
    while (entries.length > 0) {
      const entry = entries.pop();
      if (!entry) break;
      try {
        entry.dispose();
      } catch (error) {
        errors.push({ step: entry.step, error });
      }
    }
    return errors;
  };

  return {
    add,
    signal: controller.signal,
    disposed: () => disposed,
    size: () => entries.length,
    dispose,
  };
}
