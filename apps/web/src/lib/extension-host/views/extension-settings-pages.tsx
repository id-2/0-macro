import { For } from 'solid-js';
import { useOptionalExtensionHost } from '../context/extension-host-context';
import type { ComponentProps, PackageId } from '../core/types';
import { RenderedContribution } from './rendered-contribution';

/**
 * Host hook for `settingsPage` contributions, mounted by the package card of
 * the Extensions surface (`features/extensions`, section "Settings"). Each
 * page receives SDK `ComponentProps`. Disable removes the rows; stored
 * setting values stay. Without a host (tests, signed-out shell) it renders
 * nothing.
 */
export function ExtensionSettingsPages(props: { packageId: PackageId }) {
  const host = useOptionalExtensionHost();
  const rows = () =>
    host?.registries
      .rows('settingsPage')
      .filter((r) => r.packageId === props.packageId) ?? [];
  return (
    <For each={rows()}>
      {(row) =>
        host ? (
          <section
            aria-label={host.translate(row.key, row.contribution.titleKey)}
          >
            <RenderedContribution<ComponentProps>
              host={host}
              contributionKey={row.key}
              props={{}}
            />
          </section>
        ) : null
      }
    </For>
  );
}

/** Whether the package has at least one settings page registered now. */
export function useHasExtensionSettingsPages(
  packageId: () => PackageId
): () => boolean {
  const host = useOptionalExtensionHost();
  return () =>
    host?.registries
      .rows('settingsPage')
      .some((r) => r.packageId === packageId()) ?? false;
}
