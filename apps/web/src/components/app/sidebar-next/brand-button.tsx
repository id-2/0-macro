import { useAnalytics } from '@app/lib/analytics/analytics-context';
import { t } from '@app/lib/i18n';
import { globalSplitManager } from '@app/signal/splitLayout';
import { navigateToSidebarView } from '@components/app/app-sidebar/sidebar';
import { useSplitLayout } from '@components/app/split-layout/layout';
import { RoxLiveMark } from '@core/component/RoxLiveMark';
import { roxOverview } from '@core/rox-activity';
import { roxStageLabel } from '@core/rox-activity/label';
import { Button } from '@ui';

/**
 * The Rox mark at the head of the navigation. It shows what Rox is doing
 * across all sessions and opens Home, like a product's logo does on the web.
 */
export const BrandButton = (props: { placement: 'left' | 'top' }) => {
  const analytics = useAnalytics();
  const layout = useSplitLayout();

  const status = () => {
    const view = roxOverview();
    const stage = roxStageLabel(view.stage);
    if (view.active + view.approvals + view.errors + view.queued < 2)
      return stage;
    return t('nav.roxCounts', {
      stage,
      active: view.active,
      approvals: view.approvals,
      errors: view.errors,
      queued: view.queued,
    });
  };

  const openHome = (event: MouseEvent) => {
    analytics.track('sidebar_click', { view: 'home', source: 'logo' });
    navigateToSidebarView({
      viewId: 'home',
      shiftKey: event.shiftKey,
      openWithSplit: layout.openWithSplit,
      referredFrom: 'sidebar',
    });
    globalSplitManager()?.returnFocus();
  };

  return (
    <Button
      aria-label={t('nav.roxHome')}
      aria-description={status()}
      variant="ghost"
      size="icon-md"
      class="size-10 shrink-0 cursor-default rounded-xl"
      tooltip={{
        content: t('nav.roxNav', { action: t('nav.roxHome'), stage: status() }),
        placement: props.placement === 'top' ? 'bottom' : 'right',
      }}
      draggable={false}
      data-sidebar-next-item="brand"
      onClick={openHome}
    >
      <RoxLiveMark size={28} />
    </Button>
  );
};
