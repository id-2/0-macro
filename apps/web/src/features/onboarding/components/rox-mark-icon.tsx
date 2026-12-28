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
  return <RoxMarkIcon class="size-16 drop-shadow-[0_5px_10px_rgba(74,125,160,0.12)]" />;
}
