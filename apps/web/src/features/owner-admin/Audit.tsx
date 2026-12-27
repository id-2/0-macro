import { createMemo, createSignal, For, Show } from 'solid-js';
import type { OwnerAuditEvent, OwnerAuditFilter, OwnerReason } from './client';
import {
  fromLocalInput,
  MomentInput,
  ReasonSelect,
  toLocalInput,
} from './controls';
import { groupJournal, type JournalEntry } from './journal';
import {
  AUDIT_ACTION_OPTIONS,
  auditActionName,
  auditOutcomeName,
  reasonName,
} from './labels';
import {
  type CommandDraft,
  CommandRunner,
  OwnerEmpty,
  OwnerErrorView,
  OwnerLoading,
  OwnerUnknown,
  useOwnerAdmin,
  useOwnerQuery,
} from './OwnerAdmin';
import { formatDateTime, OwnerSource, OwnerTime } from './present';

const PAGE_SIZE = 100;
/** The most events the server puts into one export. */
const EXPORT_LIMIT = 500;

type AuditPage = { events: OwnerAuditEvent[]; next_before: number | null };

/**
 * Audit journal: one row per operation with its raw events inside. Exports are
 * issued and revoked through the same check and confirmation as any change.
 */
export function Audit() {
  const owner = useOwnerAdmin();
  const [action, setAction] = createSignal('');
  const [from, setFrom] = createSignal('');
  const [until, setUntil] = createSignal('');
  const [older, setOlder] = createSignal<AuditPage[]>([]);
  const [loadingMore, setLoadingMore] = createSignal(false);
  const [moreFailed, setMoreFailed] = createSignal(false);
  const [reason, setReason] = createSignal<OwnerReason>('security_review');

  const scope = createMemo<OwnerAuditFilter>(() => {
    const start = fromLocalInput(from());
    const end = fromLocalInput(until());
    return {
      ...(action() ? { action: action() } : {}),
      ...(start ? { from: start } : {}),
      ...(end ? { until: end } : {}),
    };
  });
  const invalidRange = () => {
    const { from: start, until: end } = scope();
    return !!start && !!end && start >= end;
  };

  const head = useOwnerQuery<AuditPage>(
    () => (invalidRange() ? undefined : `audit:${JSON.stringify(scope())}`),
    (ctx) => owner.client().fetchAudit(ctx, { ...scope(), limit: PAGE_SIZE })
  );
  const pages = createMemo(() => {
    const first = head.data();
    return first ? [first, ...older()] : [];
  });
  const entries = createMemo(() =>
    groupJournal(pages().flatMap((page) => page.events))
  );
  const nextBefore = () => pages().at(-1)?.next_before ?? null;

  const restart = () => {
    setOlder([]);
    setMoreFailed(false);
  };
  const refresh = () => {
    restart();
    head.refetch();
  };

  const loadMore = async () => {
    const cursor = nextBefore();
    if (cursor === null || loadingMore()) return;
    const asked = scope();
    const request = owner.beginRequest();
    setLoadingMore(true);
    setMoreFailed(false);
    const isStale = () =>
      request.context.signal.aborted ||
      owner.epoch() !== request.epoch ||
      scope() !== asked;
    try {
      const page = await owner.client().fetchAudit(request.context, {
        ...asked,
        limit: PAGE_SIZE,
        before_id: cursor,
      });
      if (!isStale()) setOlder((current) => [...current, page]);
    } catch {
      if (!isStale()) setMoreFailed(true);
    } finally {
      request.finish();
      setLoadingMore(false);
    }
  };

  const exportDraft = createMemo<CommandDraft>(() => ({
    label: 'Выпустить выгрузку журнала',
    supported: !invalidRange(),
    unsupportedReason: 'Конец периода раньше начала',
    command: {
      command_id: '',
      reason: reason(),
      action: {
        kind: 'issue_audit_export',
        filter: { ...scope(), limit: EXPORT_LIMIT },
      },
    },
  }));
  const exportScope = () => {
    const { from: start, until: end, action: only } = scope();
    const when = [
      start && `с ${formatDateTime(start, owner.timezone())}`,
      end && `до ${formatDateTime(end, owner.timezone())}`,
    ].filter(Boolean);
    return [
      only ? `действие «${auditActionName(only)}»` : 'все действия',
      when.length > 0 ? when.join(' ') : 'за всё время',
      `не больше ${EXPORT_LIMIT} последних событий`,
    ].join(', ');
  };

  return (
    <section aria-label="Журнал" class="owner-section owner-stack">
      <h2>Журнал</h2>
      <p class="owner-note">
        Каждая строка показывает одну операцию целиком: проверку, применение и
        итог. Записи нельзя изменить или удалить.
      </p>
      <div class="owner-form owner-form-grid">
        <label>
          Действие
          <select
            aria-label="Действие"
            value={action()}
            onChange={(event) => {
              setAction(event.currentTarget.value);
              restart();
            }}
          >
            <option value="">Все</option>
            <For each={AUDIT_ACTION_OPTIONS}>
              {([name, label]) => <option value={name}>{label}</option>}
            </For>
          </select>
        </label>
        <MomentInput
          label="Начало"
          value={from()}
          onChange={(next) => {
            setFrom(next);
            restart();
          }}
        />
        <MomentInput
          label="Конец"
          value={until()}
          onChange={(next) => {
            setUntil(next);
            restart();
          }}
        />
      </div>
      <Show when={invalidRange()}>
        <p role="alert" class="owner-status owner-status-error">
          Конец периода раньше начала.
        </p>
      </Show>
      <div class="owner-row-actions">
        <button
          type="button"
          class="owner-btn"
          onClick={() => {
            setFrom(toLocalInput(new Date(Date.now() - 24 * 3600 * 1000)));
            setUntil('');
            restart();
          }}
        >
          Последние сутки
        </button>
        <button type="button" class="owner-btn" onClick={refresh}>
          Обновить
        </button>
      </div>
      <details class="owner-card">
        <summary>Выгрузить журнал</summary>
        <p>В выгрузку войдёт: {exportScope()}.</p>
        <p class="owner-note">
          Выгрузка создаётся на сервере и доступна только владельцу. Её можно
          отозвать в этом журнале. Чтобы выгрузить более ранние события, задайте
          конец периода.
        </p>
        <div class="owner-form owner-form-grid">
          <ReasonSelect value={reason()} onChange={setReason} />
        </div>
        <CommandRunner draft={exportDraft} onApplied={refresh} />
      </details>
      <Show
        when={!head.loading()}
        fallback={<OwnerLoading label="Загружаю журнал…" />}
      >
        <Show
          when={!head.error()}
          fallback={<OwnerErrorView error={head.error()!} onRetry={refresh} />}
        >
          <Show
            when={entries().length > 0}
            fallback={<OwnerEmpty label="По этим условиям записей нет" />}
          >
            <div class="owner-stack">
              <For each={entries()}>
                {(entry) => <JournalRow entry={entry} onChanged={refresh} />}
              </For>
            </div>
          </Show>
          <Show when={moreFailed()}>
            <p role="alert" class="owner-status owner-status-error">
              Более ранние записи не загрузились. Попробуйте ещё раз.
            </p>
          </Show>
          <Show when={nextBefore() !== null}>
            <div class="owner-row-actions">
              <button
                type="button"
                class="owner-btn"
                disabled={loadingMore()}
                onClick={loadMore}
              >
                {loadingMore() ? 'Загружаю…' : 'Загрузить более ранние'}
              </button>
            </div>
          </Show>
        </Show>
      </Show>
    </section>
  );
}

