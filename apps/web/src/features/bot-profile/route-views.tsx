import { BotProposalList } from '@app/features/agents-view/views/bot-proposals';
import { ChannelMultiSelect } from '@app/features/channel/Bots/ChannelMultiSelect';
import { useMyBots } from '@app/features/channels-view/primitives/my-bots';
import { ConnectorAppPicker } from '@app/features/settings/ConnectorAppPicker';
import { AgentInstructionsEditor } from '@app/features/settings/components/instructions-editor';
import { t } from '@app/lib/i18n';
import { useNavigate, useParams } from '@app/lib/split-router';
import { useSplitLayout } from '@components/app/split-layout/layout';
import {
  usePageViewTracking,
  withAuth,
} from '@components/app/split-layout/split-router/app-route-shell';
import { SplitPanel } from '@components/app/split-panel';
import { toast } from '@core/component/Toast/Toast';
import { useSettingsState } from '@core/constant/SettingsState';
import { fireAndForget } from '@core/util/fireAndForget';
import { getOrCreateDirectMessageChannel } from '@queries/channel/get-or-create-dm';
import { useConnectors } from '@queries/connectors';
import { BotProfileRoot } from './bot-profile-root';
import {
  type BotProfileHost,
  BotProfileProvider,
  type BotProfileSlots,
} from './context/bot-profile-context';
import {
  type BotProfileTab,
  botProfilePath,
  parseBotProfileTab,
} from './core/route';
import { botProfileCapabilities } from './queries/capabilities';

const slots: BotProfileSlots = {
  Proposals: BotProposalList,
  InstructionsEditor: (props) => (
    <AgentInstructionsEditor
      {...props}
      class="rounded-lg border border-edge-muted bg-input px-3 py-2.5 focus-within:border-accent"
    />
  ),
  AppPicker: (props) => {
    const connectors = useConnectors();
    let container: HTMLDivElement | undefined;
    return (
      <div ref={container} class="min-w-0">
        <ConnectorAppPicker
          selected={props.selected}
          onChange={props.onChange}
          connectedSlugs={connectors.connectedApps}
          connectionsReady={connectors.ready}
          connectContainer={() => container}
        />
      </div>
    );
  },
  ChannelPicker: ChannelMultiSelect,
};

function useProfileHost(): BotProfileHost {
  const { replaceSplit } = useSplitLayout();
  const { openSettings } = useSettingsState();
  const mine = useMyBots();

  const openChat = async (botId: string) => {
    const existing = mine.chatId(botId);
    if (existing) {
      replaceSplit({ content: { type: 'channel', id: existing } });
      return;
    }
    const created = await getOrCreateDirectMessageChannel(`bot|${botId}`);
    if (created.isErr()) {
      toast.failure(t('myBots.openFailed'));
      return;
    }
    replaceSplit({ content: { type: 'channel', id: created.value } });
  };

  return {
    openSession: (id) => replaceSplit({ content: { type: 'agent', id } }),
    openChat: (bot) => fireAndForget(openChat(bot.id), 'bot-profile'),
    openConnections: () => openSettings('Connected'),
    onDeleted: (name) => {
      toast.success(t('botProfile.deleted', { name }));
      replaceSplit({
        content: { type: 'component', id: 'agents' },
        mergeHistory: true,
      });
    },
  };
}

/** `/bots/:botId/:tab?`: the profile of one of the viewer's personal bots. */
export const BotProfileRouteView = withAuth(() => {
  usePageViewTracking('bot-profile');
  const params = useParams<{ botId: string; tab?: string }>();
  const navigate = useNavigate();
  const host = useProfileHost();
  // Tabs share one history entry, so Back leaves the profile.
  const setTab = (tab: BotProfileTab) =>
    fireAndForget(
      Promise.resolve(
        navigate(botProfilePath(params.botId, tab), { replace: true })
      ),
      'bot-profile'
    );

  return (
    <SplitPanel.Root>
      <SplitPanel.Body>
        <BotProfileProvider
          value={{ capabilities: botProfileCapabilities, host, slots }}
        >
          <BotProfileRoot
            location={{
              botId: () => params.botId,
              tab: () => parseBotProfileTab(params.tab),
              setTab,
            }}
          />
        </BotProfileProvider>
      </SplitPanel.Body>
    </SplitPanel.Root>
  );
});
