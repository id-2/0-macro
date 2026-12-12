import { DOCS_BASE } from '@app/constants/docs-links';
import { interfaceLanguage } from '@app/lib/i18n';
import { type useAddInboxFlow, useEmailLinksStatus } from '@core/email-link';
import { fireAndForget } from '@core/util/fireAndForget';
import EmptyStateInboxTrayGraphic from '@design/empty-state-inbox-tray.svg';
import EmptyStateNoFilterMatchGraphic from '@design/empty-state-no-filter-match.svg';
import EmptyStateNoSearchMatchGraphic from '@design/empty-state-no-search-match.svg';
import { EmptyStatePanel, FilteredHiddenBanner } from '@ui';
import { Match, Switch } from 'solid-js';
import { useHomeView } from '../home-view-context';

const tr = (ru: string, en: string) => (interfaceLanguage() === 'en' ? en : ru);

export function HomeEmptyState(props: {
  onConnect: ReturnType<typeof useAddInboxFlow>;
}) {
  const { state, setFacets } = useHomeView();
  const emailActive = useEmailLinksStatus();
  const searchText = () => state.search.trim();
  const hasActiveFilters = () =>
    Object.values(state.facets).some((optionIds) => optionIds.length > 0);
  const documentationLabel = () => tr('Документация', 'Documentation');

  return (
    <Switch>
      <Match when={searchText()}>
        {(search) => (
          <EmptyStatePanel
            centered
            graphic={EmptyStateNoSearchMatchGraphic}
            title={tr(
              `По запросу «${search()}» ничего не найдено`,
              `No results for "${search()}"`
            )}
            description={tr(
              'Ищите по сообщениям, документам, задачам и другим материалам. Попробуйте другой запрос или ослабьте фильтры.',
              'Search across messages, documents, tasks, and more. Try a different query or broaden your filters.'
            )}
            documentationUrl={`${DOCS_BASE}/product/search`}
            documentationLabel={documentationLabel()}
          />
        )}
      </Match>

      <Match when={hasActiveFilters()}>
        <EmptyStatePanel
          centered
          graphic={EmptyStateNoFilterMatchGraphic}
          title={tr(
            'Нет элементов по выбранным фильтрам',
            'No items matching the filters'
          )}
          description={tr(
            'Попробуйте изменить или сбросить фильтры, чтобы увидеть больше результатов.',
            'Try adjusting or clearing your filters to see more results.'
          )}
        >
          <FilteredHiddenBanner
            hasHiddenItems={false}
            onClearFilters={() => setFacets({})}
          />
        </EmptyStatePanel>
      </Match>

      <Match when={!emailActive()}>
        <EmptyStatePanel
          graphic={EmptyStateInboxTrayGraphic}
          title={tr('Добро пожаловать', 'Welcome home')}
          description={tr(
            'Здесь появятся ваши недавние документы, задачи и уведомления. Подключите почту, чтобы видеть и входящие письма.',
            'Your recent work and notifications will appear here. Connect email to include your inbox, too.'
          )}
          primaryAction={{
            label: tr('Подключить почту', 'Connect email'),
            onClick: () => fireAndForget(props.onConnect(), 'add-inbox'),
          }}
          documentationUrl={`${DOCS_BASE}/product/home`}
          documentationLabel={documentationLabel()}
        />
      </Match>

      <Match when={state.tab === 'noise'}>
        <EmptyStatePanel
          graphic={EmptyStateInboxTrayGraphic}
          title={tr('Нет второстепенных уведомлений', 'No noise')}
          description={
            interfaceLanguage() === 'en' ? (
              <>
                Low-priority items like newsletters and notifications collect
                here.
                <br />
                Nothing to clear right now.
              </>
            ) : (
              <>
                Сюда попадают менее важные элементы, например рассылки и
                уведомления.
                <br />
                Сейчас здесь чисто.
              </>
            )
          }
          documentationUrl={`${DOCS_BASE}/product/home`}
          documentationLabel={documentationLabel()}
        />
      </Match>

      <Match when={true}>
        <EmptyStatePanel
          graphic={EmptyStateInboxTrayGraphic}
          title={tr('Пока нет активности', 'No activity yet')}
          description={tr(
            'Здесь появятся ваши недавние документы, отправленные письма, чаты с ИИ и уведомления.',
            'Your recent documents, sent emails, AI chats, and notifications will appear here.'
          )}
          documentationUrl={`${DOCS_BASE}/product/home`}
          documentationLabel={documentationLabel()}
        />
      </Match>
    </Switch>
  );
}
