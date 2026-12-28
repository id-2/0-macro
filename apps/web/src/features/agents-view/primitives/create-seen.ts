import { createSignal, onCleanup } from 'solid-js';

/**
 * Whether an element has ever been on screen. A list row waits for this before
 * it reads details the list itself does not carry, so rows below the fold cost
 * nothing.
 */
export function createSeen() {
  const [seen, setSeen] = createSignal(false);
  let observer: IntersectionObserver | undefined;
  const observe = (element: Element) => {
    if (typeof IntersectionObserver === 'undefined') return;
    observer = new IntersectionObserver((entries) => {
      if (!entries.some((entry) => entry.isIntersecting)) return;
      setSeen(true);
      observer?.disconnect();
    });
    observer.observe(element);
  };
  onCleanup(() => observer?.disconnect());
  return { seen, observe };
}
