import { ROX_MARK_SRC } from '@core/component/RoxMark';

/** Notifications use the static icon, independently of transient tab activity. */
export function getFaviconUrl(_color: string) {
  return ROX_MARK_SRC;
}
