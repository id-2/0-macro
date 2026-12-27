/**
 * `slot` places: which rows fill an additive place, which row holds an
 * exclusive one, and the error budget of each slot contribution.
 *
 * The service picks every exclusive holder (`slotHolders` of the effective
 * set); this file only looks it up. A holder that throws while rendering
 * leaves the place to its built-in view; five throws inside the window turn
 * off that contribution alone until the package's next generation.
 */
import type { SlotId, TransformTarget } from '@rox-one/extension-sdk';
import { createSignal } from 'solid-js';
import type { ExtensionHostServices } from '../context/contracts';
import { recordError } from '../core/rules';
import type { ObjectType, PackageId } from '../core/types';
import type { HostHealth } from './health';
import { type PackageRecord, splitKey } from './registration';
import type { ExtensionRegistries, RegistryRow } from './registries';
import { type TransformRow, transformRowsFor } from './transforms';

export type SlotRow = RegistryRow<'slot'>;

export type SlotRuntime = {
  /** Rows of an additive place in key order, for one object type when given. */
  rowsFor(slot: SlotId, objectType?: ObjectType): readonly SlotRow[];
  /**
   * The row holding an exclusive place, or undefined when the built-in view
   * shows: no holder, the holder is not registered here, or it is off.
   */
  holderFor(slot: SlotId, qualifier?: string): SlotRow | undefined;
  /** Charges an error to one `slot` or `contentTransform` contribution. */
  reportSlotError(
    key: string,
    error: unknown,
    code?: 'RENDER_THREW' | 'CONTRACT_VIOLATION'
  ): void;
  /** True while the contribution is off by its error budget. */
  isOff(key: string): boolean;
  /** Live `contentTransform` rows of one list, in key order. */
  transformRowsFor(target: TransformTarget): readonly TransformRow[];
};

const LIVE = new Set(['enabled', 'loading', 'active']);

/** Holder key lookup: the qualifier first, then the whole place. */
export function holderKeyFor(
  holders: Readonly<Record<string, string>> | undefined,
  slot: SlotId,
  qualifier?: string
): string | undefined {
  if (!holders) return undefined;
  if (qualifier !== undefined) {
    const qualified = holders[`${slot}:${qualifier}`];
    if (qualified) return qualified;
  }
  return holders[slot];
}

export function createSlotRuntime(input: {
  services: ExtensionHostServices;
  registries: ExtensionRegistries;
  health: HostHealth;
  records: ReadonlyMap<PackageId, PackageRecord>;
  surfacesEnabled: () => boolean;
  now: () => number;
}): SlotRuntime {
  const { services, registries, health, records, surfacesEnabled, now } = input;
  // Key to the package generation it was turned off in.
  const off = new Map<string, number>();
  const errors = new Map<string, number[]>();
  const [offVersion, setOffVersion] = createSignal(0);

  const isOff = (key: string) => {
    offVersion();
    const generation = off.get(key);
    if (generation === undefined) return false;
    return records.get(splitKey(key).packageId)?.generation === generation;
  };

  const live = (row: { packageId: PackageId; key: string }) =>
    LIVE.has(health.state[row.packageId]?.state ?? '') && !isOff(row.key);

  const holders = () => {
    const state = services.enablement.effectiveSet();
    return state.status === 'ready' ? state.set.slotHolders : undefined;
  };

  return {
    rowsFor: (slot, objectType) => {
      if (!surfacesEnabled()) return [];
      return registries
        .rows('slot')
        .filter(
          (row) =>
            (row.contribution.slot as string) === slot &&
            row.contribution.mode === 'additive' &&
            (objectType === undefined ||
              (row.contribution.objectTypes ?? []).includes(objectType)) &&
            live(row)
        )
        .slice()
        .sort((a, b) => (a.key < b.key ? -1 : a.key > b.key ? 1 : 0));
    },
    holderFor: (slot, qualifier) => {
      if (!surfacesEnabled()) return undefined;
      const key = holderKeyFor(holders(), slot, qualifier);
      if (!key) return undefined;
      const row = registries.rows('slot').find((r) => r.key === key);
      return row && live(row) ? row : undefined;
    },
    reportSlotError: (key, error, code = 'RENDER_THREW') => {
      const { packageId, contributionId } = splitKey(key);
      const record = records.get(packageId);
      if (!record) return;
      services.reportError?.(error, {
        surface: 'extension',
        extensionId: packageId,
        code,
        contributionId,
      });
      const budget = recordError(errors.get(key) ?? [], now());
      errors.set(key, budget.history);
      health.set(packageId, record.manifest.version, {
        errorCount: (health.peek(packageId)?.errorCount ?? 0) + 1,
        lastErrorCode: code,
      });
      if (budget.limitReached) {
        off.set(key, record.generation);
        errors.delete(key);
        setOffVersion((v) => v + 1);
      }
    },
    isOff,
    transformRowsFor: (target) => {
      if (!surfacesEnabled()) return [];
      return transformRowsFor(registries.rows('contentTransform'), target)
        .filter(live)
        .sort((a, b) => (a.key < b.key ? -1 : a.key > b.key ? 1 : 0));
    },
  };
}
