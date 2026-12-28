import { VIEW_SHELL_TOUR } from '@app/components/view-shell/tour';
import { CHANNEL_TOUR } from '@app/features/channel/tour';
import { defineViewTour } from '@app/features/tours/core/view-tour';
import { t } from '@app/lib/i18n';
import { defineTourTargets } from '@ui/components/Tour';

export const CHANNELS_TOUR = defineTourTargets('channels', [
  'list',
  'create',
  'conversation',
]);

/** Steps inside a conversation wait on a row in the rail, or on the toggle
 * that shows the rail when the sidebar is collapsed. */
const openConversation = () => ({
  entry: [CHANNELS_TOUR.conversation, VIEW_SHELL_TOUR.sidebarToggle],
  entryLabel: t('channelsUi.tourOpenEntry'),
  missingHint: t('channelsUi.tourOpenHint'),
});

/** Read when the tour is shown, so it is in the language chosen by then. */
export const channelsTour = () =>
  defineViewTour({
    id: 'channels',
    title: t('channelsUi.tourTitle'),
    video: {
      youtubeId: '1gDOXUxHo0U',
      title: t('channelsUi.tourVideo'),
      duration: '5:56',
    },
    steps: [
      {
        target: CHANNELS_TOUR.list,
        entry: VIEW_SHELL_TOUR.sidebarToggle,
        entryLabel: t('channelsUi.tourShowList'),
        title: t('channelsUi.tourListTitle'),
        description: t('channelsUi.tourListText'),
      },
      {
        target: CHANNELS_TOUR.create,
        entry: VIEW_SHELL_TOUR.sidebarToggle,
        entryLabel: t('channelsUi.tourShowList'),
        title: t('channelsUi.tourCreateTitle'),
        description: t('channelsUi.tourCreateText'),
      },
      {
        target: CHANNEL_TOUR.messages,
        ...openConversation(),
        title: t('channelsUi.tourThreadTitle'),
        description: t('channelsUi.tourThreadText'),
      },
      {
        target: CHANNEL_TOUR.composer,
        ...openConversation(),
        title: t('channelsUi.tourComposerTitle'),
        description: t('channelsUi.tourComposerText'),
      },
      {
        target: CHANNEL_TOUR.call,
        ...openConversation(),
        title: t('channelsUi.tourCallTitle'),
        description: t('channelsUi.tourCallText'),
      },
    ],
  });
