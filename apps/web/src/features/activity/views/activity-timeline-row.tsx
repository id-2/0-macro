import { t } from '@app/lib/i18n';
import { Show } from 'solid-js';
import {
  ActivityRowDetail,
  ActivityTimelineRow as ActivityTimelineRowView,
} from '../components/activity-timeline-row';
import { PropertyChangeValues } from '../components/property-change';
import {
  type OpenEntityTarget,
  useActivityContext,
} from '../context/activity-context';
import { entryAction, entryHead, type FeedEntry } from '../core/collapse-runs';
import {
  entityTypeLabel,
  entityTypeObjectLabel,
} from '../core/entity-type-label';
import type { RailEnds } from '../core/feed-rows';
import { isViewer } from '../primitives/actor-name';
import { createEntityOpener } from '../primitives/entity-opener';
import { createPropertyValueLabel } from '../primitives/property-value-label';

/**
 * Feed and tool row: presentational chrome plus the entity mention. Pass
 * `onOpen` to make the row click-to-open; leave it out for inert rows.
 * `valuesBelow` lists a changed property and its values under the line, for
 * a line too narrow to hold them and the record.
 */
export function ActivityTimelineRow(props: {
  entry: FeedEntry;
  actorName?: string;
  showActor?: boolean;
  rail?: RailEnds;
  valuesBelow?: boolean;
  onOpen?: (target: OpenEntityTarget) => void;
}) {
  const context = useActivityContext();
  const head = () => entryHead(props.entry);
  const opener = createEntityOpener(
    context,
    () => head().entityId,
    () => head().entityType,
    props.onOpen
  );
  const definition = context.propertyDefinition(() => {
    const action = entryAction(props.entry);
    return action.kind === 'property-changed' ? action.property : undefined;
  });

  const block = () => opener()?.display.blockOrFileType();
  const typeLabel = () => entityTypeLabel(head().entityType, block());
  const openable = () =>
    opener()?.handlers !== undefined &&
    (Boolean(block()) || Boolean(opener()?.display.nativeProjectId?.()));
  const openLabel = () =>
    openable()
      ? t('activity.openItem', {
          name: `${typeLabel()} ${opener()?.display.name() ?? ''}`,
        })
      : undefined;

  const valueLabel = createPropertyValueLabel(context, () =>
    entryAction(props.entry)
  );
  const valuesBelow = () => {
    const action = entryAction(props.entry);
    return props.valuesBelow && action.kind === 'property-changed'
      ? action
      : undefined;
  };

  return (
    <>
      <ActivityTimelineRowView
        entry={props.entry}
        actorName={props.actorName}
        viewer={isViewer(context, head().actorId)}
        showActor={props.showActor}
        rail={props.rail}
        display={opener()?.display}
        rowProps={openable() ? opener()?.handlers : undefined}
        openLabel={openLabel()}
        typeLabel={typeLabel()}
        typeObjectLabel={entityTypeObjectLabel(head().entityType, block())}
        unnamed={opener() === undefined}
        propertyDefinition={definition()}
        propertyValueLabel={valueLabel}
        propertyValuesBelow={valuesBelow() !== undefined}
      />
      <Show when={valuesBelow()}>
        {(change) => (
          <ActivityRowDetail
            railBelow={props.rail?.below ?? false}
            contentProps={openable() ? opener()?.handlers : undefined}
          >
            <PropertyChangeValues
              action={change()}
              definition={definition()}
              valueLabel={valueLabel}
              named={opener() !== undefined}
            />
          </ActivityRowDetail>
        )}
      </Show>
    </>
  );
}
