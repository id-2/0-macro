import { VIEW_SHELL_TOUR } from '@app/components/view-shell/tour';
import { defineViewTour } from '@app/features/tours/core/view-tour';
import { t } from '@app/lib/i18n';
import { defineTourTargets } from '@ui/components/Tour';

/** Parts of the shared list view that tours can point at. */
export const SOUP_TOUR = defineTourTargets('soup', ['list']);

export const callsTour = defineViewTour({
  id: 'calls',
  get title() {
    return t('callsView.title');
  },
  video: {
    youtubeId: 'MMG00RA7kU0',
    get title() {
      return t('callsView.tourVideo');
    },
    duration: '1:15',
  },
  steps: [
    {
      target: SOUP_TOUR.list,
      get title() {
        return t('callsView.tourPickUpTitle');
      },
      get description() {
        return t('callsView.tourPickUpBody');
      },
    },
    {
      target: VIEW_SHELL_TOUR.main,
      get title() {
        return t('callsView.tourDetailsTitle');
      },
      get description() {
        return t('callsView.tourDetailsBody');
      },
    },
    {
      target: VIEW_SHELL_TOUR.aside,
      entry: VIEW_SHELL_TOUR.sidebarToggle,
      get entryLabel() {
        return t('callsView.tourSidebar');
      },
      get title() {
        return t('callsView.tourMomentumTitle');
      },
      get description() {
        return t('callsView.tourMomentumBody');
      },
    },
  ],
});

export const foldersTour = defineViewTour({
  id: 'folders',
  get title() {
    return t('callsView.tourFolders');
  },
  steps: [
    {
      target: [VIEW_SHELL_TOUR.aside, SOUP_TOUR.list],
      get title() {
        return t('callsView.tourHomeTitle');
      },
      get description() {
        return t('callsView.tourHomeBody');
      },
    },
    {
      target: VIEW_SHELL_TOUR.main,
      get title() {
        return t('callsView.tourPiecesTitle');
      },
      get description() {
        return t('callsView.tourPiecesBody');
      },
    },
    {
      target: VIEW_SHELL_TOUR.topBar,
      get title() {
        return t('callsView.tourFindTitle');
      },
      get description() {
        return t('callsView.tourFindBody');
      },
    },
  ],
});
