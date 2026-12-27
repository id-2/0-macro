import { t } from '@app/lib/i18n';
import { RoxMark } from '@core/component/RoxMark';
import { Show } from 'solid-js';
import { cn } from '../utils/classname';

export type SpinnerSize = 'sm' | 'md' | 'lg';

export type SpinnerProps = {
  size?: SpinnerSize;
  /** Match the operation while keeping the surrounding text color and size. */
  motion?: 'loading' | 'thinking' | 'sync';
  /** Explicit tracks preserve the familiar ring for check and filter statuses. */
  track?: 'current' | 'border';
  label?: string;
  /** Use when nearby content already describes the loading state. */
  decorative?: boolean;
  /** Disable motion for status markers outside loading content, such as filter tabs. */
  animated?: boolean;
  class?: string;
};

const sizes: Record<SpinnerSize, string> = {
  sm: 'size-4',
  md: 'size-5',
  lg: 'size-8',
};

/**
 * One monochrome motion mark for pending operations. Status rings opt into a track.
 * @do Give standalone loaders a label describing the pending operation.
 * @do Use decorative mode beside a loading message or inside a labelled button.
 * @dont Replace determinate progress with an indeterminate spinner.
 */
export function Spinner(props: SpinnerProps) {
  return (
    <span
      role={props.decorative ? undefined : 'status'}
      aria-hidden={props.decorative ? true : undefined}
      class={cn(
        'inline-flex shrink-0 align-middle',
        sizes[props.size ?? 'md'],
        props.class
      )}
    >
      <Show
        when={props.track || props.animated === false}
        fallback={
          <RoxMark
            monochrome
            state={props.motion ?? 'loading'}
            class="size-full"
          />
        }
      >
        <svg
          viewBox="0 0 24 24"
          fill="none"
          stroke="currentColor"
          stroke-width="2.5"
          aria-hidden="true"
          class={cn(
            'size-full',
            props.animated !== false && 'motion-safe:animate-spin'
          )}
        >
          <circle
            cx="12"
            cy="12"
            r="9"
            class={props.track === 'border' ? 'stroke-ink-muted' : undefined}
            opacity={props.track === 'border' ? undefined : '0.2'}
          />
          <circle
            cx="12"
            cy="12"
            r="9"
            pathLength="100"
            stroke-dasharray="25 75"
            stroke-linecap="round"
          />
        </svg>
      </Show>
      <Show when={!props.decorative}>
        <span class="sr-only">{props.label ?? t('common.loading')}</span>
      </Show>
    </span>
  );
}
