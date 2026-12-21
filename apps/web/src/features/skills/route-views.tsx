import { ViewSkeleton } from '@app/components/view-shell/ViewSkeleton';
import { t } from '@app/lib/i18n';
import {
  AppView,
  withAuth,
} from '@components/app/split-layout/split-router/app-route-shell';
import { useLocation } from '@solidjs/router';
import { createMemo } from 'solid-js';
import { parseSkillsFilterTab } from './core/skills-catalog';
import { type SkillsInitialParams, SkillsView } from './views/SkillsView';

function SkillsViewSkeleton() {
  return (
    <ViewSkeleton.Sidebar
      title={t('skills.title')}
      createLabel={t('skills.actionNewSkill')}
    />
  );
}

export const SkillsRouteView = withAuth<SkillsInitialParams>((props) => {
  const location = useLocation();
  const initial = createMemo<SkillsInitialParams>(() => {
    const params = new URLSearchParams(location.search);
    return {
      skillId: props.skillId ?? params.get('skill') ?? undefined,
      tab: props.tab ?? parseSkillsFilterTab(params.get('tab')),
    };
  });

  return (
    <AppView id="skills">
      <SkillsView initial={initial()} />
    </AppView>
  );
}, SkillsViewSkeleton);
