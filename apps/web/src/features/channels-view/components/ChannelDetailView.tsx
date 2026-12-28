import { useBlockEntityCommands } from '@app/features/next-soup/actions';
import { MemberSupportPeople } from '@app/features/support-desk/views/support-people';
import { createSearchParams } from '@app/lib/split-router';
import { globalSplitManager } from '@app/signal/splitLayout';
import {
  ChannelDetail,
  ChannelDetailTopBar,
} from '@channel/Channel/ChannelDetail';
import type { ChannelTargetRequest } from '@channel/Channel/ChannelSurface';
import { arrivalFocusesComposer } from '@channel/composer-arrival-focus';
import { navigateToSidebarView } from '@components/app/app-sidebar/sidebar';
import { useSplitPanelOrThrow } from '@components/app/split-layout/layoutUtils';
import {
  enableRoxOverhaulChatTabs,
  isFeatureEnabled,
} from '@core/constant/featureFlags';
import type { ChannelEntity } from '@entity';
import { getGraphqlSoupNetworkClient } from '@service-storage/graphql-soup';
import { Show } from 'solid-js';
import { channelsSearch } from '../channels-route';
import { useChannelsView } from '../channels-view-context';
import { createChannelTabsApiAdapter } from '../queries/channel-tabs-api';
import { type ChannelTabItem, ChannelTabsBar } from './ChannelTabsBar';

const channelTabsApi = createChannelTabsApiAdapter(() => {
  try {
    return getGraphqlSoupNetworkClient();
  } catch {
    return undefined;
  }
});

/** Adapts a resolved conversation and navigation intent to the shared surface. */
export function ChannelDetailView(props: {
  channel: ChannelEntity;
  target?: ChannelTargetRequest;
}) {
  const panel = useSplitPanelOrThrow();
  const { composerFocusRequest, focusRailRow } = useChannelsView();
  const [search] = createSearchParams(channelsSearch);
  useBlockEntityCommands({
    id: props.channel.id,
    scopeId: panel.splitHotkeyScope,
    resolveEntity: () => props.channel,
  });

  const focusRequest = () => {
    const request = composerFocusRequest();
    return request?.channelId === props.channel.id ? request.id : 0;
  };

  return (
    <div class="flex size-full min-h-0 flex-col">
      <Show when={isFeatureEnabled(enableRoxOverhaulChatTabs)}>
        <ChannelTabsBar
          channelId={props.channel.id}
          apiAdapter={channelTabsApi}
          onSelectTab={(tab: ChannelTabItem) => {
            if (tab.kind === 'external_link' && tab.targetUrl) {
              window.open(tab.targetUrl, '_blank', 'noopener,noreferrer');
              return;
            }
            const manager = globalSplitManager();
            if (!manager) return;
            if (
              (tab.kind === 'document' || tab.kind === 'database') &&
              tab.targetEntityId
            ) {
              manager.openWithSplit(
                { type: 'document', id: tab.targetEntityId } as never,
                { activate: true }
              );
              return;
            }
            if (tab.kind === 'files' || tab.kind === 'tasks') {
              navigateToSidebarView({
                viewId: tab.kind === 'files' ? 'documents' : 'tasks',
                shiftKey: false,
                openWithSplit: (content, options) =>
                  manager.openWithSplit(content, options),
                referredFrom: 'sidebar',
              });
            }
          }}
        />
      </Show>
      <ChannelDetail
        channelId={props.channel.id}
        target={props.target}
        navigationRequest={search.seek}
        fallbackName={props.channel.name}
        // Read as each conversation's composer connects: this view stays
        // mounted while the rail switches conversations.
        autofocus={arrivalFocusesComposer(panel.handle)}
        composerFocusRequest={focusRequest()}
        onEscapeToList={() => focusRailRow(props.channel.id)}
      >
        {(channel) => (
          <>
            <ChannelDetailTopBar
              channelId={channel.channelId}
              fallbackName={props.channel.name}
            />
            <MemberSupportPeople channelId={channel.channelId} />
          </>
        )}
      </ChannelDetail>
    </div>
  );
}
