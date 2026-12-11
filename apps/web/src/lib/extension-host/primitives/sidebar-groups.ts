/**
 * Sidebar group and bulk-action hook registry (v0.2, B08 / B16).
 *
 * Allows enabled packages declaring `sidebarGroup` contributions to group
 * conversations, agents, or tasks and expose bulk actions over selected items.
 * Disabling a package removes all of its groups and bulk actions with zero residue.
 */
import type {
  ObjectRef,
  SidebarGroupProjection,
  SidebarTarget,
} from '@macro-inc/extension-sdk';

export interface RegisteredSidebarGroup {
  readonly key: string;
  readonly packageId: string;
  readonly target: SidebarTarget;
  readonly supportsBulkActions: boolean;
  readonly resolve: (
    items: readonly ObjectRef[]
  ) => SidebarGroupProjection | Promise<SidebarGroupProjection>;
}

export interface SidebarGroupRegistry {
  register(entry: RegisteredSidebarGroup): () => void;
  providersFor(target: SidebarTarget): readonly RegisteredSidebarGroup[];
  resolveFor(
    target: SidebarTarget,
    items: readonly ObjectRef[]
  ): Promise<{
    groups: SidebarGroupProjection['groups'];
    bulkActions: NonNullable<SidebarGroupProjection['bulkActions']>;
  }>;
  count(): number;
  purge(packageId: string): number;
}

export function createSidebarGroupRegistry(): SidebarGroupRegistry {
  const entries = new Map<string, RegisteredSidebarGroup>();

  return {
    register(entry) {
      if (entries.has(entry.key)) {
        throw new Error(`Duplicate sidebarGroup registration ${entry.key}`);
      }
      entries.set(entry.key, entry);
      let done = false;
      return () => {
        if (done) return;
        done = true;
        entries.delete(entry.key);
      };
    },
    providersFor(target) {
      return [...entries.values()].filter((e) => e.target === target);
    },
    async resolveFor(target, items) {
      const groups: SidebarGroupProjection['groups'][number][] = [];
      const bulkActions: NonNullable<
        SidebarGroupProjection['bulkActions']
      >[number][] = [];
      for (const provider of entries.values()) {
        if (provider.target !== target) continue;
        try {
          const projection = await provider.resolve(items);
          groups.push(...projection.groups);
          if (provider.supportsBulkActions && projection.bulkActions) {
            bulkActions.push(...projection.bulkActions);
          }
        } catch {
          // Provider error is isolated and never crashes sidebar rendering.
        }
      }
      return { groups, bulkActions };
    },
    count: () => entries.size,
    purge(packageId) {
      let removed = 0;
      for (const [key, entry] of [...entries]) {
        if (entry.packageId === packageId) {
          entries.delete(key);
          removed += 1;
        }
      }
      return removed;
    },
  };
}
