import type { JSX } from 'solid-js';

export function RoxMarkIcon(props: {
  style?: JSX.CSSProperties;
  class?: string;
}) {
  return (
    <img
      src="/rox-intro.svg?v=311d42b2e31e"
      alt=""
      class={props.class}
      style={props.style}
      draggable={false}
    />
  );
}
