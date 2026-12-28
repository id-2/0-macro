import { t } from '@app/lib/i18n';
import { type Accessor, createMemo } from 'solid-js';
import { match } from 'ts-pattern';
import type {
  ActivityContext,
  EntityDisplay,
} from '../context/activity-context';
import { entityTypeLabel } from '../core/entity-type-label';
import type {
  ActivityAction,
  ActivityEntityType,
  PropertyEntityType,
} from '../core/event';
import { propertyEntityReferences } from '../queries/property-value';

/** A side with more references than this names the first and counts the rest. */
const NAMED_REFERENCES = 2;

type NamedKind = { display: PropertyEntityType; entity: ActivityEntityType };

/** The kinds a stored reference can be named by; others keep the generic word. */
function namedKind(type: string): NamedKind | undefined {
  return match(type)
    .returnType<NamedKind | undefined>()
    .with('USER', () => ({ display: 'USER', entity: 'user' }))
    .with('DOCUMENT', 'TASK', () => ({
      display: 'DOCUMENT',
      entity: 'document',
    }))
    .with('PROJECT', () => ({ display: 'PROJECT', entity: 'project' }))
    .with('INITIATIVE', () => ({ display: 'INITIATIVE', entity: 'initiative' }))
    .with('CHAT', () => ({ display: 'CHAT', entity: 'chat' }))
    .with('THREAD', () => ({ display: 'THREAD', entity: 'email-thread' }))
    .with('CHANNEL', () => ({ display: 'CHANNEL', entity: 'channel' }))
    .with('COMPANY', () => ({ display: 'COMPANY', entity: 'crm-company' }))
    .with('CONTACT', () => ({ display: 'CONTACT', entity: 'crm-contact' }))
    .otherwise(() => undefined);
}

/** The references of one side that get a name, and how many are left over. */
function shownReferences(raw: unknown) {
  const references = propertyEntityReferences(raw) ?? [];
  const shown =
    references.length > NAMED_REFERENCES + 1
      ? references.slice(0, NAMED_REFERENCES)
      : references;
  return { shown, rest: references.length - shown.length };
}

/**
 * Names the people and items a property change points at: "Assignees to Sam"
 * instead of "to an item". Names come from the activity context, which
 * checks access; one that is loading or can't be read says its kind. Returns
 * undefined for values that are not references, so callers keep their own
 * label.
 */
export function createPropertyValueLabel(
  context: Pick<ActivityContext, 'entityDisplay'>,
  action: Accessor<ActivityAction>
): (raw: unknown) => string | undefined {
  const displays = createMemo(() => {
    const current = action();
    const byReference = new Map<string, EntityDisplay>();
    if (current.kind !== 'property-changed') return byReference;
    for (const raw of [current.from, current.to]) {
      for (const { id, type } of shownReferences(raw).shown) {
        const kind = namedKind(type);
        const key = `${type}:${id}`;
        if (!kind || byReference.has(key)) continue;
        byReference.set(
          key,
          context.entityDisplay(
            () => id,
            () => kind.display
          )
        );
      }
    }
    return byReference;
  });

  const nameOf = ({ id, type }: { id: string; type: string }) => {
    const kind = namedKind(type);
    if (!kind) return t('activity.valueItem');
    const display = displays().get(`${type}:${id}`);
    const readable =
      display && !display.isLoading() && display.isAvailable?.() !== false;
    return (
      (readable && display.name().trim()) ||
      entityTypeLabel(kind.entity, display?.blockOrFileType())
    );
  };

  return (raw) => {
    const { shown, rest } = shownReferences(raw);
    if (shown.length === 0) return undefined;
    const names = shown.map(nameOf).join(', ');
    return rest > 0 ? t('activity.mergedMore', { names, count: rest }) : names;
  };
}
