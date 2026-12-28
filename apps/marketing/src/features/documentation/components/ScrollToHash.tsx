import { useLocation } from '@solidjs/router';
import { createEffect, onCleanup } from 'solid-js';

/**
 * Opens a page at the heading its link names. The browser looks for it before
 * the guide has loaded, and the page scrolls in its own container. Render this
 * beside the guide, inside the same Suspense, so it runs once the heading
 * exists.
 */
export function ScrollToHash() {
  const location = useLocation();
  createEffect(() => {
    location.pathname;
    const hash = location.hash.slice(1);
    if (!hash) return;
    // A new page first returns to the top, one frame after it opens.
    let frame = requestAnimationFrame(() => {
      frame = requestAnimationFrame(() => {
        let id = hash;
        try {
          id = decodeURIComponent(hash);
        } catch {
          // A malformed fragment is looked up as written.
        }
        document.getElementById(id)?.scrollIntoView();
      });
    });
    onCleanup(() => cancelAnimationFrame(frame));
  });
  return null;
}
