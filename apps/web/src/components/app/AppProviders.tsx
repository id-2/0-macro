import { useAccessRequestInvalidations } from '@app/features/access-requests/use-access-request-invalidations';
import { AgentNavigationProvider } from '@app/features/agent-navigation/views/agent-navigation';
import { useUploadBrowserCalendarColors } from '@app/features/calendar/hooks/use-calendar-color';
import { IncomingMeetingInvitationsProvider } from '@app/features/meetings/incoming-meeting-invitations';
import { quietHoursMute } from '@app/features/notification-sounds/core/quiet-hours';
import { readNotificationSoundSettings } from '@app/features/notification-sounds/primitives/sound-settings';
import {
  notificationSoundFor,
  useNotificationSounds,
} from '@app/features/notification-sounds/use-notification-sounds';
import { usePendingNotificationNavigationEffect } from '@app/features/notifications/PendingNotificationNavigationEffect';
import { RoutineDraftsHost } from '@app/features/routines/routine-drafts-host';
import { SearchProvider } from '@app/features/soup/search/context';
import { usePosthog } from '@app/lib/analytics/posthog';
import { ExtensionHostProvider } from '@app/lib/extension-host/extension-host';
import { useInterfaceLanguageSync } from '@app/lib/i18n/use-interface-language-sync';
import { useCalendarCache } from '@app/lib/queries/calendar/graphql/use-calendar-cache';
import {
  useInvalidateQueriesOnReconnect,
  useRefreshActiveCallsOnReconnect,
} from '@app/lib/queries/invalidate-on-reconnect';
import { useSoupBackfills } from '@app/lib/queries/soup/backfill';
import { useIOSActivity } from '@app/lib/tauri/ios-activity';
import { MacOSNotificationUpdateRequiredError } from '@app/lib/tauri/notification';
import { globalSplitManager } from '@app/signal/splitLayout';
import { GlobalAppStateProvider } from '@components/app/GlobalAppState';
import { useDesktopActivity } from '@components/app/useDesktopActivity';
import { useDockBadge } from '@components/app/useDockBadge';
import { useReactiveFavicon } from '@components/app/useReactiveFavicon';
import { toast } from '@core/component/Toast/Toast';
import { useChannelDirectory } from '@core/context/channels';
import { TeamContextProvider } from '@core/context/team';
import { useIsAuthenticated, useUserId, useUserInfo } from '@core/context/user';
import { useEmailLinks } from '@core/email-link';
import { isNativeMobilePlatform } from '@core/mobile/isNativeMobilePlatform';
import { createBlockOrchestrator } from '@core/orchestrator';
import { clearRoxActivity } from '@core/rox-activity';
import { getShownEmailFor } from '@core/user/displayName';
import { fireAndForget } from '@core/util/fireAndForget';
import {
  createNotificationSource,
  type UnifiedNotification,
  useNotificationUpdates,
  usePlatformNotificationState,
} from '@notifications';
import { maybeHandlePlatformNotification } from '@notifications/notification-platform';
import { useChatRenameWebsocketSync } from '@queries/chat';
import { refreshMailAccounts } from '@queries/email/mail-accounts';
import { useWarmPromptDismissals } from '@queries/prompt-dismissals';
import { useQuerySync } from '@queries/sync/use-query-sync';
import { MutationUndoProvider } from '@queries/undo';
import {
  useRefreshTrackedEntitiesOnFocus,
  useReopenTrackedEntitiesOnReconnect,
} from '@service-connection/client';
import { useResumeFolderUploads } from '@service-storage/util/pendingFolderUploads';
import { ImperativeDialogHost } from '@ui';
import { createEffect, on, onCleanup, type ParentProps } from 'solid-js';

