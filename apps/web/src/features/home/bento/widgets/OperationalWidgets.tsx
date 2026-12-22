import { For, type JSX, Show } from 'solid-js';

export type DenseWidgetItem = {
  id?: string;
  label: string;
  detail?: string;
  badge?: string;
  onClick?: () => void;
};

function DenseWidgetShell(props: {
  testId: string;
  title: string;
  meta?: string;
  onOpen?: () => void;
  children: JSX.Element;
}) {
  return (
    <section
      data-testid={props.testId}
      class="flex h-full flex-col rounded-xl border border-edge-muted/70 bg-surface p-3"
    >
      <div class="mb-2 flex items-center justify-between gap-2">
        <h2 class="truncate text-[12px] font-semibold tracking-tight text-ink">
          {props.title}
        </h2>
        <div class="flex shrink-0 items-center gap-2">
          {props.meta ? (
            <span class="text-[10px] tabular-nums text-ink-extra-muted">
              {props.meta}
            </span>
          ) : null}
          {props.onOpen ? (
            <button
              type="button"
              onClick={() => props.onOpen?.()}
              class="rounded px-1.5 py-0.5 text-[10px] font-medium text-ink-muted transition-colors hover:bg-hover hover:text-ink"
            >
              Открыть →
            </button>
          ) : null}
        </div>
      </div>
      <div class="flex flex-1 flex-col divide-y divide-edge-muted/45">
        {props.children}
      </div>
    </section>
  );
}

function DenseRow(props: DenseWidgetItem) {
  const content = (
    <>
      <span class="min-w-0 flex-1 truncate text-[11px] text-ink">
        {props.label}
      </span>
      {props.badge ? (
        <span class="shrink-0 rounded bg-hover px-1.5 py-px text-[9px] font-medium text-ink-muted">
          {props.badge}
        </span>
      ) : null}
      {props.detail ? (
        <span class="shrink-0 text-[10px] tabular-nums text-ink-extra-muted">
          {props.detail}
        </span>
      ) : null}
    </>
  );

  return (
    <Show
      when={props.onClick}
      fallback={
        <div class="flex items-center justify-between gap-2 py-1">
          {content}
        </div>
      }
    >
      <button
        type="button"
        onClick={() => props.onClick?.()}
        class="flex w-full items-center justify-between gap-2 rounded px-1 py-1 text-left transition-colors hover:bg-hover/60"
      >
        {content}
      </button>
    </Show>
  );
}

function DenseWidgetBody(props: {
  items: DenseWidgetItem[];
  emptyLabel?: string;
}) {
  return (
    <Show
      when={props.items.length > 0}
      fallback={
        <div class="flex flex-1 items-center py-2 text-[11px] text-ink-extra-muted">
          {props.emptyLabel ?? 'Пока нет данных'}
        </div>
      }
    >
      <For each={props.items}>{(item) => <DenseRow {...item} />}</For>
    </Show>
  );
}

export type OperationalWidgetProps = {
  items?: DenseWidgetItem[];
  meta?: string;
  emptyLabel?: string;
  onOpen?: () => void;
};

const DEFAULT_DRIVE_ITEMS: DenseWidgetItem[] = [
  { label: 'Q1 Product Spec.pdf', detail: '2.4 МБ', badge: 'PDF' },
  { label: 'Дизайн-система Bento v4', detail: '14м', badge: 'Док' },
  { label: 'Финансовая модель 2027', detail: '2ч', badge: 'Таблица' },
  { label: 'Запись демо-сессии', detail: 'вчера', badge: 'Видео' },
];

export function DrivePinnedWidget(props: OperationalWidgetProps) {
  const items = () => props.items ?? DEFAULT_DRIVE_ITEMS;
  const meta = () =>
    props.meta ??
    (props.items !== undefined ? String(props.items.length) : '4');
  return (
    <DenseWidgetShell
      testId="drive-pinned-widget"
      title="Диск · закреплённые"
      meta={meta()}
      onOpen={props.onOpen}
    >
      <DenseWidgetBody
        items={items()}
        emptyLabel={props.emptyLabel ?? 'Нет документов'}
      />
    </DenseWidgetShell>
  );
}

