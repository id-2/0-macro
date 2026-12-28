import { isMaterial } from './finish';
import { contour, type Glyph, glyph } from './geometry';

const glyphs = (Object.keys(glyph) as Glyph[]).sort(
  (a, b) => glyph[a] - glyph[b]
);
type Step = { symbol: number; fx: number; hold: number; move: number };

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
    value.fx < 56 &&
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
  const material =
    'material' in value && isMaterial(value.material)
      ? value.material
      : undefined;
  const reflections =
    'reflections' in value && typeof value.reflections === 'boolean'
      ? value.reflections
      : undefined;
  return { format: 'rox-one', version: 4, steps, material, reflections };
}
export type Flow = NonNullable<ReturnType<typeof readFlow>>;
export const durationOf = (steps: Step[]) =>
  steps.reduce((n, s) => n + (s.hold + s.move) * 1000, 0);
export function flowFrame(steps: Step[], ms: number) {
  let time = Math.max(ms, 0) % durationOf(steps);
  for (const [index, step] of steps.entries()) {
    const span = 1000 * (step.hold + step.move);
    if (time < span) {
      const next = steps[(index + 1) % steps.length];
      const delay = step.hold * 1000 - time;
      const path = contour(
        glyphs[step.symbol],
        glyphs[next.symbol],
        Math.max(0, -delay / (step.move * 1000)),
        step.fx + 1
      );
      return { path, delay };
    }
    time -= span;
  }
  return { path: contour('r', 'r', 0, 21), delay: 0 };
}
