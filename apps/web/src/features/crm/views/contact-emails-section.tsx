import { t } from '@app/lib/i18n';
import EmptyStateEmailGraphic from '@design/empty-state-email.svg';
import { Tabs } from '@ui';
import { createSignal, Match, Switch } from 'solid-js';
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
import type { CrmContact as CrmContactResponse } from '../core/contact';
import { RecordItemList } from './record-item-list';
import { readableMail, useContactMail } from './record-mail';
import { useContactEmailsQuery } from './use-crm';

export function ContactEmailsSection(props: { contact?: CrmContactResponse }) {
  const email = () => props.contact?.email ?? undefined;
  // The list covers every address; a new email goes to the primary.
  const mail = useContactMail(() => props.contact);
  const [search, setSearch] = createSignal('');
  const crm = useCrmContext();
  const [view, setView] = createSignal<EmailView>('team');
  const [signalView, setSignalView] = createSignal<EmailSignalView>('all');
  const emailsQuery = readableMail(
    useContactEmailsQuery(mail.addresses, view, signalView),
    mail.block
  );

  const emptyTitle = () => {
    const signal = signalView() === 'signal';
    if (view() === 'me')
      return signal
        ? t('crmExtra.noSignalContactMe')
        : t('crmExtra.noEmailsContactMe');
    return signal
      ? t('crmExtra.noSignalContact')
      : t('crmExtra.noEmailsContact');
  };

  return (
    <RecordSection
      title={t('crmExtra.emails')}
      search={search()}
      onSearchChange={setSearch}
      createAction={{
        label: t('crmExtra.newEmail'),
        onClick: () => crm.openEmailComposer(email()),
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
        pending={!props.contact || mail.checking()}
        onClearSearch={() => setSearch('')}
        emptyContent={
          <Switch
            fallback={
              <CrmListEmpty
                graphic={EmptyStateEmailGraphic}
                title={emptyTitle()}
                description={t('crmExtra.emailThisContact')}
                action={{
                  label: t('crmExtra.newEmail'),
                  onClick: () => crm.openEmailComposer(email()),
                }}
              />
            }
          >
            <Match when={mail.block() === 'archived'}>
              <CrmListEmpty
                graphic={EmptyStateEmailGraphic}
                title={t('crmExtra.emailsArchivedPerson')}
              />
            </Match>
            <Match when={mail.block() === 'syncOff'}>
              <CrmListEmpty
                graphic={EmptyStateEmailGraphic}
                title={t('crmExtra.emailSyncOffPerson')}
              />
            </Match>
          </Switch>
        }
      />
    </RecordSection>
  );
}
