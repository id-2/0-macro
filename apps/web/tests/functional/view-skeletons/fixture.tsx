import '../../../src/index.css';
import { KbViewSkeleton } from '@app/features/kb/kb-view-skeleton';
import { SkillsViewSkeleton } from '@app/features/skills/skills-view-skeleton';
import { DEFAULT_DARK_THEME } from '@app/features/theme/constants';
import { applyTheme } from '@app/features/theme/utils/themeUtils';
import { isTouchDevice } from '@core/mobile/isTouchDevice';
import { render } from 'solid-js/web';

const SKELETONS = { kb: KbViewSkeleton, skills: SkillsViewSkeleton };

const root = document.getElementById('root');
const name = new URLSearchParams(location.search).get('view');
if (root && (name === 'kb' || name === 'skills')) {
  document.documentElement.dataset.touchDevice = String(isTouchDevice());
  applyTheme(DEFAULT_DARK_THEME);
  const Skeleton = SKELETONS[name];
  render(
    () => (
      <div class="h-dvh">
        <Skeleton />
      </div>
    ),
    root
  );
}
