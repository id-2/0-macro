import { ViewSkeleton } from '@app/components/view-shell/ViewSkeleton';
import { t } from '@app/lib/i18n';

/** Skills while its code loads: the skill list beside the inspector. */
export function SkillsViewSkeleton() {
  return (
    <ViewSkeleton.Root asidePreferenceKey="skills">
      <ViewSkeleton.Sidebar
        title={t('skills.title')}
        createLabel={t('skills.actionNewSkill')}
      />
      <ViewSkeleton.Main />
    </ViewSkeleton.Root>
  );
}
