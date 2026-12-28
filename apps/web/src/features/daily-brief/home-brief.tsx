import { t } from '@app/lib/i18n';
import { useBriefSetup } from './use-brief-setup';
import { BriefView } from './views/brief-view';

/** The brief as a page of Home. */
export function HomeBrief() {
  const setup = useBriefSetup();
  return (
    <div data-testid="home-brief" class="mx-auto w-full max-w-4xl pb-6">
      <BriefView
        {...setup}
        heading={(date) => (
          <h2 class="text-lg font-semibold text-ink">
            {t('dailyBrief.titleFor', { date })}
          </h2>
        )}
      />
    </div>
  );
}
