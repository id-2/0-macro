import { ViewSkeleton } from '@app/components/view-shell/ViewSkeleton';
import { t } from '@app/lib/i18n';
import { CrmListSkeleton } from './components/list-state';

/** Customers while its code loads: the CRM sidebar and the companies list. */
export function CrmViewSkeleton() {
  return (
    <ViewSkeleton.Root asidePreferenceKey="crm" main={{ min: 320 }}>
      <ViewSkeleton.Sidebar
        title={t('nav.customers')}
        createLabel={t('crmExtra.new')}
      />
      <ViewSkeleton.Main
        title={t('crmExtra.companies')}
        controls={[2, t('crmExtra.people'), `+ ${t('crmExtra.new')} ⌄`, 1]}
        searchPlaceholder={t('crmExtra.searchCompanies')}
      >
        <CrmListSkeleton label={t('crmExtra.loadingCompanies')} count={10} />
      </ViewSkeleton.Main>
    </ViewSkeleton.Root>
  );
}
