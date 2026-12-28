import type { PropertyDefinitionDomain } from '@property/types';
import { Show } from 'solid-js';
import { capitalize } from '../core/capitalize';
import { describeAction } from '../core/describe-action';
import type { ActivityAction } from '../core/event';
import { PropertyChangeText } from './property-change';

/**
 * The verb half of an activity row: property changes render their resolved
 * transition ("changed Status from … to …"), everything else the plain verb
 * phrase with the run `count` folded in ("made 5 edits").
 */
export function ActionPhrase(props: {
  action: ActivityAction;
  count?: number;
  propertyDefinition?: PropertyDefinitionDomain;
  capitalize?: boolean;
  viewer?: boolean;
  propertyValueLabel?: (raw: unknown) => string | undefined;
  propertyValuesBelow?: boolean;
}) {
  return (
    <Show
      when={props.action.kind === 'property-changed' ? props.action : undefined}
      fallback={
        props.capitalize
          ? capitalize(describeAction(props.action, props.count, props.viewer))
          : describeAction(props.action, props.count, props.viewer)
      }
    >
      {(change) => (
        <PropertyChangeText
          action={change()}
          definition={props.propertyDefinition}
          capitalize={props.capitalize}
          viewer={props.viewer}
          valueLabel={props.propertyValueLabel}
          valuesBelow={props.propertyValuesBelow}
        />
      )}
    </Show>
  );
}
