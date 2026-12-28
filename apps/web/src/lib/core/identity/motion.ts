import { flowFrame, presets } from './flow';
import { contour, type Glyph } from './geometry';
export type MarkState =
  | 'idle'
  | 'intro'
  | 'loading'
  | 'sync'
  | 'thinking'
  | 'upload'
  | 'download'
  | 'success'
  | 'error';
export const ink = '#4F91BC';
export const errorInk = '#A33957';
export function inkFor(state: MarkState) {
  return state === 'error' ? errorInk : ink;
}
export const tile = '#FFFFFF';
export { pen } from './geometry';
export const initial = contour('r', 'r', 0, 21);
const check = 'M25.1 51 42 68 74.9 34';
type Beat = readonly [
  from: Glyph,
  to: Glyph,
  effect: number,
  hold: number,
  move: number,
];
// Durations in ms. The same three beats drive the app, tab, websites and Dock.
export const letterHoldMs = 620;
export const letterMoveMs = 580;
const signature: Beat[] = [
  ['r', 'o', 21, letterHoldMs, letterMoveMs],
  ['o', 'x', 22, letterHoldMs, letterMoveMs],
  ['x', 'r', 23, letterHoldMs, letterMoveMs],
];
const thinking: Beat[] = [
  ['play', 'triangle', 21, 200, 740],
  ['triangle', 'r', 21, 160, 640],
  ['r', 'oval', 21, 250, 780],
  ['oval', 'play', 21, 160, 800],
];
export const transferMs = 1100;
const duration = (track: Beat[]) =>
  track.reduce((sum, step) => sum + step[3] + step[4], 0);
export const signatureMs = duration(signature);
export const introMs = signatureMs;
export const thinkingMs = duration(thinking);

export function still(state: MarkState) {
  switch (state) {
    case 'upload':
      return 'M50 75V25M27 48 50 25 73 48';
    case 'download':
      return 'M50 25V75M27 52 50 75 73 52';
    case 'success':
      return check;
    case 'error':
      // Keep a clear gap above the dot at tab and menu-bar sizes. An X
      // would be identical to the launch pose in a monochrome template.
      return 'M50 25.1V54M50 74V74.9';
    case 'sync':
      return contour('o', 'o', 0, 27);
    case 'thinking':
      return contour('play', 'play', 0, 30);
    default:
      return initial;
  }
}
function beatAt(track: Beat[], elapsed: number) {
  let t = elapsed % duration(track);
  for (const beat of track) {
    const [, , , hold, move] = beat;
    if (t < hold + move) return { beat, t };
    t -= hold + move;
  }
}
/** Wall time until the first moving contour, including the hold across the loop seam. */
export function holdMs(state: MarkState, ms: number): number {
  if (state === 'loading' || state === 'sync') {
    const loop = state === 'loading' ? presets.Play : presets.Bubble;
    return Math.max(0, flowFrame(loop, ms).delay);
  }
  if (state !== 'idle' && state !== 'intro' && state !== 'thinking') return 0;
  const slot = beatAt(state === 'thinking' ? thinking : signature, ms);
  return slot ? Math.max(0, slot.beat[3] - slot.t) : 0;
}
function play(track: Beat[], elapsed: number) {
  const slot = beatAt(track, elapsed);
  if (!slot) return initial;
  const [from, to, effect, hold, move] = slot.beat;
  return contour(from, to, (slot.t - hold) / move, effect);
}
export function frame(state: MarkState, ms: number) {
  if (state === 'intro' || state === 'idle') return play(signature, ms);
  if (state === 'loading') return flowFrame(presets.Play, ms).path;
  if (state === 'sync') return flowFrame(presets.Bubble, ms).path;
  if (state === 'thinking') return play(thinking, ms);
  if (state === 'download' || state === 'upload') {
    const offset =
      (Math.round(4000 * Math.sin((ms * 2 * Math.PI) / transferMs)) / 1000) *
      (state === 'download' ? 1 : -1);
    return state === 'download'
      ? `M50 ${25 + offset}V${75 + offset}M27 ${52 + offset}l23 23 23-23`
      : `M50 ${75 + offset}V${25 + offset}M27 ${48 + offset}l23-23 23 23`;
  }
  return still(state);
}
// Slot IDs stay independent of the user's choice of resting glyph set.
type Section = readonly [Glyph, Glyph, number, number];
export const sections: Record<string, Section> = {
  home: ['r', 'o', 21, 1],
  'for-you': ['o', 'plus', 2, 51],
  notifications: ['o', 'triangle', 3, 45],
  documents: ['square', 'oval', 4, 44],
  kb: ['square', 'o', 5, 49],
  mail: ['square', 'triangle', 6, 46],
  channels: ['plus', 'square', 7, 48],
  tasks: ['plus', 'x', 8, 55],
  calendar: ['square', 'plus', 9, 50],
  passwords: ['o', 'square', 10, 56],
  extensions: ['square', 'plus', 11, 53],
  agents: ['play', 'r', 12, 54],
  skills: ['triangle', 'play', 13, 38],
  companies: ['square', 'r', 14, 31],
  contacts: ['o', 'oval', 15, 52],
  calls: ['play', 'oval', 16, 39],
  reviews: ['x', 'plus', 17, 47],
  activity: ['o', 'r', 18, 40],
  'booking-links': ['square', 'o', 19, 43],
  external: ['arrow', 'square', 20, 41],
  search: ['o', 'arrow', 33, 42],
  settings: ['plus', 'o', 34, 37],
  create: ['plus', 'square', 35, 36],
};
export function sectionFrame(section: Section, phase: number) {
  const [a, b, enter, leave] = section;
  return phase < 0.5
    ? contour(a, b, 2 * phase, enter)
    : contour(b, a, 2 * phase - 1, leave);
}
