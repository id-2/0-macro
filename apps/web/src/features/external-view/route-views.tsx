import { useFeatureFlag } from '@app/lib/analytics/posthog';
import { t } from '@app/lib/i18n';
import { useNavigate, useRouteParams } from '@app/lib/split-router';
import {
  externalBotRoute,
  externalChatRoute,
  externalRoute,
  homeSplitRoute,
} from '@app/routes/routes';
import {
  usePageViewTracking,
  withAuth,
} from '@components/app/split-layout/split-router/app-route-shell';
import { enableWhatsappLinked } from '@core/constant/featureFlags';
import { isTouchDevice } from '@core/mobile/isTouchDevice';
import { fireAndForget } from '@core/util/fireAndForget';
import CaretLeftIcon from '@icon/system/regular/caret-left.svg';
import { Button } from '@ui';
import { onMount, Show } from 'solid-js';
import { ExternalChatEntry } from '../external-chat/external-chat-entry';
import { providerIdentity } from '../external-chat/providers/identity';
import { MessengerPage } from '../messenger-bots/messenger-page';
import { ExternalPage } from './external-page';
import { ExternalView } from './external-view';
import { ExternalViewSkeleton } from './external-view-skeleton';
import { ExternalPageHeader } from './views/mobile/external-page-header';

function DisabledExternalRoute() {
  const navigate = useNavigate();
  onMount(() =>
    navigate({ route: homeSplitRoute, params: {} }, { replace: true })
  );
  return null;
}

function TrackedExternalView() {
  usePageViewTracking('external');
  return <ExternalView />;
}

/** `/external`; a deep link with the flag off goes Home once the flag resolves. */
export const ExternalRouteView = withAuth(() => {
  const flag = useFeatureFlag(enableWhatsappLinked);
  return (
    <Show
      when={flag().enabled}
      fallback={
        <Show when={!flag().loading} fallback={<ExternalViewSkeleton />}>
          <DisabledExternalRoute />
        </Show>
      }
    >
      <TrackedExternalView />
    </Show>
  );
}, ExternalViewSkeleton);

/** Touch drills into a group full-screen; Back returns to External's list. */
function BackToExternal() {
  const navigate = useNavigate();
  return (
    <Button
      variant="ghost"
      size="icon-sm"
      aria-label={t('messengerBots.backToExternal')}
      tooltip={t('messengerBots.backToExternal')}
      class="shrink-0"
      onClick={() =>
        fireAndForget(
          navigate({ route: externalRoute, params: {} }),
          'external-view'
        )
      }
    >
      <CaretLeftIcon class="size-3.5 touch:size-6" />
    </Button>
  );
}

/** `/external/chat/:chatId`: an added chat in External's main pane. */
export function ExternalChatRouteView() {
  const params = useRouteParams(externalChatRoute);
  usePageViewTracking('external-chat');
  return (
    <ExternalChatEntry
      chatId={params.chatId}
      leading={isTouchDevice() ? <BackToExternal /> : undefined}
    />
  );
}

/** `/external/bot/:messenger`: connect a messenger's bot and pick its chats. */
export function ExternalBotRouteView() {
  const params = useRouteParams(externalBotRoute);
  const navigate = useNavigate();
  usePageViewTracking('external-bot');
  return (
    <ExternalPage
      title={providerIdentity(params.messenger).label}
      mobileHeader={
        isTouchDevice() ? (
          <ExternalPageHeader
            title={providerIdentity(params.messenger).label}
            leading={<BackToExternal />}
          />
        ) : undefined
      }
    >
      <MessengerPage
        provider={params.messenger}
        onOpenChat={(chatId) =>
          fireAndForget(
            navigate({ route: externalChatRoute, params: { chatId } }),
            'external-view'
          )
        }
      />
    </ExternalPage>
  );
}
