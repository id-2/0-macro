import { cn, Badge as UiBadge } from '@ui';
import type { WidgetOf } from '../view';
import { toneBadgeVariant, toneTextClass } from './helpers';

export type BadgeWidgetProps = Omit<WidgetOf<'badge'>, 'type'>;

export function BadgeWidget(props: BadgeWidgetProps) {
  return (
    <span class="inline-flex w-fit" data-testid="dynamic-ui-badge">
      <UiBadge
        size="sm"
        variant={toneBadgeVariant(props.tone)}
        class={cn(
          (props.tone === 'warn' || props.tone === 'bad') &&
            toneTextClass(props.tone)
        )}
      >
        {props.text}
      </UiBadge>
    </span>
  );
}
