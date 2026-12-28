import { useLocation, useNavigate } from '@solidjs/router';
import { createEffect } from 'solid-js';

/**
 * Guides used to open inside their product page, at `#guide` and
 * `#guide-<heading>`. Old links to those anchors continue in the documentation.
 */
export function forwardGuideHash(guide: () => string | undefined) {
  const location = useLocation();
  const navigate = useNavigate();
  createEffect(() => {
    const target = guide();
    const match = location.hash.match(/^#guide(?:-(.+))?$/);
    if (!target || !match) return;
    navigate(`${target}${match[1] ? `#${match[1]}` : ''}`, { replace: true });
  });
}
