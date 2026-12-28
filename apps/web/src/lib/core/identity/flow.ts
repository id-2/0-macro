import { isMaterial } from './finish';
import { contour, effectCount, type Glyph, glyph } from './geometry';

export const glyphs = (Object.keys(glyph) as Glyph[]).sort(
  (a, b) => glyph[a] - glyph[b]
);
export type Step = { symbol: number; fx: number; hold: number; move: number };

function validStep(value: unknown): value is Step {
  return (
    !!value &&
    typeof value === 'object' &&
    'symbol' in value &&
    typeof value.symbol === 'number' &&
    Number.isInteger(value.symbol) &&
    value.symbol >= 0 &&
    value.symbol < glyphs.length &&
    'fx' in value &&
    typeof value.fx === 'number' &&
    Number.isInteger(value.fx) &&
    value.fx >= 0 &&
    value.fx < effectCount &&
    'hold' in value &&
    typeof value.hold === 'number' &&
    value.hold >= 0 &&
    value.hold <= 30 &&
    'move' in value &&
    typeof value.move === 'number' &&
    value.move >= 0.1 &&
    value.move <= 10
  );
}

// Only numeric motion data can reach the player. Never import SVG or styles.
export function readFlow(input: string) {
  if (input.length > 150000) return;
  let value: unknown;
  try {
    value = JSON.parse(input);
  } catch {
    return;
  }
  if (
    !value ||
    typeof value !== 'object' ||
    !('format' in value) ||
    value.format !== 'rox-one' ||
    !('version' in value) ||
    value.version !== 4 ||
    !('steps' in value)
  )
    return;
  const list = value.steps;
  if (
    !Array.isArray(list) ||
    !list.length ||
    list.length > 40 ||
    !list.every(validStep)
  )
    return;
  const steps = list.map(({ symbol, fx, hold, move }) => ({
    symbol,
    fx,
    hold,
    move,
  }));
  const saved = 'material' in value ? value.material : undefined;
  const finish = saved === 'titanium' ? 'clear' : saved;
  const material = isMaterial(finish) ? finish : undefined;
  const reflections =
    'reflections' in value && typeof value.reflections === 'boolean'
      ? value.reflections
      : undefined;
  return { format: 'rox-one', version: 4, steps, material, reflections };
}
export type Flow = NonNullable<ReturnType<typeof readFlow>>;
export const durationOf = (steps: Step[]) =>
  steps.reduce((n, s) => n + (s.hold + s.move) * 1000, 0);
// The editor and the player must agree on the direction of the last
// transition, even for a one-step loop or an effect with an intermediate pose.
export function transitionFrame(steps: Step[], index: number, phase: number) {
  const step = steps[index];
  const next = steps[(index + 1) % steps.length];
  return contour(
    glyphs[step.symbol],
    glyphs[next.symbol],
    Math.min(1, Math.max(0, phase)),
    step.fx + 1
  );
}

export function flowFrame(steps: Step[], ms: number) {
  let time = Math.max(ms, 0) % durationOf(steps);
  for (const [index, step] of steps.entries()) {
    const span = 1000 * (step.hold + step.move);
    if (time < span) {
      const delay = step.hold * 1000 - time;
      const path = transitionFrame(steps, index, -delay / (step.move * 1000));
      return { path, delay };
    }
    time -= span;
  }
  return { path: contour('r', 'r', 0, 21), delay: 0 };
}

type Pose = readonly [Glyph, number, number, number];

// Each pose owns the transition to the next one, including the seam.
// The atlas uses one-based effects and ms. Saved projects use indices and s.
function sequence(...poses: Pose[]): Step[] {
  return poses.map(([name, effect, hold, move]) => ({
    symbol: glyph[name],
    fx: effect - 1,
    hold: hold / 1000,
    move: move / 1000,
  }));
}

export const presets = {
  Play: sequence(
    ['r', 21, 280, 390],
    ['o', 60, 170, 290],
    ['squircle', 62, 65, 220],
    ['square', 59, 170, 330],
    ['x', 57, 170, 325],
    ['arrow', 57, 190, 260],
    ['up', 57, 165, 310],
    ['right', 65, 210, 335],
    ['play', 60, 230, 300],
    ['triangle', 21, 115, 375]
  ),
  Compass: sequence(
    ['arrow', 57, 170, 235],
    ['up', 58, 180, 265],
    ['right', 57, 170, 250],
    ['southeast', 66, 140, 290],
    ['down', 57, 155, 240],
    ['southwest', 58, 140, 235],
    ['left', 57, 170, 290],
    ['northeast', 66, 175, 345]
  ),
  Bubble: sequence(
    ['o', 60, 250, 370],
    ['squircle', 62, 80, 275],
    ['square', 71, 170, 340],
    ['diamond', 64, 130, 365],
    ['eye', 63, 165, 340],
    ['oval', 60, 120, 370]
  ),
  Sprint: sequence(
    ['play', 60, 140, 240],
    ['triangle', 21, 75, 285],
    ['r', 21, 155, 290],
    ['o', 22, 120, 255],
    ['x', 58, 90, 225],
    ['plus', 69, 80, 250],
    ['right', 65, 150, 285]
  ),
  Ripple: sequence(
    ['r', 68, 230, 425],
    ['o', 72, 165, 380],
    ['eye', 70, 160, 380],
    ['square', 67, 140, 420],
    ['plus', 61, 170, 365],
    ['x', 23, 185, 400]
  ),
  Classic: sequence(
    ['r', 21, 680, 1120],
    ['o', 22, 480, 1040],
    ['x', 23, 580, 1180]
  ),
};

export function isPreset(key: string): key is keyof typeof presets {
  return Object.hasOwn(presets, key);
}
export const presetNames = Object.keys(presets).filter(isPreset);
