import { Input as UiInput } from '@ui';
import { createUniqueId, Show } from 'solid-js';
import { useViewState } from '../state';
import type { WidgetOf } from '../view';

export type InputWidgetProps = Omit<WidgetOf<'input'>, 'type'>;

export function InputWidget(props: InputWidgetProps) {
  const viewState = useViewState();
  const id = createUniqueId();
  const value = () => viewState?.getString(props.bind) ?? '';

  return (
    <div class="flex min-w-0 flex-col gap-1" data-testid="dynamic-ui-input">
      <Show when={props.label}>
        {(label) => (
          <label for={id} class="text-ink-muted text-xs font-medium">
            {label()}
          </label>
        )}
      </Show>
      <UiInput
        id={id}
        size="sm"
        value={value()}
        placeholder={props.placeholder}
        aria-label={props.label ?? props.bind}
        onInput={(event) =>
          viewState?.set(props.bind, event.currentTarget.value)
        }
      />
    </div>
  );
}
