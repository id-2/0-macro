import {
  AppView,
  withAuth,
} from '@components/app/split-layout/split-router/app-route-shell';
import { useLocation } from '@solidjs/router';
import { createMemo } from 'solid-js';
import { parseSkillsFilterTab } from './core/skills-catalog';
import { SkillsViewSkeleton } from './skills-view-skeleton';
import { type SkillsInitialParams, SkillsView } from './views/SkillsView';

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
