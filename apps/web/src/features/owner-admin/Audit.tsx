import { createMemo, createSignal, For, Show } from 'solid-js';
import type { OwnerAuditEvent, OwnerAuditFilter, OwnerReason } from './client';
import {
  type CommandDraft,
  CommandRunner,
  formatUnknown,
  OwnerEmpty,
  OwnerErrorView,
  OwnerLoading,
  useOwnerAdmin,
  useOwnerQuery,
} from './OwnerAdmin';

const ACTIONS = [
  'session',
  'audit',
  'preview',
  'execute',
  'download',
  'issue_audit_export',
  'revoke_export',
  'revoke_owner',
  'read',
  'directory',
  'membership',
  'policy',
  'services',
  'capacity',
  'supply',
  'allocations',
  'team_limits',
  'admins',
  'feed',
];

/**
 * Audit journal (U7 read side). Pagination follows `next_before`; exports are
 * issued and revoked through the same preview/confirm boundary as changes.
 */
export function Audit() {
  const owner = useOwnerAdmin();
  const [action, setAction] = createSignal('');
  const [from, setFrom] = createSignal('');
  const [until, setUntil] = createSignal('');
  const [pages, setPages] = createSignal<OwnerAuditEvent[][]>([]);
  const [nextBefore, setNextBefore] = createSignal<number | null>(null);
  const [reason, setReason] = createSignal<OwnerReason>('security_review');

  const filter = createMemo<OwnerAuditFilter>(() => ({
    ...(action() ? { action: action() } : {}),
    ...(from().trim() ? { from: from().trim() } : {}),
    ...(until().trim() ? { until: until().trim() } : {}),
    limit: 100,
  }));

  const head = useOwnerQuery<{
    events: OwnerAuditEvent[];
    next_before: number | null;
  }>(
    () => `audit:${JSON.stringify(filter())}`,
    (ctx) => owner.client().fetchAudit(ctx, filter())
  );

  const events = createMemo(() => {
    const first = head.data()?.events ?? [];
    return [...pages().flat(), ...first];
  });

  const loadMore = () => {
    const cursor = head.data()?.next_before ?? nextBefore();
    if (cursor === null || cursor === undefined) return;
    const epochAtStart = owner.epoch();
    const request = owner.beginRequest();
    const token = owner.csrf();
    if (!token) return;
    owner
      .client()
      .fetchAudit(request.context, { ...filter(), before_id: cursor })
      .then((page) => {
        if (request.context.signal.aborted || owner.epoch() !== epochAtStart)
          return;
        setPages((current) => [...current, page.events]);
        setNextBefore(page.next_before);
      })
      .catch(() => undefined)
      .finally(() => request.finish());
  };

  const resetPaging = () => {
    setPages([]);
    setNextBefore(null);
    head.refetch();
  };

  const exportDraft = createMemo<CommandDraft>(() => ({
    label: 'Выпустить выгрузку журнала',
    supported: true,
    command: {
      command_id: '',
      reason: reason(),
      action: { kind: 'issue_audit_export', filter: filter() },
    },
  }));

  return (
    <section aria-label="Журнал" class="owner-section">
      <h2>Журнал</h2>
      <div class="owner-form">
        <label>
          Действие
          <select
            aria-label="Действие"
            value={action()}
            onChange={(event) => {
              setAction(event.currentTarget.value);
              resetPaging();
            }}
          >
            <option value="">все</option>
            <For each={ACTIONS}>
              {(name) => <option value={name}>{name}</option>}
            </For>
          </select>
        </label>
        <label>
          С (ISO)
          <input
            aria-label="Начало"
            value={from()}
            onInput={(event) => {
              setFrom(event.currentTarget.value);
            }}
          />
        </label>
        <label>
          По (ISO)
          <input
            aria-label="Конец"
            value={until()}
            onInput={(event) => {
              setUntil(event.currentTarget.value);
            }}
          />
        </label>
        <div class="owner-row-actions">
          <button type="button" class="owner-btn" onClick={resetPaging}>
            Применить фильтры
          </button>
        </div>
        <label>
          Основание для выгрузки
          <select
            aria-label="Основание для выгрузки"
            value={reason()}
            onChange={(event) =>
              setReason(event.currentTarget.value as OwnerReason)
            }
          >
            <option value="security_review">security_review</option>
            <option value="incident_response">incident_response</option>
            <option value="access_review">access_review</option>
            <option value="privacy_request">privacy_request</option>
          </select>
        </label>
      </div>
      <CommandRunner draft={exportDraft} onApplied={resetPaging} />
      <Show
        when={!head.loading()}
        fallback={<OwnerLoading label="Загружаю журнал…" />}
      >
        <Show
          when={!head.error()}
          fallback={
            <OwnerErrorView error={head.error()!} onRetry={resetPaging} />
          }
        >
          <Show
            when={events().length > 0}
            fallback={<OwnerEmpty label="Пусто: событий нет" />}
          >
            <table class="owner-table">
              <thead>
                <tr>
                  <th>Событие</th>
                  <th>Время</th>
                  <th>Операция</th>
                  <th>Действие</th>
                  <th>Исход</th>
                  <th>Команда</th>
                </tr>
              </thead>
              <tbody>
                <For each={events()}>
                  {(event) => (
                    <AuditRow event={event} onChanged={resetPaging} />
                  )}
                </For>
              </tbody>
            </table>
          </Show>
          <Show
            when={
              (head.data()?.next_before ?? nextBefore()) !== null &&
              (head.data()?.next_before ?? nextBefore()) !== undefined
            }
          >
            <div class="owner-row-actions">
              <button type="button" class="owner-btn" onClick={loadMore}>
                Загрузить ранее
              </button>
            </div>
          </Show>
        </Show>
      </Show>
    </section>
  );
}

function AuditRow(props: { event: OwnerAuditEvent; onChanged: () => void }) {
  const event = props.event;
  const [revoking, setRevoking] = createSignal(false);
  const revokeDraft = createMemo<CommandDraft>(() => ({
    label: 'Отозвать выгрузку',
    supported:
      event.action === 'issue_audit_export' && event.command_id !== null,
    unsupportedReason: 'Отзыв возможен только для выпущенных выгрузок',
    command: {
      command_id: '',
      reason: 'security_review',
      action: { kind: 'revoke_export', export_id: event.command_id ?? '' },
    },
  }));
  return (
    <tr>
      <td>{event.event_id}</td>
      <td>{formatUnknown(event.occurred_at)}</td>
      <td>{event.operation}</td>
      <td>{event.action}</td>
      <td>{event.outcome}</td>
      <td>
        <code>{event.command_id ?? '—'}</code>
        <Show when={event.action === 'issue_audit_export'}>
          {' '}
          <button
            type="button"
            class="owner-btn"
            onClick={() => setRevoking((current) => !current)}
          >
            {revoking() ? 'Скрыть' : 'Отозвать…'}
          </button>
          <Show when={revoking()}>
            <CommandRunner
              draft={revokeDraft}
              onApplied={props.onChanged}
              compact
            />
          </Show>
        </Show>
      </td>
    </tr>
  );
}
