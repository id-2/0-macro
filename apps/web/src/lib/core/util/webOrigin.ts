import { isTauri } from './platform';

/** The deployment a self-hosted native bundle was built for, if any. */
export function nativeSelfHostedOrigin(): string | undefined {
  const configured = import.meta.env.VITE_ROX_SELF_HOSTED_ORIGIN;
  if (import.meta.env.MODE !== 'production' || !configured) return undefined;
  return configured === 'same-origin' ? undefined : new URL(configured).origin;
}

export function getWebOrigin(): string {
  if (isTauri()) {
    const selfHosted = nativeSelfHostedOrigin();
    if (selfHosted) return selfHosted;
    return import.meta.env.MODE === 'development'
      ? 'https://dev.rox.one'
      : 'https://rox.one';
  }
  return window.location.origin;
}
