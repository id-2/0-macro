import type { JSX } from 'solid-js';
import Wordmark from '../assets/logos/macro-wordmark.svg';

export default function FooterWordmark(props: {
  class?: string;
  style?: JSX.CSSProperties;
}) {
  return (
    <Wordmark
      width="800"
      height="auto"
      class={props.class}
      style={{ margin: '0 auto', color: 'var(--color-accent)', ...props.style }}
    />
  );
}
