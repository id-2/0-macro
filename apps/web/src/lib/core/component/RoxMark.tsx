import {
  createEffect,
  createUniqueId,
  type JSX,
  onCleanup,
  Show,
} from 'solid-js';
import { finishes, type Material } from '../identity/finish';
import { presets, transitionFrame } from '../identity/flow';
import { loadingFlow, markMaterial, reflections } from '../identity/material';
import { inkFor, type MarkState, pen, still } from '../identity/motion';
import { animateMark } from '../identity/player';
import { MarkSurface } from './MarkSurface';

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
  material?: Material;
  monochrome?: boolean;
  /** Actual fraction transferred. Omit when the total is unknown. */
  progress?: number;
  /** Optional manual pose for the loading sequence editor. */
  scrub?: { index: number; phase: number };
  label?: string;
};

/** Decorative unless labelled. The artwork has no baked-in transparent margin. */
export function RoxMark(props: MarkProps) {
  const id = createUniqueId();
  const material = () => props.material ?? markMaterial();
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
      const scrub = props.scrub;
      if (scrub && state() === 'loading') {
        const steps = loadingFlow()?.steps ?? presets.Play;
        const index = Math.max(0, Math.min(steps.length - 1, scrub.index));
        path.setAttribute('d', transitionFrame(steps, index, scrub.phase));
        return;
      }
      const stop = animateMark(
        path,
        state(),
        state() === 'loading' ? loadingFlow() : undefined
      );
      if (stop) onCleanup(stop);
    });
  }
  return (
    <Show
      when={
        material() !== 'clear' ||
        (sculpted() && reflections()) ||
        props.monochrome ||
        state() !== 'idle' ||
        fraction() !== undefined
      }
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
        data-rox-material={material()}
        fill="none"
        stroke={
          props.monochrome
            ? 'currentColor'
            : state() === 'error'
              ? inkFor('error')
              : finishes[material()].ink
        }
        stroke-linecap="round"
        stroke-linejoin="round"
      >
        <Show when={!props.monochrome}>
          <MarkSurface id={id} material={material()} small={!sculpted()} />
          <Show when={sculpted()}>
            <use href={`#${id}-form`} y="1.65" stroke="#203F5A" opacity=".36" />
            <use href={`#${id}-form`} y="-.74" stroke="white" />
          </Show>
        </Show>
        <g
          stroke={
            sculpted() && state() !== 'error' ? `url(#${id}-metal)` : 'inherit'
          }
        >
          <path
            ref={connect}
            id={`${id}-form`}
            d={still(state())}
            stroke-width={pen}
          />
        </g>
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
