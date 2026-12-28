import { contour, pen } from '../identity/geometry';
import { RoxMark } from './RoxMark';

/** The moving tile leads a readable wordmark, including mid-transition. */
export default function RoxLogo(props: { class?: string }) {
  return (
    <svg
      viewBox="0 0 333 100"
      xmlns="http://www.w3.org/2000/svg"
      class={props.class}
      role="img"
      aria-label="Rox"
      fill="none"
    >
      <RoxMark size={100} />
      <g
        stroke="currentColor"
        stroke-width={pen}
        stroke-linecap="round"
        stroke-linejoin="round"
      >
        <path transform="translate(94 -6) scale(1.12)" d={contour('r', 'r', 0, 21)} />
        <path transform="translate(169 -6) scale(1.12)" d={contour('o', 'o', 0, 21)} />
        <path transform="translate(244 -6) scale(1.12)" d={contour('x', 'x', 0, 21)} />
      </g>
    </svg>
  );
}
