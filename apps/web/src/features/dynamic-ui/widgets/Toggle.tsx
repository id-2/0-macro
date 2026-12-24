import { ToggleSwitch } from '@ui';
import { useViewState } from '../state';
import type { WidgetOf } from '../view';

export type ToggleWidgetProps = Omit<WidgetOf<'toggle'>, 'type'>;

export function ToggleWidget(props: ToggleWidgetProps) {
  const viewState = useViewState();
  const checked = () => viewState?.getBoolean(props.bind) ?? false;

  return (
    <div class="flex items-center py-0.5" data-testid="dynamic-ui-toggle">
      <ToggleSwitch
        size="sm"
        checked={checked()}
        label={props.label}
        labelClass="text-ink text-xs font-medium"
        onChange={(next) => viewState?.set(props.bind, next)}
      />
    </div>
  );
}
