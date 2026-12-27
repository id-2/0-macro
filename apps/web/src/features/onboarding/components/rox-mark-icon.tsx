import { RoxMark } from '@core/component/RoxMark';
import type { JSX } from 'solid-js';

export function RoxMarkIcon(props: {
  style?: JSX.CSSProperties;
  class?: string;
}) {
  return (
    <RoxMark cover state="intro" class={props.class} style={props.style} />
  );
}

/** The Rox mark on its raised tile, heading sign-in and invite cards. */
export function RoxMarkTile() {
  return (
    <div
      aria-hidden="true"
      class="flex size-16 items-center justify-center overflow-hidden rounded-[18px] text-ink"
      style={{
        background:
          'var(--onboarding-intro-background, linear-gradient(145deg, #171717, #090909 65%))',
        'box-shadow':
          'var(--onboarding-intro-shadow, inset .5px .5px 1px #ffffff1c, inset -.5px -.5px 1px #0008, 0 1px 1px #131313, 0 4px 10px #0005)',
      }}
    >
      <RoxMarkIcon class="size-full" />
    </div>
  );
}
