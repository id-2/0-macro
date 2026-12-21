import { createStore, produce } from 'solid-js/store';
import type { Disposer } from '../core/disposal-scope';
import {
  CONTRIBUTION_KINDS,
  type ContributionKind,
  type ContributionOf,
  type PackageId,
} from '../core/types';

/** One registered contribution. The key is `<package id>/<contribution id>`. */
export type RegistryRow<K extends ContributionKind = ContributionKind> = {
  key: string;
  packageId: PackageId;
  namespace: string;
  contribution: ContributionOf<K>;
};

type RegistryState = { [K in ContributionKind]: RegistryRow<K>[] };

/** One reactive registry per kind. `register` returns the unregister. */
export type ExtensionRegistries = {
  rows<K extends ContributionKind>(kind: K): readonly RegistryRow<K>[];
  register<K extends ContributionKind>(kind: K, row: RegistryRow<K>): Disposer;
  countFor(packageId: PackageId, kind: ContributionKind): number;
  total(): number;
  /** Removes every row of a package. Used only to repair a host defect. */
  purge(packageId: PackageId): number;
};

function emptyState(): RegistryState {
  const state = {} as Record<ContributionKind, unknown[]>;
  for (const kind of CONTRIBUTION_KINDS) state[kind] = [];
  return state as RegistryState;
}

export function createExtensionRegistries(): ExtensionRegistries {
  const [state, setState] = createStore<RegistryState>(emptyState());

  const remove = (kind: ContributionKind, key: string) => {
    setState(
      produce((draft) => {
        const rows = draft[kind] as RegistryRow[];
        const index = rows.findIndex((row) => row.key === key);
        if (index !== -1) rows.splice(index, 1);
      })
    );
  };

  return {
    rows: (kind) => state[kind],
    register(kind, row) {
      if ((state[kind] as RegistryRow[]).some((r) => r.key === row.key)) {
        throw new Error(`Duplicate ${kind} registration ${row.key}`);
      }
      setState(
        produce((draft) => {
          (draft[kind] as RegistryRow[]).push(row as unknown as RegistryRow);
        })
      );
      let done = false;
      return () => {
        if (done) return;
        done = true;
        remove(kind, row.key);
      };
    },
    countFor(packageId, kind) {
      return (state[kind] as RegistryRow[]).filter(
        (row) => row.packageId === packageId
      ).length;
    },
    total() {
      let total = 0;
      for (const kind of CONTRIBUTION_KINDS) total += state[kind].length;
      return total;
    },
    purge(packageId) {
      let removed = 0;
      setState(
        produce((draft) => {
          for (const kind of CONTRIBUTION_KINDS) {
            const rows = draft[kind] as RegistryRow[];
            for (let i = rows.length - 1; i >= 0; i--) {
              if (rows[i]?.packageId === packageId) {
                rows.splice(i, 1);
                removed++;
              }
            }
          }
        })
      );
      return removed;
    },
  };
}
