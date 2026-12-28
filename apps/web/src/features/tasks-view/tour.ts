import { VIEW_SHELL_TOUR } from '@app/components/view-shell/tour';
import { defineViewTour } from '@app/features/tours/core/view-tour';
import { t } from '@app/lib/i18n';
import { defineTourTargets } from '@ui/components/Tour';

export const TASKS_TOUR = defineTourTargets('tasks', ['filter']);

export const tasksTour = defineViewTour({
  id: 'tasks',
  get title() {
    return t('tasksProjects.tourTitle');
  },
  connector: { kind: 'mcp', label: 'Linear', apps: ['linear'] },
  video: {
    youtubeId: 'gxJquVXRX5A',
    get title() {
      return t('tasksProjects.tourVideoTitle');
    },
    duration: '1:35',
  },
  steps: [
    {
      target: VIEW_SHELL_TOUR.aside,
      entry: VIEW_SHELL_TOUR.sidebarToggle,
      get entryLabel() {
        return t('tasksProjects.tourSidebarEntry');
      },
      get title() {
        return t('tasksProjects.tourPlansTitle');
      },
      get description() {
        return t('tasksProjects.tourPlansDescription');
      },
    },
    {
      target: VIEW_SHELL_TOUR.main,
      get title() {
        return t('tasksProjects.tourOwnerTitle');
      },
      get description() {
        return t('tasksProjects.tourOwnerDescription');
      },
    },
    {
      target: TASKS_TOUR.filter,
      get title() {
        return t('tasksProjects.tourTagsTitle');
      },
      get description() {
        return t('tasksProjects.tourTagsDescription');
      },
    },
  ],
});
