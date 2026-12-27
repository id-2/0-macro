import type { JSX } from 'solid-js';

export const ROX_PATH =
  'M2.87 21.13V2.87H16.06a5.07 5.07 0 0 1 0 10.14H2.87M12.78 13.01 21.13 21.13';

export function RoxMarkIcon(props: {
  style?: JSX.CSSProperties;
  class?: string;
}) {
  return (
    <svg
      xmlns="http://www.w3.org/2000/svg"
      viewBox="0 0 24 24"
      class={props.class}
      style={props.style}
      aria-hidden="true"
      fill="none"
      stroke="currentColor"
      stroke-width="3.74"
      stroke-linecap="round"
      stroke-linejoin="round"
    >
      <path d={ROX_PATH} />
    </svg>
  );
}
