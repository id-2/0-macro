import '../../../src/index.css';
import type {
  BriefItem,
  BriefSection,
  BriefSourceId,
} from '@app/features/daily-brief/core/brief';
import { BriefView } from '@app/features/daily-brief/views/brief-view';
import { macroLightTheme } from '@app/features/theme/themes/rox-light';
import { applyTheme } from '@app/features/theme/utils/themeUtils';
import { setInterfaceLanguage } from '@app/lib/i18n';
import { ToastRegion } from '@core/component/Toast/ToastRegion';
import { queryClient } from '@queries/client';
import { QueryClientProvider } from '@tanstack/solid-query';
import { type Accessor, createMemo, createSignal } from 'solid-js';
import { render } from 'solid-js/web';

const params = new URLSearchParams(window.location.search);
const scenario = params.get('case') ?? 'filled';
const NOW = new Date(2026, 11, 28, 9, 30);

const [opened, setOpened] = createSignal('');
const [fixed, setFixed] = createSignal(false);

const row = (
  source: BriefSourceId,
  title: string,
  reason: BriefItem['reason'],
  from?: string
): BriefItem => ({
  id: `${source}:${title}`,
  source,
  title,
  reason,
  from,
  open: () => setOpened(title),
});

const ITEMS: Partial<Record<BriefSourceId, BriefItem[]>> = {
  tasks: [
    row('tasks', 'Сдать отчёт', {
      kind: 'due_today',
      dueAt: new Date(2026, 11, 28).toISOString(),
    }),
    row('tasks', 'Согласовать смету', {
      kind: 'overdue',
      dueAt: new Date(2026, 11, 26).toISOString(),
      days: 2,
    }),
  ],
  mail: [
    row('mail', 'Договор на подпись', { kind: 'important' }, 'Мария Котова'),
  ],
  documents: Array.from({ length: 7 }, (_, index) =>
    row(
      'documents',
      `Документ ${index + 1} с очень длинным названием, которое не помещается в одну строку на узком экране телефона`,
      { kind: 'unread' }
    )
  ),
};

const statusOf = (source: BriefSourceId): BriefSection['status'] => {
  if (scenario === 'failed' && source !== 'documents' && !fixed()) {
    return 'error';
  }
  if (scenario === 'partly_failed' && source === 'mail' && !fixed()) {
    return 'error';
  }
  if (scenario === 'gaps' && source === 'mail') return 'no_access';
  if (scenario === 'gaps' && source === 'meetings') return 'not_connected';
  return 'ready';
};

const createSections = (sources: Accessor<readonly BriefSourceId[]>) =>
  createMemo(() =>
    sources().map(
      (source): BriefSection => ({
        source,
        status: statusOf(source),
        items:
          ['empty', 'partly_failed'].includes(scenario) ||
          statusOf(source) !== 'ready'
            ? []
            : (ITEMS[source] ?? []),
        hasMore: false,
        fetching: false,
        stale: scenario === 'partly_failed' && source === 'tasks' && !fixed(),
        retry: () => setFixed(true),
      })
    )
  );

setInterfaceLanguage('ru');
applyTheme(macroLightTheme.id);
render(
  () => (
    <QueryClientProvider client={queryClient}>
      <main class="p-4">
        <BriefView
          now={() => NOW}
          createSections={createSections}
          available={() => ['tasks', 'meetings', 'mail', 'documents']}
          onOpenSource={(source) => setOpened(`section ${source}`)}
          onConnect={(source) => setOpened(`connect ${source}`)}
          heading={(date) => <h1>{date}</h1>}
        />
        <output data-testid="opened">{opened()}</output>
      </main>
      <ToastRegion />
    </QueryClientProvider>
  ),
  document.getElementById('root')!
);
