import {
  AppView,
  withAuth,
} from '@components/app/split-layout/split-router/app-route-shell';
import { isTouchDevice } from '@core/mobile/isTouchDevice';
import { useLocation } from '@solidjs/router';
import { createMemo, Show } from 'solid-js';
import { parseSkillsFilterTab } from './core/skills-catalog';
import { SkillsViewSkeleton } from './skills-view-skeleton';
import { MobileSkillsView } from './views/mobile/skills-view';
import { SkillsView } from './views/SkillsView';
import type { SkillsInitialParams } from './views/shared/skills-workspace';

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
      <Show
        when={isTouchDevice()}
        fallback={<SkillsView initial={initial()} />}
      >
        <MobileSkillsView initial={initial()} />
      </Show>
    </AppView>
  );
}, SkillsViewSkeleton);
