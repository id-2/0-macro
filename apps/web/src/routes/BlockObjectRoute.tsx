import { URL_PARAMS } from '@app/features/block-md/constants';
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
  Switch,
} from 'solid-js';

/** Where a block's permanent link opens: its document, at the block. */
export function blockObjectHref(object: {
  documentId: string;
  nodeId: string;
}) {
  const search = new URLSearchParams({ [URL_PARAMS.nodeId]: object.nodeId });
  return `/md/${encodeURIComponent(object.documentId)}?${search}`;
}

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

  const [object] = createResource(
    () => (isAuthenticated() === true ? props.objectId : undefined),
    async (objectId) => {
      const result = await storageServiceClient.getDocumentObject({
        objectId,
      });
      return result.isOk() ? result.value : null;
    }
  );

  return (
    <Switch
      fallback={
        <div class="flex size-full items-center justify-center text-ink-muted">
          <Spinner size="lg" />
        </div>
      }
    >
      <Match when={object()}>
        {(found) => <Navigate href={blockObjectHref(found())} />}
      </Match>
      <Match when={object() === null || object.error}>
        <div class="flex size-full items-center justify-center p-8">
          <div class="flex max-w-sm flex-col items-center gap-4 text-center">
            <h1 class="text-lg font-medium text-ink">
              {t('markdownEditor.blockLinkMissing')}
            </h1>
            <p class="text-sm text-ink-muted">
              {t('markdownEditor.blockLinkMissingDetail')}
            </p>
            <Button variant="secondary" size="sm" onClick={() => navigate('/')}>
              {t('markdownEditor.blockLinkHome')}
            </Button>
          </div>
        </div>
      </Match>
    </Switch>
  );
}
