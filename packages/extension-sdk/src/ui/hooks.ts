/**
 * SolidJS reactive hooks for extensions consuming the Rox `Host` API.
 * Every subscription and in-flight fetch binds to `host.context.signal` and
 * cleans up via `onCleanup` so deactivation leaves zero leaks.
 */
import { type Accessor, createEffect, createSignal, onCleanup } from 'solid-js';
import type { Host, ObjectRef, ObjectType, SettingValue } from '../index';

function linkAbortSignal(parent: AbortSignal): {
  controller: AbortController;
  unlink: () => void;
} {
  const controller = new AbortController();
  if (parent.aborted) {
    controller.abort(parent.reason);
    return { controller, unlink: () => {} };
  }
  const onAbort = () => controller.abort(parent.reason);
  parent.addEventListener('abort', onAbort, { once: true });
  return {
    controller,
    unlink: () => parent.removeEventListener('abort', onAbort),
  };
}

export interface HostStorageState<T> {
  readonly value: Accessor<T | undefined>;
  readonly revision: Accessor<number | undefined>;
  readonly loading: Accessor<boolean>;
  readonly error: Accessor<unknown>;
  readonly set: (
    next: T,
    options?: { ifRevision?: number }
  ) => Promise<number | undefined>;
  readonly remove: () => Promise<void>;
  readonly reload: () => Promise<void>;
}

/**
 * Reads and persists a single key in `host.storage` with reactive loading,
 * revision tracking, and cancellation on unmount or deactivation.
 */
export function useHostStorage<T = unknown>(
  host: Host,
  key: string | Accessor<string>,
  initial?: T
): HostStorageState<T> {
  const currentKey = () => (typeof key === 'function' ? key() : key);
  const [value, setValue] = createSignal<T | undefined>(initial);
  const [revision, setRevision] = createSignal<number | undefined>(undefined);
  const [loading, setLoading] = createSignal(true);
  const [error, setError] = createSignal<unknown>(undefined);
  let generation = 0;

  const loadForKey = async (targetKey: string, signal: AbortSignal) => {
    const token = ++generation;
    setLoading(true);
    setError(undefined);
    try {
      const entry = await host.storage.get<T>(targetKey);
      if (signal.aborted || token !== generation) return;
      if (entry) {
        setValue(() => entry.value);
        setRevision(entry.revision);
      } else {
        setValue(() => initial);
        setRevision(undefined);
      }
    } catch (err) {
      if (signal.aborted || token !== generation) return;
      setError(err);
    } finally {
      if (!signal.aborted && token === generation) {
        setLoading(false);
      }
    }
  };

  createEffect(() => {
    const targetKey = currentKey();
    const { controller, unlink } = linkAbortSignal(host.context.signal);
    onCleanup(() => {
      controller.abort();
      unlink();
    });
    void loadForKey(targetKey, controller.signal);
  });

  const set = async (
    next: T,
    options?: { ifRevision?: number }
  ): Promise<number | undefined> => {
    const targetKey = currentKey();
    if (host.context.signal.aborted) return undefined;
    setError(undefined);
    try {
      const result = await host.storage.set(targetKey, next, options);
      if (host.context.signal.aborted) return undefined;
      setValue(() => next);
      setRevision(result.revision);
      return result.revision;
    } catch (err) {
      if (!host.context.signal.aborted) setError(err);
      throw err;
    }
  };

  const remove = async (): Promise<void> => {
    const targetKey = currentKey();
    if (host.context.signal.aborted) return;
    setError(undefined);
    try {
      await host.storage.delete(targetKey);
      if (host.context.signal.aborted) return;
      setValue(() => initial);
      setRevision(undefined);
    } catch (err) {
      if (!host.context.signal.aborted) setError(err);
      throw err;
    }
  };

  const reload = async (): Promise<void> => {
    const { controller, unlink } = linkAbortSignal(host.context.signal);
    try {
      await loadForKey(currentKey(), controller.signal);
    } finally {
      unlink();
    }
  };

  return { value, revision, loading, error, set, remove, reload };
}

export interface HostSettingState<T extends SettingValue> {
  readonly value: Accessor<T>;
  readonly set: (next: T) => Promise<void>;
  readonly error: Accessor<unknown>;
}

