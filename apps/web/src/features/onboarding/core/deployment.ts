export function isSelfHostedOnboarding(): boolean {
  return (
    import.meta.env.MODE === 'production' &&
    import.meta.env.VITE_ROX_SELF_HOSTED_ORIGIN !== undefined
  );
}

export const SELF_HOSTED_DATA_NOTICE =
  'How workspace data is handled depends on your workspace operator’s policies and settings. Connected providers have their own policies and settings.';
