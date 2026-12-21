import { ConnectorImportPromotion } from '@app/features/connector-import/connector-import';
import { t } from '@app/lib/i18n';
import { openNewChannelModal } from '@channel/CreateChannelModal';
import { lazyNamed } from '@core/util/lazyNamed';
import FileZipIcon from '@icon/system/regular/file-zip.svg';
import { useCurrentTeamQuery, useIsTeamAdmin } from '@queries/team/teams';
import { Show, Suspense } from 'solid-js';

// The archive dialog's code loads behind the card, which renders at once.
const SlackImport = lazyNamed(() => import('./slack-import'), 'SlackImport');

/**
 * The Channels rail's Slack card: the shared connector-import card, whose
 * dialog picks channels through the Slack connector and hands history
 * imports to the archive dialog. Its second button creates a channel from
 * scratch instead.
 */
export function SlackImportSidebar() {
  const team = useCurrentTeamQuery();
  const isAdmin = useIsTeamAdmin();
  const teamId = () => (team.isSuccess ? team.data?.team.id : undefined);
  let openHistory: ((opener: HTMLButtonElement) => void) | undefined;

  return (
    <>
      <Show when={isAdmin() && teamId()}>
        {(id) => (
          <Suspense fallback={null}>
            <SlackImport
              teamId={id()}
              isAdmin={isAdmin()}
              historyOnly
              trigger={(open) => {
                // The archive dialog has no button of its own here; the
                // card's "Import with history" option opens it.
                openHistory = open;
                return null;
              }}
            />
          </Suspense>
        )}
      </Show>
      <ConnectorImportPromotion
        category="channels"
        class="px-(--sidebar-gutter) py-2"
        applies={team.isSuccess ? isAdmin() && !!teamId() : undefined}
        alternatives={[
          {
            icon: FileZipIcon,
            label: t('connectorImport.importWithHistory'),
            description: t('connectorImport.slackExportOwnerRequirement'),
            onSelect: (opener) => {
              if (opener) openHistory?.(opener);
            },
          },
        ]}
        actionLabel={t('connectorImport.importSlack')}
        secondaryAction={{
          label: t('channelsUi.createChannel'),
          onClick: () => openNewChannelModal(),
        }}
      />
    </>
  );
}
