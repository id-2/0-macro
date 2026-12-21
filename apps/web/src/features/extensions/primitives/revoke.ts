import { type Accessor, createSignal } from 'solid-js';
import type { ExtensionsSource } from '../context/extensions-context';
import type { ExtensionFailure } from '../core/types';

export type RevokeState =
  | { t: 'idle' }
  | { t: 'confirming'; capability: string }
  | { t: 'revoking'; capability: string }
  | { t: 'revoked'; capability: string }
  | { t: 'failed'; capability: string; failure: ExtensionFailure };

/**
 * Revoking needs no consent and applies at once in the service; the surface
 * asks the person to confirm first. One operation id per confirmed revoke,
 * so a retried request is idempotent.
 */
export function createRevoke(
  source: Pick<ExtensionsSource, 'revoke'>,
  target: Accessor<{ profileId: string; packageId: string } | undefined>,
  newOperationId: () => string
) {
  const [state, setState] = createSignal<RevokeState>({ t: 'idle' });

  return {
    state,
    ask(capability: string) {
      setState({ t: 'confirming', capability });
    },
    cancel() {
      if (state().t === 'confirming') setState({ t: 'idle' });
    },
    async confirm() {
      const current = state();
      const where = target();
      if (current.t !== 'confirming' || !where) return;
      const { capability } = current;
      setState({ t: 'revoking', capability });
      const result = await source.revoke(
        where.profileId,
        where.packageId,
        [capability],
        newOperationId()
      );
      setState(
        result.isOk()
          ? { t: 'revoked', capability }
          : { t: 'failed', capability, failure: result.error }
      );
    },
  };
}

export type RevokeFlow = ReturnType<typeof createRevoke>;
