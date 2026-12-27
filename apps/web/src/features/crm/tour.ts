import { VIEW_SHELL_TOUR } from '@app/components/view-shell/tour';
import { defineViewTour } from '@app/features/tours/core/view-tour';
import { t } from '@app/lib/i18n';
import { defineTourTargets } from '@ui/components/Tour';

export const COMPANIES_TOUR = defineTourTargets('companies', [
  'records',
  'create',
]);

export const companiesTour = defineViewTour({
  id: 'companies',
  get title() {
    return t('crmExtra.tourCustomers');
  },
  connector: {
    kind: 'mcp',
    get label() {
      return t('crmExtra.tourImport');
    },
    apps: ['hubspot', 'attio'],
  },
  video: {
    youtubeId: '5d2K_NYs50k',
    get title() {
      return t('crmExtra.tourTeams');
    },
    duration: '2:33',
  },
  steps: [
    {
      target: COMPANIES_TOUR.records,
      entry: VIEW_SHELL_TOUR.sidebarToggle,
      get entryLabel() {
        return t('crmExtra.tourShowSidebar');
      },
      get title() {
        return t('crmExtra.tourCompaniesPeople');
      },
      get description() {
        return t('crmExtra.tourCompaniesPeopleText');
      },
    },
    {
      target: VIEW_SHELL_TOUR.main,
      get title() {
        return t('crmExtra.tourRelationship');
      },
      get description() {
        return t('crmExtra.tourRelationshipText');
      },
    },
    {
      target: COMPANIES_TOUR.create,
      entry: VIEW_SHELL_TOUR.sidebarToggle,
      get entryLabel() {
        return t('crmExtra.tourShowSidebar');
      },
      get title() {
        return t('crmExtra.tourAdd');
      },
      get description() {
        return t('crmExtra.tourAddText');
      },
    },
  ],
});
