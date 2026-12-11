import { render } from '@solidjs/testing-library';
import { createSignal } from 'solid-js';
import { ExtensionsProvider } from '../context/extensions-context';
import type { ExtensionsSearch, ExtensionsTab } from '../core/route';
import { ExtensionsRoot } from '../extensions-root';
import type { ExtensionsHost } from '../primitives/screen';
import type { createFakeExtensionsService } from './fake-source';

/**
 * Mounts the real surface over a fake service, with the URL as signals. The
 * package texts use `packageLanguage` (Russian in the owner's scenario); the
 * interface chrome stays in the test's interface language.
 */
export function renderSurface(
  service: ReturnType<typeof createFakeExtensionsService>,
  options: {
    tab?: ExtensionsTab;
    packageId?: string;
    search?: ExtensionsSearch;
    packageLanguage?: string;
  } = {}
) {
  const [tab, setTab] = createSignal<ExtensionsTab>(options.tab ?? 'browse');
  const [packageId, setPackageId] = createSignal(options.packageId);
  const [search, setSearch] = createSignal<ExtensionsSearch>(
    options.search ?? {}
  );
  const opened: string[] = [];
  let operations = 0;
  const host: ExtensionsHost = {
    go(nextTab, nextPackage) {
      setTab(nextTab);
      setPackageId(nextPackage);
    },
    setSearch(patch) {
      setSearch((current) => ({ ...current, ...patch }));
    },
    openFirstRun: (id) => opened.push(id),
    openConnections: () => undefined,
    restart: () => undefined,
  };
  const result = render(() => (
    <ExtensionsProvider
      value={{
        source: service.source,
        language: () => options.packageLanguage ?? 'ru',
        device: 'web',
        newOperationId: () => `op-${++operations}`,
      }}
    >
      <ExtensionsRoot location={{ tab, packageId, search }} host={host} />
    </ExtensionsProvider>
  ));
  return { ...result, tab, packageId, search, opened };
}
