import { useGlobalBlockOrchestrator } from '@components/app/GlobalAppState';
import { PreviewPanel } from '@components/app/PreviewPanel';
import { useSplitPanelOrThrow } from '@components/app/split-layout/layoutUtils';
import { BotProposals } from './bot-proposals';

/**
 * An agent's direct message in the Agents view's main pane: the app's own
 * channel block, with its header, message list and channel input. Changes the
 * bot asked for wait below it.
 */
export function AgentDmPane(props: {
  channelId: string;
  /** A new positive value moves focus to the channel input. */
  focusRequest: number;
}) {
  const orchestrator = useGlobalBlockOrchestrator();
  const panel = useSplitPanelOrThrow();

  return (
    <div class="body" data-agent-dm-pane={props.channelId}>
      <PreviewPanel
        target={{
          blockType: 'channel',
          blockId: props.channelId,
          aliasContext: undefined,
        }}
        focusRequest={props.focusRequest}
        orchestrator={orchestrator}
        splitPanelContext={panel}
      />
      <BotProposals channelId={props.channelId} />
    </div>
  );
}
