import { ROX_MARK_SRC } from '@core/component/RoxMark';
import { markMaterial } from '@core/identity/material';

/** Notifications use the static icon, independently of transient tab activity. */
export function getFaviconUrl(_color: string) {
  const material = markMaterial();
  if (material === 'titanium') return ROX_MARK_SRC;
  return ROX_MARK_SRC.replace(/rox-mark\.png$/, `rox-mark-${material}.png`);
}
