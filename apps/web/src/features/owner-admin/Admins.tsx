import { createMemo, createSignal, For, Show } from 'solid-js';
import type {
  OwnerReason,
  PlatformAdminRow,
  PlatformAdminsResponse,
} from './client';
import { reasonName } from './labels';
import {
  type CommandDraft,
  CommandRunner,
  OwnerEmpty,
  OwnerErrorView,
  OwnerLoading,
  useOwnerAdmin,
  useOwnerQuery,
} from './OwnerAdmin';

const GRANT_REASONS: readonly OwnerReason[] = [
  'access_review',
  'account_management',
  'security_review',
];

/**
 * Platform admin access manager: lists admitted owners/admins (bootstrapped
 * with hi@rox.one), grants access to new emails, and revokes access with
 * last-owner protection.
 */
export function Admins() {
  const owner = useOwnerAdmin();
  const [email, setEmail] = createSignal('');
  const [role, setRole] = createSignal<'admin' | 'owner'>('admin');
  const [note, setNote] = createSignal('');
  const [reason, setReason] = createSignal<OwnerReason>('access_review');
  const [pendingRevoke, setPendingRevoke] = createSignal<
    CommandDraft | undefined
  >(undefined);

  const result = useOwnerQuery<PlatformAdminsResponse>(
    () => 'admins:list',
    (ctx) =>
      owner
        .client()
        .readDomain(ctx, owner.csrf() ?? '', 'admins', {})
        .then((page) => {
          owner.setFreshness(
            `доступы от ${new Date().toLocaleTimeString('ru-RU')}`
          );
          return page as PlatformAdminsResponse;
        })
  );

  const admins = createMemo(() => result.data()?.admins ?? []);
  const activeOwnerCount = createMemo(
    () => result.data()?.active_owner_count ?? 0
  );

  const grantDraft = createMemo<CommandDraft | undefined>(() => {
    const trimmed = email().trim().toLowerCase();
    if (!trimmed.includes('@') || !trimmed.includes('.')) return undefined;
    return {
      label: `Выдать доступ в админку: ${trimmed} (${role()})`,
      supported: true,
      command: {
        command_id: '',
        reason: reason(),
        action: {
          kind: 'change',
          domain: 'admins',
          input: {
            action: 'grant_admin',
            email: trimmed,
            role: role(),
            note: note().trim(),
          },
        },
      },
    };
  });

  const queueRevoke = (admin: PlatformAdminRow) => {
    setPendingRevoke({
      label: `Отозвать доступ в админку у ${admin.email}`,
      supported: !(admin.role === 'owner' && activeOwnerCount() <= 1),
      unsupportedReason: 'Нельзя отозвать последнего активного владельца',
      command: {
        command_id: '',
        reason: 'access_review',
        action: {
          kind: 'change',
          domain: 'admins',
          input: {
            action: 'revoke_admin',
            email: admin.email,
          },
        },
      },
    });
  };

  return (
    <section aria-label="Доступ в админку" class="owner-section">
      <h2>Доступ в админку</h2>
      <p class="owner-note">
        Управляйте списком пользователей, которым открыт раздел{' '}
        <code>/app/owner</code>. Основной владелец по умолчанию:{' '}
        <code>{result.data()?.bootstrap_email ?? 'hi@rox.one'}</code>.
        Последнего активного владельца отозвать нельзя. Доступ для адреса
        @rox.one выдавайте, когда пользователь уже занял это имя.
      </p>

      <Show
        when={!result.loading()}
        fallback={<OwnerLoading label="Загружаю список администраторов…" />}
      >
        <Show
          when={!result.error()}
          fallback={
            <OwnerErrorView error={result.error()!} onRetry={result.refetch} />
          }
        >
          <Show when={pendingRevoke()}>
            {(draft) => (
              <div class="owner-card" style={{ 'margin-bottom': '12px' }}>
                <div class="owner-card-head">
                  <strong>Отзыв доступа в админку</strong>
                  <button
                    type="button"
                    class="owner-btn"
                    onClick={() => setPendingRevoke(undefined)}
                  >
                    Скрыть
                  </button>
                </div>
                <CommandRunner
                  draft={draft}
                  onApplied={() => {
                    setPendingRevoke(undefined);
                    result.refetch();
                  }}
                />
              </div>
            )}
          </Show>

          <div class="owner-card" style={{ 'margin-bottom': '14px' }}>
            <Show
              when={admins().length > 0}
              fallback={<OwnerEmpty label="Список администраторов пуст." />}
            >
              <table class="owner-table owner-table-stack">
                <thead>
                  <tr>
                    <th>Email</th>
                    <th>Роль</th>
                    <th>Статус</th>
                    <th>Примечание</th>
                    <th>Действия</th>
                  </tr>
                </thead>
                <tbody>
                  <For each={admins()}>
                    {(admin) => {
                      const isLastOwner =
                        admin.active &&
                        admin.role === 'owner' &&
                        activeOwnerCount() <= 1;
                      return (
                        <tr>
                          <td data-label="Email">
                            <code>{admin.email}</code>
                          </td>
                          <td data-label="Роль">
                            <span
                              class={`owner-badge ${admin.role === 'owner' ? 'owner-badge-ok' : 'owner-badge-warn'}`}
                            >
                              {admin.role === 'owner' ? 'Владелец' : 'Админ'}
                            </span>
                          </td>
                          <td data-label="Статус">
                            {admin.active ? (
                              <span class="owner-badge owner-badge-ok">
                                Активен
                              </span>
                            ) : (
                              <span class="owner-badge owner-badge-danger">
                                Отозван
                              </span>
                            )}
                          </td>
                          <td data-label="Примечание">{admin.note || 'нет'}</td>
                          <td data-label="Действия">
                            <Show when={admin.active}>
                              <button
                                type="button"
                                class="owner-btn"
                                disabled={isLastOwner}
                                title={
                                  isLastOwner
                                    ? 'Нельзя отозвать последнего владельца'
                                    : undefined
                                }
                                onClick={() => queueRevoke(admin)}
                              >
                                Отозвать
                              </button>
                            </Show>
                          </td>
                        </tr>
                      );
                    }}
                  </For>
                </tbody>
              </table>
            </Show>
          </div>

          <div class="owner-card">
            <h3>Добавить пользователя в админку</h3>
            <div class="owner-form owner-form-grid">
              <label>
                Email пользователя (вход или @rox.one)
                <input
                  aria-label="Email нового администратора"
                  type="email"
                  placeholder="name@rox.one"
                  value={email()}
                  onInput={(e) => setEmail(e.currentTarget.value)}
                />
              </label>
              <label>
                Роль
                <select
                  aria-label="Роль администратора"
                  value={role()}
                  onChange={(e) =>
                    setRole(e.currentTarget.value as 'admin' | 'owner')
                  }
                >
                  <option value="admin">
                    Админ (управление пулами, лимитами, людьми)
                  </option>
                  <option value="owner">Владелец (полные права)</option>
                </select>
              </label>
              <label>
                Примечание
                <input
                  aria-label="Примечание администратора"
                  placeholder="Напр., Оператор биллинга и команд"
                  value={note()}
                  onInput={(e) => setNote(e.currentTarget.value)}
                />
              </label>
              <label>
                Основание
                <select
                  aria-label="Основание выдачи доступа"
                  value={reason()}
                  onChange={(e) =>
                    setReason(e.currentTarget.value as OwnerReason)
                  }
                >
                  <For each={GRANT_REASONS}>
                    {(name) => <option value={name}>{reasonName(name)}</option>}
                  </For>
                </select>
              </label>
            </div>
            <Show when={grantDraft()}>
              {(draft) => (
                <CommandRunner
                  draft={draft}
                  onApplied={() => {
                    setEmail('');
                    setNote('');
                    result.refetch();
                  }}
                />
              )}
            </Show>
          </div>
        </Show>
      </Show>
    </section>
  );
}