function ConfiguredGlobalAppStateProvider(props: ParentProps) {
  const authenticated = useIsAuthenticated();
  // Initialize global notification helpers
  const notifInterface = usePlatformNotificationState();
  useChatRenameWebsocketSync();
  useReopenTrackedEntitiesOnReconnect();
  useRefreshTrackedEntitiesOnFocus();

  if (isNativeMobilePlatform()) {
    useInvalidateQueriesOnReconnect();
  } else {
    useRefreshActiveCallsOnReconnect();
  }

  const userId = useUserId();
  let notificationUpdatePrompted = false;
  async function deliverNotification(notification: UnifiedNotification) {
    const id = userId();
    if (
      id &&
      quietHoursMute(
        notification.notification_metadata.tag,
        readNotificationSoundSettings(id).quietHours,
        new Date()
      )
    ) {
      return;
    }
    if (notifInterface === 'not-supported') return;
    const layoutManager = globalSplitManager();
    if (!layoutManager) return;
    try {
      await maybeHandlePlatformNotification(
        notification,
        notifInterface,
        layoutManager,
        {
          silent: notificationSoundFor(notification, userId()) !== null,
          resolveMemberEmail: getShownEmailFor,
        }
      );
    } catch (error) {
      console.error('Failed to deliver platform notification', error);
      if (
        error instanceof MacOSNotificationUpdateRequiredError &&
        !notificationUpdatePrompted
      ) {
        notificationUpdatePrompted = true;
        toast.failure(error.message);
      }
    }
  }
  const notificationSource = createNotificationSource(
    (notification) =>
      fireAndForget(deliverNotification(notification), 'notifications'),
    () => authenticated() === true
  );
  useNotificationUpdates(notificationSource);
  useNotificationSounds(notificationSource, userId);
  useAccessRequestInvalidations();
  useReactiveFavicon(notificationSource);
  useDockBadge();
  useDesktopActivity(() => (authenticated() ? userId() : undefined));
  useIOSActivity(() => (authenticated() ? userId() : undefined));

  const blockOrchestrator = createBlockOrchestrator();
  const userInfo = useUserInfo();
  const emailLinks = useEmailLinks();
  let roxMailboxInitAttemptedFor: string | undefined;
  createEffect(() => {
    const info = userInfo();
    if (!info?.userId || !info.handle || !emailLinks.query.isSuccess) return;
    if (roxMailboxInitAttemptedFor === info.userId) return;
    const hasRoxMailbox = emailLinks.query.data.links.some(
      (link) => link.provider === 'ROX' && link.rox_id === info.userId
    );
    roxMailboxInitAttemptedFor = info.userId;
    if (hasRoxMailbox) return;
    fireAndForget(
      emailLinks.initEmailLink().match(
        async () => {
          await refreshMailAccounts();
        },
        (error) =>
          console.warn('Auto Rox mailbox initialization skipped:', error)
      ),
      'email-links'
    );
  });
  const posthog = usePosthog();
  usePendingNotificationNavigationEffect(
    notificationSource,
    () => userInfo()?.userId,
    posthog.flagsLoaded
  );

  return (
    <GlobalAppStateProvider
      notificationSource={notificationSource}
      blockOrchestrator={blockOrchestrator}
    >
      {/* Built-in extensions: registries and activation. Loads no package code. */}
      <ExtensionHostProvider notificationSource={notificationSource}>
        {props.children}
      </ExtensionHostProvider>
    </GlobalAppStateProvider>
  );
}

/**
 * State only the app's views use: notifications, undo, search, and the caches
 * and sync behind them. Auth, booking, and meeting pages render without it.
 */
export function AppProviders(props: ParentProps) {
  const userId = useUserId();
  createEffect(on(userId, clearRoxActivity, { defer: true }));
  onCleanup(clearRoxActivity);
  useQuerySync(userId);
  const channelDirectory = useChannelDirectory();
  useSoupBackfills(userId, () =>
    channelDirectory.complete() ? channelDirectory.channels() : undefined
  );
  useCalendarCache(() => userId() !== undefined);
  useUploadBrowserCalendarColors();
  useWarmPromptDismissals(userId);
  useResumeFolderUploads(userId);
  useInterfaceLanguageSync();

  return (
    <TeamContextProvider>
      <ConfiguredGlobalAppStateProvider>
        <MutationUndoProvider>
          <SearchProvider>
            <IncomingMeetingInvitationsProvider>
              {/* Ownerless dialogs inherit app state, not a transient menu owner. */}
              <ImperativeDialogHost />
              <AgentNavigationProvider>
                <RoutineDraftsHost>{props.children}</RoutineDraftsHost>
              </AgentNavigationProvider>
            </IncomingMeetingInvitationsProvider>
          </SearchProvider>
        </MutationUndoProvider>
      </ConfiguredGlobalAppStateProvider>
    </TeamContextProvider>
  );
}
