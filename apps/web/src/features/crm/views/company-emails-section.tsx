import { t } from '@app/lib/i18n';
import EmptyStateEmailGraphic from '@design/empty-state-email.svg';
import type { CrmCompanyEntity } from '@entity';
import { Tabs } from '@ui';
import { createSignal } from 'solid-js';
import { CrmListEmpty } from '../components/list-state';
import {
  RecordSection,
  RecordSectionFilters,
} from '../components/record-section';
import { useCrmContext } from '../context/crm-context';
import type {
  CrmEmailSignal as EmailSignalView,
  CrmEmailScope as EmailView,
} from '../context/crm-sources';
import { RecordItemList } from './record-item-list';
import { readableMail, useCompanyMail } from './record-mail';
import { useCompanyEmailsQuery } from './use-crm';

export function CompanyEmailsSection(props: { company?: CrmCompanyEntity }) {
  const mail = useCompanyMail(() => props.company);
  const [search, setSearch] = createSignal('');
  const crm = useCrmContext();
  const [view, setView] = createSignal<EmailView>('team');
  const [signalView, setSignalView] = createSignal<EmailSignalView>('all');
  const emailsQuery = readableMail(
    useCompanyEmailsQuery(mail.domains, view, signalView),
    mail.block
  );

  const emptyMessage = () => {
    if (mail.block() === 'archived') return t('crmExtra.emailsArchivedCompany');
    const signal = signalView() === 'signal';
    if (view() === 'me')
      return signal
        ? t('crmExtra.noSignalCompanyMe')
        : t('crmExtra.noEmailsCompanyMe');
    if (props.company?.emailSync === false) {
      return t('crmExtra.emailSyncOffCompany');
    }
    return signal
      ? t('crmExtra.noSignalCompany')
      : t('crmExtra.noEmailsCompany');
  };

  return (
    <RecordSection
      title={t('crmExtra.emails')}
      search={search()}
      onSearchChange={setSearch}
      createAction={{
        label: t('crmExtra.newEmail'),
        disabled: props.company?.emailSync === false,
        onClick: () => crm.openEmailComposer(),
      }}
      actions={
        <RecordSectionFilters
          activeCount={
            Number(signalView() !== 'all') + Number(view() !== 'team')
          }
          onClear={() => {
            setSignalView('all');
            setView('team');
          }}
        >
          <Tabs
            aria-label={t('crmExtra.emailImportance')}
            size="sm"
            touch="inset"
            options={[
              { value: 'signal', label: t('crmExtra.signal') },
              { value: 'all', label: t('crmExtra.all') },
            ]}
            value={signalView()}
            onChange={setSignalView}
          />
          <Tabs
            aria-label={t('crmExtra.emailInboxes')}
            size="sm"
            touch="inset"
            options={[
              { value: 'team', label: t('crmExtra.team') },
              { value: 'me', label: t('crmExtra.me') },
            ]}
            value={view()}
            onChange={setView}
          />
        </RecordSectionFilters>
      }
    >
      <RecordItemList
        source={emailsQuery}
        search={mail.block() ? undefined : search()}
        pending={!props.company}
        onClearSearch={() => setSearch('')}
        emptyContent={
          <CrmListEmpty
            graphic={EmptyStateEmailGraphic}
            title={emptyMessage()}
            description={
              mail.block()
                ? undefined
                : "Conversations with this company's email domains will appear here."
            }
            action={
              props.company?.emailSync === false
                ? undefined
                : {
                    label: t('crmExtra.newEmail'),
                    onClick: () => crm.openEmailComposer(),
                  }
            }
          />
        }
      />
    </RecordSection>
  );
}
