import type { JSX } from 'solid-js';

export default function FooterWordmark(props: {
  class?: string;
  style?: JSX.CSSProperties;
}) {
  return (
    <svg
      viewBox="0 0 80 24"
      xmlns="http://www.w3.org/2000/svg"
      width="800"
      class={props.class}
      style={{ margin: '0 auto', color: 'var(--color-accent)', ...props.style }}
      role="img"
      aria-label="Rox"
      fill="none"
      stroke="currentColor"
      stroke-width="3.74"
      stroke-linecap="round"
      stroke-linejoin="round"
    >
      <path d="M2.87 21.13V2.87H16.06a5.07 5.07 0 0 1 0 10.14H2.87M12.78 13.01 21.13 21.13" />
      <circle cx="40" cy="12" r="9.13" />
      <path d="M58.87 2.87 77.13 21.13M77.13 2.87 58.87 21.13" />
    </svg>
  );
}
