import { vi } from 'vitest';

/**
 * Say, as browsers do, that an element without an animation has none. jsdom
 * answers with an empty name, and a closing dialog then waits for its end.
 * `vi.unstubAllGlobals()` takes it back.
 */
export function stubNoAnimations() {
  const computed = getComputedStyle;
  vi.stubGlobal(
    'getComputedStyle',
    (...args: Parameters<typeof getComputedStyle>) => {
      const style = computed(...args);
      if (!style.animationName)
        Object.defineProperty(style, 'animationName', {
          value: 'none',
          configurable: true,
        });
      return style;
    }
  );
}
