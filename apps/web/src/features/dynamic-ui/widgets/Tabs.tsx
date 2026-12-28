import { t } from '@app/lib/i18n';
import { Card, Tabs as UiTabs } from '@ui';
import { createSignal, For, type JSX, Show } from 'solid-js';
import { useViewState } from '../state';
import type { Widget, WidgetOf } from '../view';

export type TabsWidgetProps = Omit<WidgetOf<'tabs'>, 'type'> & {
  renderChild?: (node: Widget) => JSX.Element;
};

export function TabsWidget(props: TabsWidgetProps) {
  const viewState = useViewState();
  const initialTab = () => props.active ?? props.items[0]?.value ?? '';
  const [localActive, setLocalActive] = createSignal(initialTab());

  const activeValue = () => {
    if (props.bind && viewState) {
      const bound = viewState.getString(props.bind);
      if (bound && props.items.some((item) => item.value === bound)) {
        return bound;
      }
    }
    const current = localActive();
    if (props.items.some((item) => item.value === current)) return current;
    return initialTab();
  };

  const handleChange = (next: string) => {
    setLocalActive(next);
    if (props.bind && viewState) {
      viewState.set(props.bind, next);
    }
  };

  const activePanel = () =>
    props.items.find((item) => item.value === activeValue()) ?? props.items[0];

  return (
    <Card variant="outlined" class="p-3" data-testid="dynamic-ui-tabs">
      <div class="flex min-w-0 flex-col gap-3">
        <Show when={props.title}>
          {(title) => <h3 class="text-ink text-sm font-semibold">{title()}</h3>}
        </Show>
        <UiTabs
          aria-label={props.title ?? t('agentInteractions.tabs')}
          size="sm"
          options={props.items.map((item) => ({
            value: item.value,
            label: item.label,
          }))}
          value={activeValue()}
          onChange={handleChange}
        />
        <Show when={activePanel()}>
          {(panel) => (
            <div class="flex min-w-0 flex-col gap-2" role="tabpanel">
              <For each={panel().children}>
                {(child) => props.renderChild?.(child) ?? null}
              </For>
            </div>
          )}
        </Show>
      </div>
    </Card>
  );
}
