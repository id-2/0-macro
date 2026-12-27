import { onCleanup, onMount } from 'solid-js';

/** The standalone site uses a one-shot vector. Keep the initial PNG as
 * the permanent bookmark and on browsers which do not support SVG icons. */
export function utilFaviconEffect() {
  onMount(() => {
    const icon = document.getElementById('favicon');
    if (
      !(icon instanceof HTMLLinkElement) ||
      document.hidden ||
      window.matchMedia?.('(prefers-reduced-motion: reduce)').matches
    )
      return;
    const animated = document.createElement('link');
    animated.rel = 'icon';
    animated.type = 'image/svg+xml';
    animated.href = '/rox-intro.svg';
    icon.after(animated);
    const finish = window.setTimeout(() => animated.remove(), 2150);
    onCleanup(() => {
      window.clearTimeout(finish);
      animated.remove();
    });
  });
}
