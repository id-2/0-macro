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
  meta: string;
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
          <span class="text-[10px] tabular-nums text-ink-extra-muted">
            {props.meta}
          </span>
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
  emptyLabel: string;
}) {
  return (
    <Show
      when={props.items.length > 0}
      fallback={
        <div class="flex flex-1 items-center py-2 text-[11px] text-ink-extra-muted">
          {props.emptyLabel}
        </div>
      }
    >
      <For each={props.items}>{(item) => <DenseRow {...item} />}</For>
    </Show>
  );
}

export type OperationalWidgetProps = {
  items: DenseWidgetItem[];
  emptyLabel?: string;
  onOpen?: () => void;
};

export function DrivePinnedWidget(props: OperationalWidgetProps) {
  return (
    <DenseWidgetShell
      testId="drive-pinned-widget"
      title="Диск · недавние"
      meta={String(props.items.length)}
      onOpen={props.onOpen}
    >
      <DenseWidgetBody
        items={props.items}
        emptyLabel={props.emptyLabel ?? 'Нет документов'}
      />
    </DenseWidgetShell>
  );
}

export function TeamChatsWidget(props: OperationalWidgetProps) {
  return (
    <DenseWidgetShell
      testId="team-chats-widget"
      title="Чаты команды"
      meta={String(props.items.length)}
      onOpen={props.onOpen}
    >
      <DenseWidgetBody
        items={props.items}
        emptyLabel={props.emptyLabel ?? 'Нет чатов'}
      />
    </DenseWidgetShell>
  );
}

export function MyTasksWidget(props: OperationalWidgetProps) {
  return (
    <DenseWidgetShell
      testId="my-tasks-widget"
      title="Задачи · недавние"
      meta={String(props.items.length)}
      onOpen={props.onOpen}
    >
      <DenseWidgetBody
        items={props.items}
        emptyLabel={props.emptyLabel ?? 'Нет задач'}
      />
    </DenseWidgetShell>
  );
}

export function AgentsMailWidget(props: OperationalWidgetProps) {
  return (
    <DenseWidgetShell
      testId="agents-mail-widget"
      title="Агенты и почта"
      meta={String(props.items.length)}
      onOpen={props.onOpen}
    >
      <DenseWidgetBody
        items={props.items}
        emptyLabel={props.emptyLabel ?? 'Нет сессий и писем'}
      />
    </DenseWidgetShell>
  );
}

export function PinnedBasesWidget(props: OperationalWidgetProps) {
  return (
    <DenseWidgetShell
      testId="pinned-bases-widget"
      title="Базы · недавние"
      meta={String(props.items.length)}
      onOpen={props.onOpen}
    >
      <DenseWidgetBody
        items={props.items}
        emptyLabel={props.emptyLabel ?? 'Нет баз данных'}
      />
    </DenseWidgetShell>
  );
}

export function CrmPipelineWidget(props: OperationalWidgetProps) {
  return (
    <DenseWidgetShell
      testId="crm-pipeline-widget"
      title="CRM · недавние"
      meta={String(props.items.length)}
      onOpen={props.onOpen}
    >
      <DenseWidgetBody
        items={props.items}
        emptyLabel={props.emptyLabel ?? 'Нет компаний и контактов'}
      />
    </DenseWidgetShell>
  );
}

export function TodayCalendarWidget(props: OperationalWidgetProps) {
  return (
    <DenseWidgetShell
      testId="today-calendar-widget"
      title="Встречи и звонки · недавние"
      meta={String(props.items.length)}
      onOpen={props.onOpen}
    >
      <DenseWidgetBody
        items={props.items}
        emptyLabel={props.emptyLabel ?? 'Нет встреч и звонков'}
      />
    </DenseWidgetShell>
  );
}