const GOOD_OUTCOMES = ['applied', 'allowed', 'replayed'];

function JournalRow(props: { entry: JournalEntry; onChanged: () => void }) {
  const entry = () => props.entry;
  const exportId = () =>
    entry().action === 'issue_audit_export' ? entry().commandId : undefined;
  const checkedOnly = () =>
    entry().commandId !== undefined &&
    entry().events.every((event) => event.operation === 'preview');
  return (
    <details class="owner-card">
      <summary>
        <strong>{auditActionName(entry().action)}</strong>{' '}
        <span
          class="owner-badge"
          classList={{
            'owner-badge-ok': GOOD_OUTCOMES.includes(entry().outcome),
            'owner-badge-warn': !GOOD_OUTCOMES.includes(entry().outcome),
          }}
        >
          {checkedOnly()
            ? 'Проверено, не применялось'
            : auditOutcomeName(entry().outcome)}
        </span>{' '}
        <span class="owner-note">
          <OwnerTime value={entry().at} />
        </span>
      </summary>
      <dl class="owner-kv">
        <Show when={entry().reason}>
          {(reason) => (
            <div>
              <dt>Основание</dt>
              <dd>{reasonName(reason())}</dd>
            </div>
          )}
        </Show>
        <div>
          <dt>Кто</dt>
          <dd>
            <Show
              when={entry().actor}
              fallback={<OwnerUnknown label="Вход не подтверждён" />}
            >
              {(actor) => <code>{actor()}</code>}
            </Show>
          </dd>
        </div>
        <Show when={entry().target}>
          {(target) => (
            <div>
              <dt>Над чем</dt>
              <dd>
                <code>{target()}</code>
              </dd>
            </div>
          )}
        </Show>
      </dl>
      <div class="owner-table-scroll">
        <table class="owner-table">
          <thead>
            <tr>
              <th>Шаг</th>
              <th>Итог</th>
              <th>Время</th>
            </tr>
          </thead>
          <tbody>
            <For each={entry().events}>
              {(event) => (
                <tr>
                  <td>
                    {auditActionName(event.operation)}
                    <OwnerSource value={`${event.event_id} ${event.phase}`} />
                  </td>
                  <td>
                    {auditOutcomeName(event.outcome)}
                    <OwnerSource value={event.outcome} />
                  </td>
                  <td>
                    <OwnerTime value={event.occurred_at} />
                  </td>
                </tr>
              )}
            </For>
          </tbody>
        </table>
      </div>
      <Show when={exportId()}>
        {(id) => <RevokeExport exportId={id()} onChanged={props.onChanged} />}
      </Show>
      <details class="owner-note">
        <summary>Исходные события</summary>
        <pre class="owner-raw">{JSON.stringify(entry().events, null, 2)}</pre>
      </details>
    </details>
  );
}

function RevokeExport(props: { exportId: string; onChanged: () => void }) {
  const draft = createMemo<CommandDraft>(() => ({
    label: 'Отозвать выгрузку',
    supported: true,
    command: {
      command_id: '',
      reason: 'security_review',
      action: { kind: 'revoke_export', export_id: props.exportId },
    },
  }));
  return <CommandRunner draft={draft} onApplied={props.onChanged} compact />;
}
