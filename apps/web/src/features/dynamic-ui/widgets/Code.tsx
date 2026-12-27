import { Badge, Card, CopyButton } from '@ui';
import { Show } from 'solid-js';
import type { WidgetOf } from '../view';

export type CodeProps = Omit<WidgetOf<'code'>, 'type'>;

export function Code(props: CodeProps) {
  return (
    <Card
      variant="outlined"
      class="overflow-hidden"
      data-testid="dynamic-ui-code"
    >
      <div class="flex items-center justify-between gap-2 border-b border-edge-muted bg-control px-3 py-1.5">
        <div class="flex min-w-0 items-center gap-2">
          <Show when={props.title}>
            {(title) => (
              <span class="text-ink truncate text-xs font-medium">
                {title()}
              </span>
            )}
          </Show>
          <Show when={props.language}>
            {(lang) => (
              <Badge size="xs" variant="outline">
                {lang()}
              </Badge>
            )}
          </Show>
        </div>
        <CopyButton
          size="xs"
          onClick={async () => {
            if (!navigator.clipboard) return false;
            await navigator.clipboard.writeText(props.code);
          }}
        />
      </div>
      <pre class="overflow-x-auto bg-surface p-3 font-mono text-xs leading-5 text-ink">
        <code>{props.code}</code>
      </pre>
    </Card>
  );
}
