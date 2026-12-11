import type { Disposer } from '../core/disposal-scope';
import type { HostEventMap, HostEventTopic } from '../core/types';

type Listener<T extends HostEventTopic> = (event: HostEventMap[T]) => void;

/**
 * The host's single fan-out for in-tab events. A source is subscribed only
 * while at least one listener exists for its topic, so a disabled package
 * keeps no subscription alive.
 */
export type HostEventBus = {
  on<T extends HostEventTopic>(topic: T, listener: Listener<T>): Disposer;
  emit<T extends HostEventTopic>(topic: T, event: HostEventMap[T]): void;
  listenerCount(topic?: HostEventTopic): number;
};

/** Starts a source for a topic; returns its stop function. */
export type TopicSource = Partial<{
  [T in HostEventTopic]: (emit: (event: HostEventMap[T]) => void) => Disposer;
}>;

export function createHostEventBus(sources: TopicSource = {}): HostEventBus {
  const listeners = new Map<HostEventTopic, Set<Listener<HostEventTopic>>>();
  const stops = new Map<HostEventTopic, Disposer>();

  const emit = <T extends HostEventTopic>(topic: T, event: HostEventMap[T]) => {
    const set = listeners.get(topic);
    if (!set) return;
    // Copy: a listener may dispose itself or another during delivery.
    for (const listener of [...set]) {
      if (set.has(listener)) (listener as Listener<T>)(event);
    }
  };

  const startSource = (topic: HostEventTopic) => {
    const start = sources[topic] as
      | ((emit: (event: HostEventMap[HostEventTopic]) => void) => Disposer)
      | undefined;
    if (!start || stops.has(topic)) return;
    stops.set(
      topic,
      start((event) => emit(topic, event))
    );
  };

  const stopSource = (topic: HostEventTopic) => {
    const stop = stops.get(topic);
    if (!stop) return;
    stops.delete(topic);
    stop();
  };

  return {
    on(topic, listener) {
      let set = listeners.get(topic);
      if (!set) {
        set = new Set();
        listeners.set(topic, set);
      }
      const entry = listener as Listener<HostEventTopic>;
      set.add(entry);
      startSource(topic);
      return () => {
        const current = listeners.get(topic);
        if (!current?.delete(entry)) return;
        if (current.size === 0) {
          listeners.delete(topic);
          stopSource(topic);
        }
      };
    },
    emit,
    listenerCount(topic) {
      if (topic) return listeners.get(topic)?.size ?? 0;
      let total = 0;
      for (const set of listeners.values()) total += set.size;
      return total;
    },
  };
}
