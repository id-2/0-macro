/**
 * Health of every package the host knows: runtime state, registration counts,
 * the error budget and the audit transitions reported to the service.
 */
import { untrack } from 'solid-js';
import { createStore, reconcile, type SetStoreFunction } from 'solid-js/store';
import type {
  ExtensionHostServices,
  HealthTransition,
} from '../context/contracts';
import { recordError } from '../core/rules';
import {
  CONTRIBUTION_KINDS,
  type ExtensionErrorCode,
  type ExtensionHealth,
  type ExtensionRuntimeState,
  type PackageId,
  type RegistrationCounts,
} from '../core/types';
import type { PackageRecord } from './registration';
import type { ExtensionRegistries } from './registries';

export type HealthPatch = Partial<ExtensionHealth> & {
  state?: ExtensionRuntimeState;
};

export type HostHealth = {
  state: Record<PackageId, ExtensionHealth>;
  setState: SetStoreFunction<Record<PackageId, ExtensionHealth>>;
  /** The current health of a package, read without tracking. */
  peek(id: PackageId): ExtensionHealth | undefined;
  set(id: PackageId, version: string, patch: HealthPatch): void;
  refreshCounts(id: PackageId): void;
  /**
   * Reports an error, charges the package's error budget and records the
   * code. Returns true when the budget is spent and the package must stop.
   */
  fail(
    record: PackageRecord,
    code: ExtensionErrorCode,
    error: unknown,
    contributionId?: string
  ): boolean;
};

export function zeroCounts(): RegistrationCounts {
  const counts = { disposers: 0 } as RegistrationCounts;
  for (const kind of CONTRIBUTION_KINDS) counts[kind] = 0;
  return counts;
}

export function createHostHealth(input: {
  services: ExtensionHostServices;
  registries: ExtensionRegistries;
  records: ReadonlyMap<PackageId, PackageRecord>;
  now: () => number;
}): HostHealth {
  const { services, registries, records, now } = input;
  const [state, setState] = createStore<Record<PackageId, ExtensionHealth>>({});
  const peek = (id: PackageId) => untrack(() => state[id]);

  const counts = (id: PackageId): RegistrationCounts => {
    const result = zeroCounts();
    for (const kind of CONTRIBUTION_KINDS) {
      result[kind] = registries.countFor(id, kind);
    }
    const record = records.get(id);
    result.disposers =
      (record?.scope.size() ?? 0) + (record?.active?.scope.size() ?? 0);
    return result;
  };

  const set = (id: PackageId, version: string, patch: HealthPatch) => {
    const previous = peek(id);
    const base: Omit<ExtensionHealth, 'registrations'> = previous ?? {
      id,
      version,
      state: 'disabled',
      chunkLoaded: false,
      errorCount: 0,
      restartPending: false,
    };
    const next: ExtensionHealth = {
      ...base,
      id,
      version,
      ...patch,
      registrations: counts(id),
    };
    setState(id, reconcile(next));
    if (patch.state && patch.state !== previous?.state) {
      const transition: HealthTransition = {
        id,
        version,
        profileId: records.get(id)?.profileId ?? '',
        state: patch.state,
        errorCode: patch.lastErrorCode,
      };
      services.health?.report(transition);
    }
  };

  const refreshCounts = (id: PackageId) => {
    if (peek(id)) setState(id, 'registrations', reconcile(counts(id)));
  };

  const fail: HostHealth['fail'] = (
    record,
    code,
    error,
    contributionId = ''
  ) => {
    services.reportError?.(error ?? new Error(code), {
      surface: 'extension',
      extensionId: record.manifest.id,
      code,
      contributionId,
    });
    const budget = recordError(record.errors, now());
    record.errors = budget.history;
    const errorCount = (peek(record.manifest.id)?.errorCount ?? 0) + 1;
    set(record.manifest.id, record.manifest.version, {
      errorCount,
      lastErrorCode: code,
    });
    return budget.limitReached;
  };

  return { state, setState, peek, set, refreshCounts, fail };
}
