import { t } from '@app/lib/i18n';
import { type Component, createResource, type JSX, Show } from 'solid-js';
import { Dynamic } from 'solid-js/web';
import { ExtensionBoundary } from '../components/extension-boundary';
import type { ComponentProps } from '../core/types';
import type { ExtensionHost } from '../primitives/host';

const LIVE_STATES = new Set(['enabled', 'loading', 'active']);

function OffState() {
  return (
    <p class="text-sm text-ink-muted" data-extension-off>
      {t('extensionHost.off')}
    </p>
  );
}

/**
 * Renders one rendered contribution (`panel`, `settingsPage`, `chatCard` with
 * `render: component`). The package module loads here on first render, inside
 * the contribution's own boundary. The component receives the SDK props: the
 * host injects `host` (the package's `Host`), the caller gives the rest. When
 * the package stops (disable, profile switch, suspension) the mounted subtree
 * is disposed and the off state shows.
 */
export function RenderedContribution<P extends ComponentProps>(props: {
  host: ExtensionHost;
  /** `<package id>/<contribution id>`. */
  contributionKey: string;
  props: Omit<P, 'host'>;
  fallback?: JSX.Element;
}) {
  const packageId = () => props.contributionKey.split('/')[0] ?? '';
  const live = () =>
    LIVE_STATES.has(props.host.health(packageId())?.state ?? '');
  return (
    <Show when={live()} fallback={<OffState />}>
      <Show when={props.contributionKey} keyed>
        {(key) => (
          <LoadedContribution<P>
            {...props}
            contributionKey={key}
            packageName={packageId()}
          />
        )}
      </Show>
    </Show>
  );
}

function LoadedContribution<P extends ComponentProps>(props: {
  host: ExtensionHost;
  contributionKey: string;
  props: Omit<P, 'host'>;
  fallback?: JSX.Element;
  packageName: string;
}) {
  const [component] = createResource(
    () => props.contributionKey,
    (key) => props.host.loadComponent<P & Record<string, unknown>>(key)
  );
  const packageHost = () => props.host.packageHost(props.packageName);
  return (
    <ExtensionBoundary
      name={props.packageName}
      failedLabel={t('extensionHost.failed')}
      onError={(error) =>
        props.host.reportRenderError(props.contributionKey, error)
      }
      fallback={props.fallback}
    >
      <Show
        // `loadComponent` resolves only after activation, so the package
        // host exists whenever a component does.
        when={component()}
        fallback={
          <Show when={component.state === 'ready'}>
            <OffState />
          </Show>
        }
      >
        {(loaded) => (
          <Dynamic
            component={loaded() as Component<Record<string, unknown>>}
            {...(props.props as Record<string, unknown>)}
            host={packageHost()}
          />
        )}
      </Show>
    </ExtensionBoundary>
  );
}
