import { Card } from '@ui';
import { For, Show } from 'solid-js';
import type { WidgetOf } from '../view';

export type TableProps = Omit<WidgetOf<'table'>, 'type'>;

export function Table(props: TableProps) {
  return (
    <Card
      variant="outlined"
      class="overflow-hidden"
      data-testid="dynamic-ui-table"
    >
      <Show when={props.title}>
        {(title) => (
          <Card.Header class="border-b border-edge-muted py-2">
            <h3 class="text-ink text-sm font-semibold">{title()}</h3>
          </Card.Header>
        )}
      </Show>
      <div class="w-full overflow-x-auto">
        <table class="w-full border-collapse text-left text-xs">
          <thead class="bg-control text-ink-muted">
            <tr>
              <For each={props.columns}>
                {(column) => (
                  <th
                    scope="col"
                    class="border-b border-edge-muted px-3 py-2 font-medium whitespace-nowrap"
                  >
                    {column}
                  </th>
                )}
              </For>
            </tr>
          </thead>
          <tbody>
            <For each={props.rows}>
              {(row) => (
                <tr class="border-b border-edge-muted last:border-b-0">
                  <For each={row}>
                    {(cell) => (
                      <td class="text-ink px-3 py-2 align-top">{cell}</td>
                    )}
                  </For>
                </tr>
              )}
            </For>
          </tbody>
        </table>
      </div>
      <Show when={props.caption}>
        {(caption) => (
          <Card.Footer class="py-1.5">
            <span class="text-ink-extra-muted text-xs">{caption()}</span>
          </Card.Footer>
        )}
      </Show>
    </Card>
  );
}
