import { makeEventListener } from '@solid-primitives/event-listener';
import { type Accessor, createSignal, onCleanup } from 'solid-js';

const TICK_MS = 30_000;

/** The time, to the half minute, and right as soon as the tab is looked at. */
export function createClock(): Accessor<Date> {
  const [now, setNow] = createSignal(new Date());
  const tick = () => setNow(new Date());
  const timer = setInterval(tick, TICK_MS);
  onCleanup(() => clearInterval(timer));
  makeEventListener(document, 'visibilitychange', tick);
  return now;
}
