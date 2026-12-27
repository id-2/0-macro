import { defineViewTour } from '@app/features/tours/core/view-tour';
import { t } from '@app/lib/i18n';
import { defineTourTargets } from '@ui/components/Tour';

export const EMAIL_TOUR = defineTourTargets('email', [
  'inbox',
  'signalNoise',
  'list',
  'search',
]);

export const emailTour = defineViewTour({
  id: 'mail',
  get title() {
    return t('viewMenus.mail');
  },
  connector: { kind: 'email', label: 'Google' },
  video: { youtubeId: 'tnsxkywzTvY', title: 'Rox Mail', duration: '1:24' },
  steps: [
    {
      target: EMAIL_TOUR.signalNoise,
      entry: EMAIL_TOUR.inbox,
      get entryLabel() {
        return t('mailView.tourEntry');
      },
      get title() {
        return t('mailView.tourSignalTitle');
      },
      get description() {
        return t('mailView.tourSignalBody');
      },
    },
    {
      target: [EMAIL_TOUR.list, EMAIL_TOUR.search],
      get title() {
        return t('mailView.tourKeysTitle');
      },
      get description() {
        return t('mailView.tourKeysBody');
      },
    },
  ],
});