const DEFAULT_TEAM_CHAT_ITEMS: DenseWidgetItem[] = [
  { label: '#product-design', detail: '2м', badge: '3' },
  { label: '#engineering', detail: '11м', badge: '7' },
  { label: 'Анна Соколова', detail: '25м' },
  { label: '#release-ops', detail: '1ч' },
];

export function TeamChatsWidget(props: OperationalWidgetProps) {
  const items = () => props.items ?? DEFAULT_TEAM_CHAT_ITEMS;
  const meta = () =>
    props.meta ??
    (props.items !== undefined ? String(props.items.length) : '10 нов.');
  return (
    <DenseWidgetShell
      testId="team-chats-widget"
      title="Чаты команды"
      meta={meta()}
      onOpen={props.onOpen}
    >
      <DenseWidgetBody
        items={items()}
        emptyLabel={props.emptyLabel ?? 'Нет чатов'}
      />
    </DenseWidgetShell>
  );
}

const DEFAULT_TASK_ITEMS: DenseWidgetItem[] = [
  {
    label: 'Проверить адаптивность Home Bento',
    detail: 'сегодня',
    badge: 'P1',
  },
  { label: 'Финализировать шорткаты macOS', detail: 'сегодня', badge: 'P2' },
  { label: 'Отправить апдейт по релизу', detail: 'завтра' },
  { label: 'Согласовать превью видеоуроков', detail: 'чт' },
];

export function MyTasksWidget(props: OperationalWidgetProps) {
  const items = () => props.items ?? DEFAULT_TASK_ITEMS;
  const meta = () =>
    props.meta ??
    (props.items !== undefined ? String(props.items.length) : '4');
  return (
    <DenseWidgetShell
      testId="my-tasks-widget"
      title="Мои задачи"
      meta={meta()}
      onOpen={props.onOpen}
    >
      <DenseWidgetBody
        items={items()}
        emptyLabel={props.emptyLabel ?? 'Нет задач'}
      />
    </DenseWidgetShell>
  );
}

const DEFAULT_AGENTS_MAIL_ITEMS: DenseWidgetItem[] = [
  { label: 'Rox R1 Max · триаж входящих', detail: '12 писем', badge: 'OK' },
  { label: 'Агент дайджеста · отчёт готов', detail: '09:00', badge: 'Нов.' },
  { label: 'Входящее от партнёров', detail: '1ч' },
  { label: 'Мониторинг CI · все проверки зелёные', detail: '3м' },
];

export function AgentsMailWidget(props: OperationalWidgetProps) {
  const items = () => props.items ?? DEFAULT_AGENTS_MAIL_ITEMS;
  const meta = () =>
    props.meta ??
    (props.items !== undefined ? String(props.items.length) : '3 актив.');
  return (
    <DenseWidgetShell
      testId="agents-mail-widget"
      title="Агенты и почта"
      meta={meta()}
      onOpen={props.onOpen}
    >
      <DenseWidgetBody
        items={items()}
        emptyLabel={props.emptyLabel ?? 'Нет активных сессий'}
      />
    </DenseWidgetShell>
  );
}

const DEFAULT_PINNED_BASE_ITEMS: DenseWidgetItem[] = [
  { label: 'Роадмап Q1 2027', detail: '148 записей' },
  { label: 'База знаний команды', detail: '62 стр.' },
  { label: 'Реестр экспериментов', detail: '24 актив.' },
];

export function PinnedBasesWidget(props: OperationalWidgetProps) {
  const items = () => props.items ?? DEFAULT_PINNED_BASE_ITEMS;
  const meta = () =>
    props.meta ??
    (props.items !== undefined ? String(props.items.length) : '3');
  return (
    <DenseWidgetShell
      testId="pinned-bases-widget"
      title="Закреплённые базы"
      meta={meta()}
      onOpen={props.onOpen}
    >
      <DenseWidgetBody
        items={items()}
        emptyLabel={props.emptyLabel ?? 'Нет баз данных'}
      />
    </DenseWidgetShell>
  );
}

