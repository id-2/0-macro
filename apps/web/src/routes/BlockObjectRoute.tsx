import { t } from '@app/lib/i18n';
import { useIsAuthenticated } from '@core/auth';
import { setPostLoginRedirect } from '@core/util/postLoginRedirect';
import { storageServiceClient } from '@service-storage/client';
import { Navigate, useNavigate } from '@solidjs/router';
import { Button } from '@ui';
import { Spinner } from '@ui/components/Spinner';
import {
  createEffect,
  createResource,
  Match,
  on,
  Show,
  Switch,
} from 'solid-js';
import { blockObjectTarget } from './block-object';

/** Resolves a block's permanent link to the document that holds it now. A
 * link the person cannot view reads as missing, never as its document. */
export function BlockObjectRoute(props: { objectId: string }) {
  const navigate = useNavigate();
  const isAuthenticated = useIsAuthenticated();

  createEffect(
    on(isAuthenticated, (authenticated) => {
      if (authenticated !== false) return;
      setPostLoginRedirect(window.location.href);
      navigate('/login', { replace: true });
    })
  );

  const [target, { refetch }] = createResource(
    () => (isAuthenticated() === true ? props.objectId : undefined),
    async (objectId) =>
      blockObjectTarget(
        await storageServiceClient.getDocumentObject({ objectId })
      )
  );
  const href = () => {
    const resolved = target();
    return resolved?.type === 'open' ? resolved.href : undefined;
  };

  return (
    <Switch
      fallback={
        <div class="flex size-full items-center justify-center text-ink-muted">
          <Spinner size="lg" />
        </div>
      }
    >
      <Match when={href()}>{(open) => <Navigate href={open()} />}</Match>
      <Match when={target.state === 'ready' && target()?.type !== 'open'}>
        <div class="flex size-full items-center justify-center p-8">
          <div class="flex max-w-sm flex-col items-center gap-4 text-center">
            <h1 class="text-lg font-medium text-ink">
              {target()?.type === 'missing'
                ? t('markdownEditor.blockLinkMissing')
                : t('markdownEditor.blockLinkFailed')}
            </h1>
            <Show when={target()?.type === 'missing'}>
              <p class="text-sm text-ink-muted">
                {t('markdownEditor.blockLinkMissingDetail')}
              </p>
            </Show>
            <div class="flex items-center gap-2">
              <Button
                variant="secondary"
                size="sm"
                onClick={() => navigate('/')}
              >
                {t('markdownEditor.blockLinkHome')}
              </Button>
              <Show when={target()?.type === 'failed'}>
                <Button variant="secondary" size="sm" onClick={refetch}>
                  {t('markdownEditor.blockLinkRetry')}
                </Button>
              </Show>
            </div>
          </div>
        </div>
      </Match>
    </Switch>
  );
}
