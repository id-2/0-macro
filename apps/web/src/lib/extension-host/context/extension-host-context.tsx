import { createContext, type ParentProps, useContext } from 'solid-js';
import type { ExtensionHost } from '../primitives/host';

const ExtensionHostContext = createContext<ExtensionHost>();

/** Supplies a constructed host. Production mounting lives in `../extension-host.tsx`. */
export function ExtensionHostContextProvider(
  props: ParentProps<{ host: ExtensionHost }>
) {
  return (
    <ExtensionHostContext.Provider value={props.host}>
      {props.children}
    </ExtensionHostContext.Provider>
  );
}

/** For host-owned views that must not render without the app's host. */
export function useExtensionHost(): ExtensionHost {
  const host = useContext(ExtensionHostContext);
  if (!host) {
    throw new Error(
      'useExtensionHost needs <ExtensionHostProvider> (AppProviders)'
    );
  }
  return host;
}

/**
 * For host hooks inside shared app surfaces (menus, side panels, the agent
 * transcript) that also mount outside the app shell, for example in tests and
 * embedded views. Absent host means no extension rows.
 */
export function useOptionalExtensionHost(): ExtensionHost | undefined {
  return useContext(ExtensionHostContext);
}