const DEFAULT_PR_REVIEW_ITEMS: DenseWidgetItem[] = [
  { label: 'feat(home): bento v4 layout', detail: 'CI pass', badge: '#412' },
  {
    label: 'fix(nav): compact density preset',
    detail: 'ждет ревью',
    badge: '#409',
  },
  {
    label: 'docs(shortcuts): update kbd map',
    detail: 'одобрен',
    badge: '#405',
  },
];

export function PrReviewsWidget(props: OperationalWidgetProps) {
  const items = () => props.items ?? DEFAULT_PR_REVIEW_ITEMS;
  const meta = () =>
    props.meta ??
    (props.items !== undefined ? String(props.items.length) : '3');
  return (
    <DenseWidgetShell
      testId="pr-reviews-widget"
      title="Ревью PR"
      meta={meta()}
      onOpen={props.onOpen}
    >
      <DenseWidgetBody
        items={items()}
        emptyLabel={props.emptyLabel ?? 'Нет открытых ревью'}
      />
    </DenseWidgetShell>
  );
}

const DEFAULT_CRM_ITEMS: DenseWidgetItem[] = [
  { label: 'Enterprise · 4 сделки', detail: '€84k', badge: 'Переговоры' },
  { label: 'Growth · 11 сделок', detail: '€42k', badge: 'Демо' },
  { label: 'Inbound · 19 лидов', detail: '+6 за день' },
];

export function CrmPipelineWidget(props: OperationalWidgetProps) {
  const items = () => props.items ?? DEFAULT_CRM_ITEMS;
  const meta = () =>
    props.meta ??
    (props.items !== undefined ? String(props.items.length) : '€126k');
  return (
    <DenseWidgetShell
      testId="crm-pipeline-widget"
      title="Воронка CRM"
      meta={meta()}
      onOpen={props.onOpen}
    >
      <DenseWidgetBody
        items={items()}
        emptyLabel={props.emptyLabel ?? 'Нет сделок'}
      />
    </DenseWidgetShell>
  );
}

const DEFAULT_PASSWORD_ITEMS: DenseWidgetItem[] = [
  { label: 'GitHub Org Admin', detail: '2FA · 18с' },
  { label: 'Cloudflare Production', detail: 'ключ' },
  { label: 'Linear Workspace', detail: 'SSO' },
];

export function PasswordsQuickWidget(props: OperationalWidgetProps) {
  const items = () => props.items ?? DEFAULT_PASSWORD_ITEMS;
  const meta = () => props.meta ?? 'Сейф';
  return (
    <DenseWidgetShell
      testId="passwords-quick-widget"
      title="Пароли"
      meta={meta()}
      onOpen={props.onOpen}
    >
      <DenseWidgetBody
        items={items()}
        emptyLabel={props.emptyLabel ?? 'Нет записей'}
      />
    </DenseWidgetShell>
  );
}

const DEFAULT_TODAY_CALENDAR_ITEMS: DenseWidgetItem[] = [
  { label: 'Стендап продукта', detail: '11:00' },
  { label: 'Дизайн-ревью Bento v4', detail: '14:30' },
  { label: 'Демо · Rox R1 Max', detail: '18:00', badge: 'Live' },
];

export function TodayCalendarWidget(props: OperationalWidgetProps) {
  const items = () => props.items ?? DEFAULT_TODAY_CALENDAR_ITEMS;
  const meta = () =>
    props.meta ??
    (props.items !== undefined ? String(props.items.length) : '3');
  return (
    <DenseWidgetShell
      testId="today-calendar-widget"
      title="Календарь на сегодня"
      meta={meta()}
      onOpen={props.onOpen}
    >
      <DenseWidgetBody
        items={items()}
        emptyLabel={props.emptyLabel ?? 'На сегодня встреч нет'}
      />
    </DenseWidgetShell>
  );
}