function readSettingOrFallback<T extends SettingValue>(
  host: Host,
  key: string,
  fallback: T
): T {
  try {
    const raw = host.settings.get<T>(key);
    return raw === undefined ? fallback : raw;
  } catch {
    return fallback;
  }
}

/**
 * Subscribes reactively to a declared extension setting and disposes its
 * `settings.onChange` listener on cleanup.
 */
export function useHostSetting<T extends SettingValue = SettingValue>(
  host: Host,
  key: string,
  fallback: T
): HostSettingState<T> {
  const [value, setValue] = createSignal<T>(
    readSettingOrFallback(host, key, fallback)
  );
  const [error, setError] = createSignal<unknown>(undefined);

  const off = host.settings.onChange((changedKey) => {
    if (changedKey !== key || host.context.signal.aborted) return;
    setValue(() => readSettingOrFallback(host, key, fallback));
  });
  onCleanup(off);

  const set = async (next: T): Promise<void> => {
    if (host.context.signal.aborted) return;
    setError(undefined);
    try {
      await host.settings.set(key, next);
      if (!host.context.signal.aborted) {
        setValue(() => next);
      }
    } catch (err) {
      if (!host.context.signal.aborted) setError(err);
      throw err;
    }
  };

  return { value, set, error };
}

export interface HostDataState<T> {
  readonly data: Accessor<T | undefined>;
  readonly loading: Accessor<boolean>;
  readonly error: Accessor<unknown>;
  readonly refetch: () => Promise<void>;
}

/**
 * Runs an async host query reactively, aborting stale requests whenever
 * `deps` changes, the component unmounts, or `host.context.signal` aborts.
 */
export function useHostData<T>(
  host: Host,
  fetcher: (host: Host, signal: AbortSignal) => Promise<T>,
  deps?: Accessor<unknown>
): HostDataState<T> {
  const [data, setData] = createSignal<T | undefined>(undefined);
  const [loading, setLoading] = createSignal(true);
  const [error, setError] = createSignal<unknown>(undefined);
  let generation = 0;

  const execute = async (signal: AbortSignal) => {
    const token = ++generation;
    setLoading(true);
    setError(undefined);
    try {
      const result = await fetcher(host, signal);
      if (signal.aborted || token !== generation) return;
      setData(() => result);
    } catch (err) {
      if (signal.aborted || token !== generation) return;
      setError(err);
    } finally {
      if (!signal.aborted && token === generation) {
        setLoading(false);
      }
    }
  };

  createEffect(() => {
    deps?.();
    const { controller, unlink } = linkAbortSignal(host.context.signal);
    onCleanup(() => {
      controller.abort();
      unlink();
    });
    void execute(controller.signal);
  });

  const refetch = async (): Promise<void> => {
    const { controller, unlink } = linkAbortSignal(host.context.signal);
    try {
      await execute(controller.signal);
    } finally {
      unlink();
    }
  };

  return { data, loading, error, refetch };
}

export interface TargetObjectState<T extends ObjectType> {
  readonly ref: Accessor<ObjectRef<T> | undefined>;
  readonly id: Accessor<string | undefined>;
  readonly type: Accessor<T | undefined>;
  readonly title: Accessor<string | undefined>;
  readonly present: Accessor<boolean>;
}

/**
 * Exposes derived reactive accessors for an optional static or reactive
 * `ObjectRef` passed into a panel or slot contribution.
 */
export function useTargetObject<T extends ObjectType = ObjectType>(
  target: ObjectRef<T> | Accessor<ObjectRef<T> | undefined> | undefined
): TargetObjectState<T> {
  const ref: Accessor<ObjectRef<T> | undefined> = () =>
    typeof target === 'function' ? target() : target;
  const id: Accessor<string | undefined> = () => ref()?.id;
  const type: Accessor<T | undefined> = () => ref()?.type;
  const title: Accessor<string | undefined> = () => ref()?.title;
  const present: Accessor<boolean> = () => ref() !== undefined;
  return { ref, id, type, title, present };
}

export type HostTranslateFn = (
  messageKey: string,
  values?: Record<string, string | number>
) => string;

/**
 * Returns a namespace-bound translation helper backed by `host.ui.t`.
 */
export function useHostTranslate(host: Host): HostTranslateFn {
  return (messageKey, values) => host.ui.t(messageKey, values);
}
