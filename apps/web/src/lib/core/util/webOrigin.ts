import { isTauri } from './platform';

export function getWebOrigin(): string {
  if (isTauri()) {
    // The deployment a self-hosted native bundle was built for.
    const selfHosted = import.meta.env.VITE_ROX_SELF_HOSTED_ORIGIN;
    if (import.meta.env.MODE === 'production' && selfHosted) return selfHosted;
    return import.meta.env.MODE === 'development'
      ? 'https://dev.rox.one'
      : 'https://rox.one';
  }
  return window.location.origin;
}
