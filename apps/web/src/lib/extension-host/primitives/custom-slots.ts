/**
 * Plugin-owned extensible slot registry (`defineSlot`).
 *
 * Allows an enabled extension to declare its own named extension point and
 * other enabled extensions to contribute into it with per-contributor 5/60s
 * error budget isolation and LIFO cleanup on owner unload.
 */
import { createSignal } from 'solid-js';
import { recordError } from '../core/rules';

export type CustomSlotOptions = {
  readonly description?: string;
  readonly maxContributors?: number;
};

export type CustomSlotContributor = {
  readonly id: string;
  readonly priority?: number;
  readonly render: (props: Readonly<Record<string, unknown>>) => unknown;
  readonly onDispose?: () => void;
};

export type CustomSlotDefinition = {
  readonly slotId: string;
  readonly owner: string;
  readonly description?: string;
  readonly maxContributors?: number;
};

export type CustomSlotContributorEntry = {
  readonly key: string;
  readonly slotId: string;
  readonly owner: string;
  readonly id: string;
  readonly priority: number;
  readonly render: CustomSlotContributor['render'];
};

export type CustomSlotRegistry = {
  defineSlot(
    owner: string,
    id: string,
    options?: CustomSlotOptions
  ): () => void;
  registerInSlot(
    owner: string,
    slotId: string,
    contributor: CustomSlotContributor
  ): () => void;
  listSlotContributors(slotId: string): readonly CustomSlotContributorEntry[];
  reportContributorError(key: string, error: unknown): boolean;
  isContributorOff(key: string): boolean;
  definitionOf(slotId: string): CustomSlotDefinition | undefined;
  unregisterOwner(owner: string): number;
};

type InternalContributor = {
  entry: CustomSlotContributorEntry;
  onDispose?: () => void;
};

function contributorKey(owner: string, slotId: string, id: string): string {
  return `${owner}/${slotId}/${id}`;
}

export function createCustomSlotRegistry(options?: {
  now?: () => number;
  onError?: (
    entry: CustomSlotContributorEntry,
    error: unknown,
    limitReached: boolean
  ) => void;
}): CustomSlotRegistry {
  const now = options?.now ?? (() => Date.now());
  const slots = new Map<string, CustomSlotDefinition>();
  const contributors = new Map<string, InternalContributor>();
  const ownerCleanups = new Map<string, Array<() => void>>();
  const errors = new Map<string, number[]>();
  const off = new Set<string>();
  const [version, setVersion] = createSignal(0);

  const bump = () => setVersion((v) => v + 1);

  const trackCleanup = (owner: string, cleanup: () => void) => {
    const stack = ownerCleanups.get(owner);
    if (stack) {
      stack.push(cleanup);
    } else {
      ownerCleanups.set(owner, [cleanup]);
    }
  };

  const defineSlot = (
    owner: string,
    id: string,
    slotOptions?: CustomSlotOptions
  ): (() => void) => {
    const existing = slots.get(id);
    if (existing && existing.owner !== owner) {
      throw new Error(
        `Custom slot ${id} is already owned by ${existing.owner}`
      );
    }
    slots.set(id, {
      slotId: id,
      owner,
      description: slotOptions?.description,
      maxContributors: slotOptions?.maxContributors,
    });
    bump();

    let disposed = false;
    const dispose = () => {
      if (disposed) return;
      disposed = true;
      const current = slots.get(id);
      if (current?.owner === owner) {
        slots.delete(id);
        for (const [key, item] of [...contributors]) {
          if (item.entry.slotId === id) {
            contributors.delete(key);
            errors.delete(key);
            off.delete(key);
            item.onDispose?.();
          }
        }
        bump();
      }
    };
    trackCleanup(owner, dispose);
    return dispose;
  };

  const registerInSlot = (
    owner: string,
    slotId: string,
    contributor: CustomSlotContributor
  ): (() => void) => {
    const key = contributorKey(owner, slotId, contributor.id);
    if (contributors.has(key)) {
      throw new Error(`Duplicate contributor registration ${key}`);
    }
    const definition = slots.get(slotId);
    if (definition?.maxContributors !== undefined) {
      const currentCount = [...contributors.values()].filter(
        (item) => item.entry.slotId === slotId
      ).length;
      if (currentCount >= definition.maxContributors) {
        throw new Error(
          `Custom slot ${slotId} reached maxContributors (${definition.maxContributors})`
        );
      }
    }
    const entry: CustomSlotContributorEntry = {
      key,
      slotId,
      owner,
      id: contributor.id,
      priority: contributor.priority ?? 0,
      render: contributor.render,
    };
    contributors.set(key, { entry, onDispose: contributor.onDispose });
    bump();

    let disposed = false;
    const dispose = () => {
      if (disposed) return;
      disposed = true;
      const removed = contributors.get(key);
      if (!removed) return;
      contributors.delete(key);
      errors.delete(key);
      off.delete(key);
      removed.onDispose?.();
      bump();
    };
    trackCleanup(owner, dispose);
    return dispose;
  };

  const listSlotContributors = (
    slotId: string
  ): readonly CustomSlotContributorEntry[] => {
    version();
    return [...contributors.values()]
      .filter(
        (item) => item.entry.slotId === slotId && !off.has(item.entry.key)
      )
      .map((item) => item.entry)
      .sort((a, b) => {
        if (b.priority !== a.priority) return b.priority - a.priority;
        return a.key < b.key ? -1 : a.key > b.key ? 1 : 0;
      });
  };

  const reportContributorError = (key: string, error: unknown): boolean => {
    const item = contributors.get(key);
    if (!item) return false;
    const budget = recordError(errors.get(key) ?? [], now());
    errors.set(key, budget.history);
    if (budget.limitReached) {
      off.add(key);
      errors.delete(key);
      bump();
    }
    options?.onError?.(item.entry, error, budget.limitReached);
    return budget.limitReached;
  };

  const isContributorOff = (key: string): boolean => {
    version();
    return off.has(key);
  };

  const definitionOf = (slotId: string): CustomSlotDefinition | undefined => {
    version();
    return slots.get(slotId);
  };

  const unregisterOwner = (owner: string): number => {
    const stack = ownerCleanups.get(owner);
    if (!stack) return 0;
    ownerCleanups.delete(owner);
    let ran = 0;
    // LIFO teardown so registrations unwind in exact reverse order.
    for (let i = stack.length - 1; i >= 0; i--) {
      try {
        stack[i]();
      } finally {
        ran += 1;
      }
    }
    return ran;
  };

  return {
    defineSlot,
    registerInSlot,
    listSlotContributors,
    reportContributorError,
    isContributorOff,
    definitionOf,
    unregisterOwner,
  };
}

const defaultCustomSlots = createCustomSlotRegistry();

export const defineSlot = defaultCustomSlots.defineSlot;
export const registerInSlot = defaultCustomSlots.registerInSlot;
export const listSlotContributors = defaultCustomSlots.listSlotContributors;
export const unregisterOwner = defaultCustomSlots.unregisterOwner;
export const reportCustomSlotContributorError =
  defaultCustomSlots.reportContributorError;
export const isCustomSlotContributorOff = defaultCustomSlots.isContributorOff;
