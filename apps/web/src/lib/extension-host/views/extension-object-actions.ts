import { fireAndForget } from '@core/util/fireAndForget';
import { objectTypeFromEntity } from '../core/rules';
import type { ObjectRef } from '../core/types';
import type { ExtensionHost } from '../primitives/host';

export type ExtensionActionItem = {
  id: string;
  label: string;
  destructive?: boolean;
  onClick: () => void;
};

/**
 * Host hook for `objectAction` contributions: one `extensions` group for the
 * soup entity menus. Menus build on open, so a disabled package has no row on
 * the next open. A row is never proof of access: the package's handler calls
 * the service, which checks rights.
 */
export function extensionObjectActionGroup(
  host: ExtensionHost | undefined,
  entities: readonly {
    id: string;
    type: string;
    name?: string | null;
    subType?: { type: string } | null;
  }[]
): { id: 'extensions'; items: ExtensionActionItem[] } {
  if (!host) return { id: 'extensions', items: [] };
  const objects: ObjectRef[] = [];
  for (const entity of entities) {
    const type = objectTypeFromEntity(entity);
    if (!type) return { id: 'extensions', items: [] };
    objects.push({ type, id: entity.id, title: entity.name ?? '' });
  }
  const items = host.objectActionsFor(objects).map((row) => ({
    id: `ext:${row.key}`,
    label: host.translate(row.key, row.contribution.titleKey),
    destructive: row.contribution.destructive,
    onClick: () =>
      fireAndForget(host.runObjectAction(row.key, objects), 'extension-host'),
  }));
  return { id: 'extensions', items };
}
