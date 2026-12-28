import { t } from '@app/lib/i18n';
import { Select as UiSelect } from '@ui';
import { Show } from 'solid-js';
import { useViewState } from '../state';
import type { ControlOption, WidgetOf } from '../view';

export type SelectWidgetProps = Omit<WidgetOf<'select'>, 'type'>;

export function SelectWidget(props: SelectWidgetProps) {
  const viewState = useViewState();
  const selected = () => {
    const current = viewState?.getString(props.bind);
    return current
      ? props.options.find((option) => option.value === current)
      : undefined;
  };

  return (
    <div class="flex min-w-0 flex-col gap-1" data-testid="dynamic-ui-select">
      <Show when={props.label}>
        {(label) => (
          <span class="text-ink-muted text-xs font-medium">{label()}</span>
        )}
      </Show>
      <UiSelect<ControlOption>
        options={props.options}
        optionValue="value"
        optionTextValue="label"
        value={selected() ?? null}
        placeholder={props.placeholder ?? t('agentInteractions.selectOption')}
        aria-label={props.label ?? props.bind}
        onChange={(option) => {
          if (option) viewState?.set(props.bind, option.value);
        }}
        itemComponent={(itemProps) => (
          <UiSelect.Item item={itemProps.item}>
            <UiSelect.ItemLabel>
              {itemProps.item.rawValue.label}
            </UiSelect.ItemLabel>
            <UiSelect.ItemIndicator />
          </UiSelect.Item>
        )}
      >
        <UiSelect.Trigger class="h-8 text-xs">
          <UiSelect.Value<ControlOption>>
            {(state) => state.selectedOption().label}
          </UiSelect.Value>
          <UiSelect.Icon />
        </UiSelect.Trigger>
        <UiSelect.Content portalScope="local">
          <UiSelect.Listbox />
        </UiSelect.Content>
      </UiSelect>
    </div>
  );
}
