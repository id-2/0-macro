import { t } from '@app/lib/i18n';
import { CrmRecordSkeleton } from './components/record-skeleton';

/* Block loading skeletons: blocks reach CRM through root entry points. */

export function CompanyBlockSkeleton() {
  return <CrmRecordSkeleton label={t('crmExtra.loadingCompany')} />;
}

export function ContactBlockSkeleton() {
  return <CrmRecordSkeleton label={t('crmExtra.loadingContact')} />;
}
