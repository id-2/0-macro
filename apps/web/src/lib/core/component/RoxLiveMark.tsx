import { type RoxStage, roxOverview } from '@core/rox-activity';
import art from '@core/rox-activity/artwork.json';
import { roxStages } from '@core/rox-activity/overview';
import { roxPalettes } from '@core/rox-activity/palettes';
import { roxMarkChoice, roxMarkPreferences } from '@theme/signals/rox-mark';
import {
  createEffect,
  createMemo,
  createUniqueId,
  on,
  onCleanup,
  Show,
} from 'solid-js';
import { finishes } from '../identity/finish';
import { markMaterial } from '../identity/material';
import { MarkSurface } from './MarkSurface';
import { RoxMark } from './RoxMark';
import './rox-live-mark.css';

function handoff(layer: SVGGElement, path: number[][], remove: boolean) {
  const frames = path.map(([percent, x, y, angle, sx, sy, opacity]) => ({
    offset: percent / 100,
    transform: `translate(${x}px,${y}px) rotate(${angle}deg) scale(${sx},${sy})`,
    opacity,
    easing: 'cubic-bezier(.42,0,.3,1)',
  }));
  // Keep a disappearing symbol hidden until its replacement has settled.
  if (frames[0].offset > 0) frames.unshift({ ...frames[0], offset: 0 });
  if (frames[frames.length - 1].offset < 1)
    frames.push({ ...frames[frames.length - 1], offset: 1 });
  layer.style.transformOrigin = '50px 50px';
  const animation = layer.animate(frames, { duration: 420, fill: 'both' });
  animation.onfinish = () => {
    if (remove) layer.remove();
    animation.cancel();
  };
  return () => {
    animation.cancel();
    if (remove) layer.remove();
  };
}

/** Decorative mark. Its owner provides the localized status description.
 * All SVG fragments are fixed local artwork. No event data is parsed as markup.
 */
export function RoxLiveMark(props: {
  size?: number;
  stage?: RoxStage;
  class?: string;
}) {
  const id = createUniqueId();
  const followsMaterial = () => roxMarkChoice().palette === 'material';
  const theme = createMemo(() => roxPalettes[roxMarkPreferences().palette]);
  const stage = createMemo(() => props.stage ?? roxOverview().stage);
  function signalColor(next: RoxStage) {
    if (!followsMaterial()) return theme().colors[roxStages.indexOf(next)];
    if (next === 'error') return '#A33957';
    if (next === 'approval') return '#844278';
    return finishes[markMaterial()].ink;
  }
  let cell!: SVGGElement;
  createEffect(
    on(stage, (next, previous) => {
      const outgoing = cell.firstElementChild;
      const incoming = document.createElementNS(
        'http://www.w3.org/2000/svg',
        'g'
      );
      incoming.innerHTML = art.signals[next];
      incoming.style.color = signalColor(next);
      cell.append(incoming);
      if (
        !(outgoing instanceof SVGGElement) ||
        !previous ||
        !incoming.animate ||
        window.matchMedia?.('(prefers-reduced-motion: reduce)').matches
      ) {
        outgoing?.remove();
        return;
      }
      const effect = outgoingEffect(previous, next);
      const leave = handoff(outgoing, effect[0], true);
      const enter = handoff(incoming, effect[1], false);
      onCleanup(() => {
        leave();
        enter();
      });
    })
  );
  createEffect(() => {
    const color = signalColor(stage());
    const current = cell.lastElementChild;
    if (current instanceof SVGGElement) current.style.color = color;
  });
  return (
    <svg
      viewBox="0 0 256 256"
      aria-hidden="true"
      width={props.size ?? 32}
      height={props.size ?? 32}
      class={`rox-live-mark shrink-0 ${props.class ?? ''}`}
      data-rox-state={stage()}
      data-motion={roxMarkPreferences().motion}
      color={followsMaterial() ? finishes[markMaterial()].ink : theme().ink}
    >
      <Show
        when={followsMaterial()}
        fallback={<rect width="256" height="256" rx="55" fill={theme().bg} />}
      >
        <MarkSurface
          id={id}
          material={markMaterial()}
          size={256}
          still={roxMarkPreferences().motion === 'static'}
        />
      </Show>
      <Show
        when={roxMarkPreferences().motion === 'loop'}
        fallback={<g transform="translate(38 38) scale(.76)" innerHTML={art.r} />}
      >
        <g transform="translate(27 27)">
          <RoxMark size={98} monochrome />
        </g>
      </Show>
      <g transform="translate(142 38) scale(.76)" innerHTML={art.o} />
      <g
        transform="translate(38 142) scale(.76)"
        innerHTML={art.crosses[roxMarkPreferences().x]}
      />
      <g ref={cell} transform="translate(142 142) scale(.76)" />
    </svg>
  );
}

function outgoingEffect(from: RoxStage, to: RoxStage) {
  let index = art.targets[to];
  if (to !== 'cancelled') {
    if (from === 'approval') index = 4;
    if (from === 'paused') index = 7;
    if (from === 'error') index = 8;
  }
  return Object.values(art.bridges)[index - 1];
}
