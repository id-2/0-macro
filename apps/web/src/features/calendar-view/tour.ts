import { VIEW_SHELL_TOUR } from '@app/components/view-shell/tour';
import { defineViewTour } from '@app/features/tours/core/view-tour';
import { t } from '@app/lib/i18n';
import { defineTourTargets } from '@ui/components/Tour';

export const CALENDAR_TOUR = defineTourTargets('calendar', [
  'sources',
  'availability',
  'upcoming',
  'period',
  'grid',
  'sidebarToggle',
]);

/**
 * Touch and preview headers have their own sidebar toggle; the desktop
 * workspace uses the shell's.
 */
const sidebarEntry = [
  CALENDAR_TOUR.sidebarToggle,
  VIEW_SHELL_TOUR.sidebarToggle,
];

export const calendarTour = defineViewTour({
  id: 'calendar',
  get title() {
    return t('calendarExtra.viewTitle');
  },
  connector: {
    kind: 'email',
    get label() {
      return t('calendarExtra.tourConnectorAccount');
    },
  },
  steps: [
    {
      // The Calendars list only appears with more than one calendar.
      target: [CALENDAR_TOUR.sources, VIEW_SHELL_TOUR.aside],
      entry: sidebarEntry,
      get entryLabel() {
        return t('calendarExtra.tourOpenSidebar');
      },
      get missingHint() {
        return t('calendarExtra.tourSourcesHint');
      },
      get title() {
        return t('calendarExtra.tourSourcesTitle');
      },
      get description() {
        return t('calendarExtra.tourSourcesText');
      },
    },
    {
      // Copy availability needs a connected calendar.
      target: [CALENDAR_TOUR.availability, CALENDAR_TOUR.upcoming],
      entry: sidebarEntry,
      get entryLabel() {
        return t('calendarExtra.tourOpenSidebar');
      },
      get missingHint() {
        return t('calendarExtra.tourAvailabilityHint');
      },
      get title() {
        return t('calendarExtra.tourAvailabilityTitle');
      },
      get description() {
        return t('calendarExtra.tourAvailabilityText');
      },
    },
    {
      target: CALENDAR_TOUR.period,
      get title() {
        return t('calendarExtra.tourPeriodTitle');
      },
      get description() {
        return t('calendarExtra.tourPeriodText');
      },
    },
    {
      target: CALENDAR_TOUR.grid,
      get title() {
        return t('calendarExtra.tourEventTitle');
      },
      get description() {
        return t('calendarExtra.tourEventText');
      },
    },
  ],
});
