import {
  createEffect,
  createUniqueId,
  type JSX,
  onCleanup,
  Show,
} from 'solid-js';
import { inkFor, type MarkState, pen, still, tile } from '../identity/motion';
import { animateMark } from '../identity/player';

const assetBase = import.meta.env.BASE_URL.endsWith('/')
  ? import.meta.env.BASE_URL
  : `${import.meta.env.BASE_URL}/`;
export const ROX_MARK_SRC = `${assetBase}rox-mark.png`;

type MarkProps = {
  class?: string;
  style?: JSX.CSSProperties;
  size?: number;
  fetchpriority?: 'high' | 'low' | 'auto';
  cover?: boolean;
  fit?: 'contain' | 'cover';
  state?: MarkState;
  monochrome?: boolean;
  /** Actual fraction transferred. Omit when the total is unknown. */
  progress?: number;
  label?: string;
};

/** Decorative unless labelled. The artwork has no baked-in transparent margin. */
export function RoxMark(props: MarkProps) {
  const id = createUniqueId();
  const sculpted = () => !props.monochrome && (props.size ?? 48) >= 32;
  const classes = () =>
    props.cover || props.fit === 'cover'
      ? `rox-mark-cover ${props.class ?? ''}`.trim()
      : props.class;
  const fraction = () =>
    Number.isFinite(props.progress)
      ? Math.min(1, Math.max(0, props.progress ?? 0))
      : undefined;
  const state = () => props.state ?? 'idle';
  function connect(path: SVGPathElement) {
    createEffect(() => {
      const stop = animateMark(path, state());
      if (stop) onCleanup(stop);
    });
  }
  return (
    <Show
      when={props.monochrome || state() !== 'idle' || fraction() !== undefined}
      fallback={
        <img
          src={ROX_MARK_SRC}
          alt={props.label ?? ''}
          width={props.size ?? 1024}
          height={props.size ?? 1024}
          fetchpriority={props.fetchpriority}
          class={classes()}
          style={{ 'object-fit': 'contain', ...props.style }}
        />
      }
    >
      <svg
        xmlns="http://www.w3.org/2000/svg"
        class={classes()}
        style={props.style}
        width={props.size}
        height={props.size}
        viewBox={
          props.monochrome && fraction() === undefined
            ? '12 12 76 76'
            : '0 0 100 100'
        }
        aria-hidden={props.label ? undefined : true}
        role={props.label ? 'img' : undefined}
        aria-label={props.label}
        data-rox-state={state()}
        fill="none"
        stroke={props.monochrome ? 'currentColor' : inkFor(state())}
        stroke-linecap="round"
        stroke-linejoin="round"
      >
        <Show when={!props.monochrome}>
          <Show when={sculpted()}>
            <defs>
              <linearGradient id={`${id}-ice`} x1="0" y1="0" x2="0" y2="1">
                <stop stop-color="#FFFFFF" />
                <stop offset=".45" stop-color="#EEF7FF" />
                <stop offset=".89" stop-color="#D2E9FA" />
                <stop offset="1" stop-color="#BEDBF0" />
              </linearGradient>
              <linearGradient
                id={`${id}-titanium`}
                gradientUnits="userSpaceOnUse"
                x1="29"
                y1="16"
                x2="63"
                y2="85"
              >
                <stop stop-color="#425D76" />
                <stop offset=".21" stop-color="#849EB3" />
                <stop offset=".32" stop-color="#506C82" />
                <stop offset=".51" stop-color="#324F68" />
                <stop offset=".7" stop-color="#6D889F" />
                <stop offset=".81" stop-color="#89A2B5" />
                <stop offset="1" stop-color="#435E76" />
              </linearGradient>
            </defs>
          </Show>
          <rect
            x=".36"
            y=".36"
            width="99.28"
            height="99.28"
            rx="21.14"
            fill={sculpted() ? `url(#${id}-ice)` : tile}
            stroke="#A1BFD5"
            stroke-width=".72"
          />
        </Show>
        <path
          ref={connect}
          d={still(state())}
          stroke-width={pen}
          stroke={
            sculpted() && state() !== 'error'
              ? `url(#${id}-titanium)`
              : 'inherit'
          }
        />
        <Show when={fraction() !== undefined}>
          <circle cx="50" cy="50" r="42" opacity=".2" stroke-width="6" />
          <circle
            cx="50"
            cy="50"
            r="42"
            transform="rotate(-90 50 50)"
            stroke-width="6"
            pathLength="1"
            stroke-dasharray={`${fraction()} 1`}
            opacity={fraction() ? 1 : 0}
          />
        </Show>
      </svg>
    </Show>
  );
}
